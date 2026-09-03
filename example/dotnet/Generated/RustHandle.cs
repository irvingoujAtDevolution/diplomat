using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;

namespace Somelib.Diplomat;

#nullable enable

/// Frees a Rust-owned <typeparamref name="T"/> by calling its native destructor.
internal unsafe delegate void RustDestructor<T>(T* ptr) where T : unmanaged;

internal interface ILifetimeEdge
{
    void Release();
}

/// <summary>
/// What a wrapper is to its native value: the C# stand-in for <c>Box&lt;T&gt;</c>,
/// <c>&amp;T</c>, or <c>&amp;mut T</c>. Set once at construction.
/// </summary>
internal enum WrapperKind
{
    /// A wrapper around <c>Box&lt;T&gt;</c>; may take any lease.
    Owned,
    /// <c>&amp;T</c>: edges are versioned, and an exclusive lease is refused.
    SharedView,
    /// <c>&amp;mut T</c>: holds its source exclusively until disposed.
    ExclusiveView,
}

internal struct LifetimeState
{
    private ILifetimeEdge?[] _edges;
    private readonly WrapperKind _wrapperKind;
    private BorrowLedger _borrows;

    internal LifetimeState(WrapperKind kind, ILifetimeEdge?[] edges)
    {
        _wrapperKind = kind;
        _edges = edges;
        _borrows = default;
        bool versioned = kind == WrapperKind.SharedView;
        for (int i = 0; i < edges.Length; i++)
        {
            if (edges[i] is IBorrowLease lease)
            {
                if (versioned)
                {
                    edges[i] = lease.IntoVersionedEdge();
                }
                else
                {
                    lease.MoveToEdge();
                }
            }
        }
    }

    internal void BeginBorrow(BorrowKind borrowKind)
    {
        if (borrowKind == BorrowKind.Exclusive && _wrapperKind == WrapperKind.SharedView)
        {
            throw new InvalidOperationException("This wrapper only carries a shared borrow.");
        }
        _borrows.Enter(borrowKind);
        if (_borrows.IsScopeOpen())
        {
            return;
        }

        _borrows.Exit(borrowKind);
        throw new InvalidOperationException(
            "This borrowed view was invalidated by mutation of its source."
        );
    }

    internal bool IsCurrent(long mutationVersion) =>
        _borrows.IsCurrent(mutationVersion);

    internal IBorrowLease[] LeaseDependencies()
    {
        List<IBorrowLease>? acquired = null;
        try
        {
            foreach (ILifetimeEdge? edge in Volatile.Read(ref _edges))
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
                    acquired[i].Release();
                }
            }
            throw;
        }
    }

    internal long ExitBorrow(BorrowKind kind)
    {
        long version = _borrows.Exit(kind);
        ReleaseScopedEdgesIfReady();
        return version;
    }

    internal void EndWrapperScope()
    {
        if (_wrapperKind == WrapperKind.ExclusiveView && _borrows.EndScope())
        {
            ReleaseScopedEdgesIfReady();
        }
    }

    internal void ReleaseEdges()
    {
        ILifetimeEdge?[] edges = Interlocked.Exchange(
            ref _edges,
            System.Array.Empty<ILifetimeEdge?>());
        ReleaseEdgesNoThrow(edges);
    }

    private void ReleaseScopedEdgesIfReady()
    {
        if (_borrows.CanReleaseScopedEdges())
        {
            ReleaseEdges();
        }
    }

    internal static void ReleaseEdgesNoThrow(ILifetimeEdge?[] edges)
    {
        foreach (ILifetimeEdge? edge in edges)
        {
            try
            {
                edge?.Release();
            }
            catch
            {
            }
        }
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
        private MutationClock _mutations;
        private int _scopeEnded;

        internal bool IsScopeOpen() => Volatile.Read(ref _scopeEnded) == 0;

        internal bool IsCurrent(long mutationVersion) =>
            IsScopeOpen() && _mutations.Read() == mutationVersion;

        internal bool CanReleaseScopedEdges() =>
            !IsScopeOpen() && Volatile.Read(ref _state) == Free;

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
                long version = _mutations.Read();
                Interlocked.Decrement(ref _state);
                return version;
            }

            long nextVersion = _mutations.Advance();
            Volatile.Write(ref _state, Free);
            return nextVersion;
        }

        private struct MutationClock
        {
            private long _version;

            internal long Read() => Volatile.Read(ref _version);

            internal long Advance() => Interlocked.Increment(ref _version);
        }
    }
}

/// <summary>
/// Owns the native pointer when a Rust destructor is present.
/// </summary>
internal sealed unsafe class NativeHandle<T> : SafeHandle where T : unmanaged
{
    private readonly RustDestructor<T>? _destructor;
    private readonly RustHandle<T> _owner;

    internal NativeHandle(
        T* ptr,
        RustDestructor<T>? destructor,
        RustHandle<T> owner)
        : base(
            invalidHandleValue: IntPtr.Zero,
            ownsHandle: destructor is not null)
    {
        _destructor = destructor;
        _owner = owner;
        SetHandle((IntPtr)ptr);
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    internal T* Ptr => (T*)handle;

    internal bool IsBorrowedClosed => _destructor is null && IsClosed;

    protected override bool ReleaseHandle()
    {
        try
        {
            _destructor!((T*)handle);
        }
        catch
        {
        }
        finally
        {
            _owner.ReleaseEdgesAfterDrop();
            handle = IntPtr.Zero;
        }

        return true;
    }
}

/// <summary>
/// Coordinates native calls, dependency edges, and Rust borrow rules.
/// </summary>
internal sealed unsafe class RustHandle<T> where T : unmanaged
{
    private readonly NativeHandle<T> _native;
    private LifetimeState _lifetime;

    private RustHandle(
        T* ptr,
        RustDestructor<T>? destructor,
        LifetimeState lifetime)
    {
        _lifetime = lifetime;
        _native = new NativeHandle<T>(ptr, destructor, this);
        if (destructor is not null)
        {
            GC.SuppressFinalize(this);
        }
    }

    ~RustHandle()
    {
        try
        {
            ReleaseWrapper();
        }
        catch
        {
        }
    }

    /// The C# side owns the pointer and will run its destructor on release.
    internal static RustHandle<T> Owned(T* ptr, RustDestructor<T> destructor) =>
        Create(ptr, destructor, WrapperKind.Owned, System.Array.Empty<ILifetimeEdge?>());

    /// Owned handle that also roots pins and/or borrow leases in <paramref name="edges"/>.
    internal static RustHandle<T> Owned(
        T* ptr,
        RustDestructor<T> destructor,
        ILifetimeEdge?[] edges) =>
        Create(ptr, destructor, WrapperKind.Owned, edges);

    /// Rust still owns the pointer; release never runs a destructor. Edges root
    /// what the borrowed value depends on.
    internal static RustHandle<T> Borrowed(
        T* ptr,
        WrapperKind kind,
        ILifetimeEdge?[] edges) =>
        Create(ptr, null, kind, edges);

    private static RustHandle<T> Create(
        T* ptr,
        RustDestructor<T>? destructor,
        WrapperKind kind,
        ILifetimeEdge?[] edges)
    {
        try
        {
            return new RustHandle<T>(
                ptr,
                destructor,
                new LifetimeState(kind, edges));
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
                LifetimeState.ReleaseEdgesNoThrow(edges);
            }

            throw;
        }
    }

    internal BorrowLease<T> Lease(BorrowKind kind)
    {
        bool addedReference = false;
        _native.DangerousAddRef(ref addedReference);
        try
        {
            _lifetime.BeginBorrow(kind);
            try
            {
                return new BorrowLease<T>(
                    this,
                    kind,
                    _native.Ptr,
                    _lifetime.LeaseDependencies());
            }
            catch
            {
                ExitBorrowKeepingReference(kind);
                throw;
            }
        }
        catch
        {
            ReleaseNativeReference();
            throw;
        }
    }

    internal BorrowLease<T>? TryLeaseCurrentVersion(long mutationVersion)
    {
        if (!_lifetime.IsCurrent(mutationVersion))
        {
            return null;
        }

        BorrowLease<T> lease = Lease(BorrowKind.Shared);
        if (_lifetime.IsCurrent(mutationVersion))
        {
            return lease;
        }

        lease.Dispose();
        return null;
    }

    internal void ReleaseBorrow(BorrowKind kind)
    {
        ExitBorrowKeepingReference(kind);
        ReleaseNativeReference();
    }

    /// Hands the borrow back but keeps the lifetime reference. Returns the version
    /// a view created from this borrow has to check against.
    internal long ExitBorrowKeepingReference(BorrowKind kind) =>
        _lifetime.ExitBorrow(kind);

    /// Closes the wrapper's handle; an exclusive view also ends its scope.
    internal void ReleaseWrapper()
    {
        _lifetime.EndWrapperScope();
        _native.Dispose();
        ReleaseBorrowedEdgesIfClosed();
        GC.SuppressFinalize(this);
    }

    internal void ReleaseNativeReference()
    {
        _native.DangerousRelease();
        ReleaseBorrowedEdgesIfClosed();
    }

    private void ReleaseBorrowedEdgesIfClosed()
    {
        if (_native.IsBorrowedClosed)
        {
            _lifetime.ReleaseEdges();
        }
    }

    internal void ReleaseEdgesAfterDrop() => _lifetime.ReleaseEdges();
}