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

internal static class LifetimeEdge
{
    internal static ILifetimeEdge? Move<T>(ref BorrowLease<T>? lease) where T : unmanaged =>
        Interlocked.Exchange(ref lease, null);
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

internal readonly struct MutationVersion
{
    private readonly long _value;

    internal MutationVersion(long value)
    {
        _value = value;
    }

    internal bool Equals(MutationVersion other) => _value == other._value;
}

internal struct LifetimeEdges
{
    private ILifetimeEdge?[] _edges;

    internal LifetimeEdges(WrapperKind kind, ILifetimeEdge?[] edges)
    {
        _edges = edges;
        bool versioned = kind == WrapperKind.SharedView;
        for (int i = 0; i < edges.Length; i++)
        {
            if (edges[i] is IBorrowLease lease)
            {
                if (versioned)
                {
                    edges[i] = lease.IntoVersionedEdge();
                }
            }
        }
    }

    internal IBorrowLease[] AcquireVersionedLeases()
        => AcquireVersionedLeases(Volatile.Read(ref _edges));

    internal static IBorrowLease[] AcquireVersionedLeases(ILifetimeEdge?[] edges)
    {
        List<IBorrowLease>? acquired = null;
        try
        {
            foreach (ILifetimeEdge? edge in edges)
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
                ReleaseLeases(acquired.ToArray());
            }
            throw;
        }
    }

    internal static void ReleaseLeases(IBorrowLease[] leases)
    {
        for (int i = leases.Length - 1; i >= 0; i--)
        {
            leases[i].Release();
        }
    }

    internal void Release()
    {
        ILifetimeEdge?[] edges = Interlocked.Exchange(
            ref _edges,
            System.Array.Empty<ILifetimeEdge?>());
        ReleaseNoThrow(edges);
    }

    internal static void ReleaseNoThrow(ILifetimeEdge?[] edges)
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
}

/// <summary>
/// Tracks active shared/exclusive borrows, mutation versions, and view scope.
/// </summary>
internal struct BorrowLedger
{
    private const int Free = 0;
    private const int Exclusive = -1;

    private int _state;
    private MutationClock _mutations;
    private int _scopeEnded;

    internal bool IsScopeOpen() => Volatile.Read(ref _scopeEnded) == 0;

    internal bool IsCurrent(MutationVersion mutationVersion) =>
        IsScopeOpen() && _mutations.Read().Equals(mutationVersion);

    internal bool CanReleaseScopedEdges() =>
        !IsScopeOpen() && Volatile.Read(ref _state) == Free;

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

    internal MutationVersion Exit(BorrowKind kind)
    {
        if (kind == BorrowKind.Shared)
        {
            MutationVersion version = _mutations.Read();
            Interlocked.Decrement(ref _state);
            return version;
        }

        MutationVersion nextVersion = _mutations.Advance();
        Volatile.Write(ref _state, Free);
        return nextVersion;
    }

    private struct MutationClock
    {
        private long _version;

        internal MutationVersion Read() => new MutationVersion(Volatile.Read(ref _version));

        internal MutationVersion Advance() =>
            new MutationVersion(Interlocked.Increment(ref _version));
    }
}

/// <summary>
/// Owns the native pointer when a Rust destructor is present.
/// </summary>
internal sealed unsafe class NativeHandle<T> : SafeHandle where T : unmanaged
{
    private readonly RustDestructor<T>? _destructor;
    private LifetimeEdges _edges;

    internal NativeHandle(
        T* ptr,
        RustDestructor<T>? destructor,
        WrapperKind kind,
        ILifetimeEdge?[] edges)
        : base(
            invalidHandleValue: IntPtr.Zero,
            ownsHandle: destructor is not null)
    {
        _destructor = destructor;
        _edges = new LifetimeEdges(kind, edges);
        SetHandle((IntPtr)ptr);
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    internal T* Ptr => (T*)handle;

    internal bool IsBorrowedClosed => _destructor is null && IsClosed;

    internal IBorrowLease[] AcquireVersionedLeases() => _edges.AcquireVersionedLeases();

    internal void ReleaseEdges() => _edges.Release();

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
            _edges.Release();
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
    private readonly WrapperKind _wrapperKind;
    private BorrowLedger _borrows;

    private RustHandle(
        T* ptr,
        RustDestructor<T>? destructor,
        WrapperKind kind,
        ILifetimeEdge?[] edges)
    {
        _wrapperKind = kind;
        _native = new NativeHandle<T>(ptr, destructor, kind, edges);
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
                kind,
                edges);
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
                LifetimeEdges.ReleaseNoThrow(edges);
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
            if (kind == BorrowKind.Exclusive && _wrapperKind == WrapperKind.SharedView)
            {
                throw new InvalidOperationException("This wrapper only carries a shared borrow.");
            }

            _borrows.Enter(kind);
            if (!_borrows.IsScopeOpen())
            {
                _borrows.Exit(kind);
                throw new InvalidOperationException(
                    "This borrowed view was invalidated by mutation of its source."
                );
            }

            try
            {
                return new BorrowLease<T>(
                    this,
                    kind,
                    _native.Ptr,
                    _native.AcquireVersionedLeases());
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

    internal BorrowLease<T> LeaseCurrentVersion(MutationVersion mutationVersion)
    {
        if (!_borrows.IsCurrent(mutationVersion))
        {
            throw ViewInvalidated();
        }

        BorrowLease<T> lease = Lease(BorrowKind.Shared);
        if (_borrows.IsCurrent(mutationVersion))
        {
            return lease;
        }

        lease.Dispose();
        throw ViewInvalidated();
    }

    private static InvalidOperationException ViewInvalidated() =>
        new InvalidOperationException(
            "This borrowed view was invalidated by mutation of its source."
        );

    internal void ReleaseBorrow(BorrowKind kind)
    {
        ExitBorrowKeepingReference(kind);
        ReleaseNativeReference();
    }

    /// Hands the borrow back but keeps the lifetime reference. Returns the version
    /// a view created from this borrow has to check against.
    internal MutationVersion ExitBorrowKeepingReference(BorrowKind kind) =>
        ExitBorrow(kind);

    /// Closes the wrapper's handle; an exclusive view also ends its scope.
    internal void ReleaseWrapper()
    {
        if (_wrapperKind == WrapperKind.ExclusiveView && _borrows.EndScope())
        {
            ReleaseScopedEdgesIfReady();
        }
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
            _native.ReleaseEdges();
        }
    }

    private MutationVersion ExitBorrow(BorrowKind kind)
    {
        MutationVersion version = _borrows.Exit(kind);
        ReleaseScopedEdgesIfReady();
        return version;
    }

    private void ReleaseScopedEdgesIfReady()
    {
        if (_borrows.CanReleaseScopedEdges())
        {
            _native.ReleaseEdges();
        }
    }
}