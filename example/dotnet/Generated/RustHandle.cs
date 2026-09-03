using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;

namespace Somelib.Diplomat;

#nullable enable

/// Frees a Rust-owned <typeparamref name="T"/> by calling its native destructor.
internal unsafe delegate void RustDestructor<T>(T* ptr) where T : unmanaged;

/// <summary>
/// What a wrapper is to its native value: the C# stand-in for <c>Box&lt;T&gt;</c>,
/// <c>&amp;T</c>, or <c>&amp;mut T</c>. Set once at construction.
/// </summary>
internal enum Ownership
{
    /// <c>Box&lt;T&gt;</c>: runs the destructor at the last reference and may take any lease.
    Owned,
    /// <c>&amp;T</c>: edges are versioned, and an exclusive lease is refused.
    SharedView,
    /// <c>&amp;mut T</c>: holds its source exclusively until disposed.
    ExclusiveView,
}

/// <summary>
/// Tracks the native resource and active borrow mode for one opaque value.
/// </summary>
/// <remarks>
/// <see cref="SafeHandle"/> owns native lifetime and cleanup ordering.
/// <see cref="BorrowLedger"/> enforces Rust's shared/exclusive rules.
/// </remarks>
internal sealed unsafe class RustHandle<T> : SafeHandle where T : unmanaged
{
    private readonly RustDestructor<T>? _destructor;
    private object[] _edges;
    private IntPtr _pointer;
    private int _cleanupArmed;
    private readonly Ownership _ownership;
    private BorrowLedger _borrows;

    private RustHandle(
        T* ptr,
        RustDestructor<T>? destructor,
        Ownership ownership,
        object[] edges)
        : base(IntPtr.Zero, ownsHandle: true)
    {
        _destructor = destructor;
        _edges = edges;
        _pointer = (IntPtr)ptr;
        _cleanupArmed = 1;
        _ownership = ownership;
        SetHandle((IntPtr)ptr);
    }

    public override bool IsInvalid => Volatile.Read(ref _cleanupArmed) == 0;

    /// The C# side owns the pointer and will run its destructor on release.
    internal static RustHandle<T> Owned(T* ptr, RustDestructor<T> destructor) =>
        Create(ptr, destructor, Ownership.Owned, System.Array.Empty<object>());

    /// Owned handle that also roots pins and/or borrow leases in <paramref name="edges"/>.
    internal static RustHandle<T> Owned(T* ptr, RustDestructor<T> destructor, object[] edges) =>
        Create(ptr, destructor, Ownership.Owned, edges);

    /// Rust still owns the pointer; release never runs a destructor. Edges root
    /// what the borrowed value depends on.
    internal static RustHandle<T> Borrowed(T* ptr, Ownership ownership, object[] edges) =>
        Create(ptr, null, ownership, edges);

    internal T* Ptr => (T*)Volatile.Read(ref _pointer);

    private static RustHandle<T> Create(
        T* ptr,
        RustDestructor<T>? destructor,
        Ownership ownership,
        object[] edges)
    {
        object[] capturedEdges = edges;
        try
        {
            capturedEdges = CaptureEdges(
                edges,
                versioned: ownership == Ownership.SharedView);
            return new RustHandle<T>(ptr, destructor, ownership, capturedEdges);
        }
        catch
        {
            try
            {
                if (ptr != null && destructor is not null)
                {
                    destructor(ptr);
                }
            }
            finally
            {
                ReleaseEdgesNoThrow(capturedEdges);
            }

            throw;
        }
    }

    private static object[] CaptureEdges(object[] edges, bool versioned)
    {
        for (int i = 0; i < edges.Length; i++)
        {
            if (edges[i] is IBorrowLease lease)
            {
                edges[i] = versioned ? lease.TransferVersioned() : lease.Transfer();
            }
        }

        return edges;
    }

    internal long Version => _borrows.Version;

    internal bool IsScopeEnded => _borrows.IsScopeEnded;

    internal BorrowLease<T> Lease(BorrowKind kind)
    {
        if (kind == BorrowKind.Exclusive && _ownership == Ownership.SharedView)
        {
            throw new InvalidOperationException("This wrapper only carries a shared borrow.");
        }

        bool addedReference = false;
        try
        {
            DangerousAddRef(ref addedReference);
            if (!addedReference)
            {
                throw new ObjectDisposedException(typeof(T).Name);
            }

            return OpenBorrowLease(kind, releaseReference: true);
        }
        catch
        {
            if (addedReference)
            {
                DangerousRelease();
            }
            throw;
        }
    }

    internal BorrowLease<T> LeaseRetained(BorrowKind kind)
    {
        if (kind == BorrowKind.Exclusive && _ownership == Ownership.SharedView)
        {
            throw new InvalidOperationException("This wrapper only carries a shared borrow.");
        }

        return OpenBorrowLease(kind, releaseReference: false);
    }

    private BorrowLease<T> OpenBorrowLease(BorrowKind kind, bool releaseReference)
    {
        _borrows.Enter(kind);
        try
        {
            if (_borrows.IsScopeEnded)
            {
                throw new InvalidOperationException(
                    "This borrowed view was invalidated by mutation of its source."
                );
            }
            return new BorrowLease<T>(this, kind, LeaseDependencies(), releaseReference);
        }
        catch
        {
            ExitBorrowKeepingReference(kind);
            throw;
        }
    }

    private IBorrowLease[] LeaseDependencies()
    {
        List<IBorrowLease>? acquired = null;
        try
        {
            foreach (object edge in Volatile.Read(ref _edges))
            {
                if (edge is IVersionedReference dependency)
                {
                    (acquired ??= new List<IBorrowLease>()).Add(dependency.Lease());
                }
            }

            return acquired?.ToArray() ?? System.Array.Empty<IBorrowLease>();
        }
        catch
        {
            if (acquired is not null)
            {
                for (int i = acquired.Count - 1; i >= 0; i--)
                {
                    acquired[i].Dispose();
                }
            }
            throw;
        }
    }

    internal void ReleaseBorrow(BorrowKind kind, bool releaseReference)
    {
        ExitBorrowKeepingReference(kind);
        if (releaseReference)
        {
            ReleaseReference();
        }
    }

    /// Hands the borrow back but keeps the lifetime reference. Returns the version
    /// a view created from this borrow has to check against.
    internal long ExitBorrowKeepingReference(BorrowKind kind)
    {
        long version = _borrows.Exit(kind);
        ReleaseScopedEdgesIfReady();
        return version;
    }

    /// Closes the wrapper's handle; an exclusive view also ends its scope.
    internal void ReleaseOwnerReference()
    {
        if (_ownership == Ownership.ExclusiveView && _borrows.EndScope())
        {
            ReleaseScopedEdgesIfReady();
        }

        Dispose();
    }

    internal void ReleaseReference() => DangerousRelease();

    // An exclusive view's edges hold its source borrowed. They may go only once
    // the view is both disposed and idle; whichever of those happens second
    // does the release.
    private void ReleaseScopedEdgesIfReady()
    {
        if (_borrows.IsScopeEnded && _borrows.IsFree)
        {
            ReleaseEdges();
        }
    }

    private void ReleaseEdges()
    {
        object[] edges = Interlocked.Exchange(ref _edges, System.Array.Empty<object>());
        ReleaseEdgesNoThrow(edges);
    }

    private static void ReleaseEdgesNoThrow(object[] edges)
    {
        foreach (object edge in edges)
        {
            try
            {
                (edge as IDisposable)?.Dispose();
            }
            catch
            {
            }
        }
    }

    protected override bool ReleaseHandle()
    {
        try
        {
            if (Interlocked.Exchange(ref _cleanupArmed, 0) != 0)
            {
                IntPtr pointer = Interlocked.Exchange(ref _pointer, IntPtr.Zero);
                try
                {
                    if (pointer != IntPtr.Zero && _destructor is not null)
                    {
                        _destructor((T*)pointer);
                    }
                }
                catch
                {
                }
                finally
                {
                    ReleaseEdges();
                }
            }
        }
        catch
        {
        }
        finally
        {
            handle = IntPtr.Zero;
        }

        return true;
    }

    /// <summary>
    /// Who is borrowing right now: a positive count of shared borrows, or -1 for
    /// one exclusive borrow. The version goes up each time an exclusive borrow
    /// ends, so a view taken earlier can tell the value may have changed. For an
    /// exclusive view it also remembers that the view was disposed: the view's
    /// edges may go only once the scope has ended and no call is in flight.
    /// </summary>
    private struct BorrowLedger
    {
        private const int Free = 0;
        private const int Exclusive = -1;

        private int _state;
        private long _version;
        private int _scopeEnded;

        internal long Version => Volatile.Read(ref _version);

        internal bool IsFree => Volatile.Read(ref _state) == Free;

        internal bool IsScopeEnded => Volatile.Read(ref _scopeEnded) != 0;

        /// True only for the call that ends the scope; it ends once.
        internal bool EndScope() => Interlocked.Exchange(ref _scopeEnded, 1) == 0;

        internal void Enter(BorrowKind kind)
        {
            if (kind == BorrowKind.Exclusive)
            {
                if (Interlocked.CompareExchange(ref _state, Exclusive, Free) != Free)
                {
                    throw new InvalidOperationException("Another borrow is already active.");
                }

                return;
            }

            while (true)
            {
                int current = Volatile.Read(ref _state);
                if (current < Free)
                {
                    throw new InvalidOperationException("An exclusive borrow is already active.");
                }

                if (Interlocked.CompareExchange(ref _state, current + 1, current) == current)
                {
                    return;
                }
            }
        }

        /// Returns the version in effect once this borrow is released. Ending
        /// an exclusive borrow bumps it first: that is the mutation boundary
        /// older views must notice.
        internal long Exit(BorrowKind kind)
        {
            if (kind == BorrowKind.Shared)
            {
                long version = Volatile.Read(ref _version);
                Interlocked.Decrement(ref _state);
                return version;
            }

            long nextVersion = Interlocked.Increment(ref _version);
            Volatile.Write(ref _state, Free);
            return nextVersion;
        }
    }
}