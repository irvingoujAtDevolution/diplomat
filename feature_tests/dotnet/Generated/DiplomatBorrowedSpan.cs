using System;
using System.Threading;

namespace Somelib.Diplomat;

#nullable enable

public delegate void DiplomatBorrowedSpanAction<T>(ReadOnlySpan<T> span) where T : unmanaged;

/// <summary>
/// A zero-copy view over memory Rust still owns (a borrowed <c>&amp;str</c> /
/// <c>&amp;[T]</c> return). This does not free that memory. It holds a versioned
/// lifetime reference on the opaque it was borrowed from, so the source allocation
/// stays alive until this view is disposed or becomes unreachable. A mutable call on a source
/// invalidates this view: the next <see cref="WithSpan"/> or <see cref="Clone"/>
/// throws <see cref="InvalidOperationException"/>.
/// </summary>
/// <remarks>
/// This intentionally does not expose a public <c>Span</c>-returning
/// property. A caller could extract it, let this object go, and be left
/// holding a span with nothing keeping <c>edges</c> (and the parent allocations
/// roots) alive — exactly the trap <c>RustVec</c> avoids by not implementing
/// <c>MemoryManager&lt;T&gt;</c>. <see cref="WithSpan"/> gives synchronous,
/// zero-copy, read-only access instead: the callback receives the span
/// directly, so it can never outlive this object's own lifetime. This is a
/// reference type: assigning it to another variable aliases the same object,
/// so the retained parent references are released exactly once after all
/// aliases become unreachable or after <see cref="Dispose"/>. <see cref="Clone"/>
/// is the explicit, independent data copy.
/// </remarks>
public sealed unsafe class DiplomatBorrowedSpan<T> : IDisposable where T : unmanaged
{
    private readonly T* _ptr;
    private readonly int _len;
    private ILifetimeEdge?[] _edges;
    private int _disposed;

    internal DiplomatBorrowedSpan(T* ptr, nuint len, ILifetimeEdge?[] edges)
    {
        // Mirror RustVec: .NET Span/Memory lengths are int-sized. Call sites
        // build borrow-lease edges before construction; on the oversize path
        // release them and suppress this incomplete finalizer before throwing.
        // Otherwise ~DiplomatBorrowedSpan NREs on the still-null `_edges`
        // field, catch {} swallows it, and the parent retain leaks.
        if (len > (nuint)int.MaxValue)
        {
            foreach (ILifetimeEdge? edge in edges)
            {
                edge?.Release();
            }
            GC.SuppressFinalize(this);
            throw new IndexOutOfRangeException("Borrowed Rust slice is too large for a .NET Span/Memory");
        }
        _ptr = ptr;
        _len = (int)len;
        _edges = edges;
        try
        {
            for (int i = 0; i < _edges.Length; i++)
            {
                if (_edges[i] is IBorrowLease lease)
                {
                    _edges[i] = lease.IntoVersionedEdge();
                }
            }
        }
        catch
        {
            Cleanup();
            GC.SuppressFinalize(this);
            throw;
        }
    }

    public int Length => _len;

    /// <summary>
    /// Synchronous, zero-copy, read-only access. The span is valid only for
    /// the duration of this callback.
    /// </summary>
    public void WithSpan(DiplomatBorrowedSpanAction<T> action)
    {
        if (action is null)
        {
            throw new ArgumentNullException(nameof(action));
        }
        IBorrowLease[] acquired = AcquireLeases();
        try
        {
            action(new ReadOnlySpan<T>(_ptr, _len));
        }
        finally
        {
            LifetimeEdges.ReleaseLeases(acquired);
            GC.KeepAlive(this);
        }
    }

    /// <summary>An explicit, independent copy — never implicit.</summary>
    public T[] Clone()
    {
        IBorrowLease[] acquired = AcquireLeases();
        try
        {
            return new ReadOnlySpan<T>(_ptr, _len).ToArray();
        }
        finally
        {
            LifetimeEdges.ReleaseLeases(acquired);
            GC.KeepAlive(this);
        }
    }

    /// <summary>
    /// Releases this view's lifetime reference. Further <see cref="WithSpan"/> or
    /// <see cref="Clone"/> calls throw <see cref="ObjectDisposedException"/>.
    /// </summary>
    public void Dispose()
    {
        Cleanup();
        GC.SuppressFinalize(this);
    }

    ~DiplomatBorrowedSpan()
    {
        try
        {
            Cleanup();
        }
        catch
        {
        }
    }

    private IBorrowLease[] AcquireLeases()
    {
        ILifetimeEdge?[] edges = Volatile.Read(ref _edges);
        if (Volatile.Read(ref _disposed) != 0)
        {
            throw new ObjectDisposedException(nameof(DiplomatBorrowedSpan<T>));
        }

        return LifetimeEdges.AcquireVersionedLeases(edges);
    }

    private void Cleanup()
    {
        if (Interlocked.Exchange(ref _disposed, 1) != 0)
        {
            return;
        }

        ILifetimeEdge?[] edges = Interlocked.Exchange(
            ref _edges,
            System.Array.Empty<ILifetimeEdge?>());
        LifetimeEdges.ReleaseNoThrow(edges);
    }
}