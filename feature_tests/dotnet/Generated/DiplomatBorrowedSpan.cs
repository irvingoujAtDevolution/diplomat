using System;
using System.Runtime.InteropServices;

namespace Somelib.Diplomat;

#nullable enable

public delegate void DiplomatBorrowedSpanAction<T>(ReadOnlySpan<T> span) where T : unmanaged;

/// <summary>
/// A zero-copy view over memory Rust still owns (a borrowed <c>&amp;str</c> /
/// <c>&amp;[T]</c> return). This value never frees the native pointer. Instead,
/// it carries a non-owning <see cref="RustHandle{T}"/> state whose
/// dependencies keep borrowed sources and pinned managed buffers alive until
/// the last struct copy becomes unreachable.
/// </summary>
/// <remarks>
/// This intentionally does not expose a public <c>Span</c>-returning property.
/// A caller could extract it and outlive this value's dependency state.
/// <see cref="WithSpan"/> provides scoped access and <see cref="Clone"/>
/// materializes an owned copy.
/// </remarks>
public readonly unsafe struct DiplomatBorrowedSpan<T> where T : unmanaged
{
    private readonly RustHandle<T> _inner;
    private readonly int _len;

    internal DiplomatBorrowedSpan(T* ptr, nuint len)
    {
        _inner = RustHandle<T>.Borrowed(ptr);
        _len = (int)len;
    }

    internal DiplomatBorrowedSpan(T* ptr, nuint len, RustDependencyList dependencies)
    {
        _inner = RustHandle<T>.Borrowed(ptr, dependencies);
        _len = (int)len;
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

        if (_len == 0 && _inner.IsNull)
        {
            action(ReadOnlySpan<T>.Empty);
            return;
        }

        using RustCallHandle<T> call = _inner.AcquireCallHandle();
        action(new ReadOnlySpan<T>(call.Pointer, _len));
    }

    /// <summary>An explicit, independent copy — never implicit.</summary>
    public T[] Clone()
    {
        if (_len == 0 && _inner.IsNull)
        {
            return System.Array.Empty<T>();
        }

        using RustCallHandle<T> call = _inner.AcquireCallHandle();
        return new ReadOnlySpan<T>(call.Pointer, _len).ToArray();
    }
}