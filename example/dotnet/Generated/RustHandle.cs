using System;
using System.Runtime.InteropServices;
using System.Threading;

namespace Somelib.Diplomat;

#nullable enable

/// <summary>
/// Releases a Rust-owned pointer.
/// </summary>
internal unsafe delegate void RustDestructor<T>(T* ptr) where T : unmanaged;

/// <summary>
/// Dependency handles already AddRef'd for transfer into a new state.
/// </summary>
internal readonly struct RustDependencyList
{
    internal static readonly RustDependencyList Empty = new(
        System.Array.Empty<SafeHandle?>(),
        0
    );

    internal readonly SafeHandle?[] Dependencies;
    internal readonly int Count;

    internal RustDependencyList(SafeHandle?[] dependencies, int count)
    {
        Dependencies = dependencies;
        Count = count;
    }
}

internal static class RustDependencyHelpers
{
    internal static void ReleaseNoThrow(SafeHandle?[] dependencies, int count)
    {
        if ((uint)count > (uint)dependencies.Length)
        {
            count = dependencies.Length;
        }
        for (int i = count - 1; i >= 0; i--)
        {
            SafeHandle? dependency = dependencies[i];
            dependencies[i] = null;
            if (dependency is null)
            {
                continue;
            }
            try
            {
                dependency.DangerousRelease();
            }
            catch
            {
            }
        }
    }
}

/// <summary>
/// Acquires dependency AddRefs before native calls, then transfers them into
/// a returned handle state on success (or rolls back on failure/throw).
/// </summary>
internal ref struct RustDependencyTransaction
{
    private SafeHandle?[]? _acquired;
    private int _count;

    private RustDependencyTransaction(SafeHandle?[] acquired, int count)
    {
        _acquired = acquired;
        _count = count;
    }

    public static RustDependencyTransaction Acquire(params SafeHandle?[] dependencies)
    {
        int count = 0;
        try
        {
            for (int i = 0; i < dependencies.Length; i++)
            {
                SafeHandle? dependency = dependencies[i];
                if (dependency is null)
                {
                    continue;
                }

                bool success = false;
                try
                {
                    dependency.DangerousAddRef(ref success);
                    if (!success)
                    {
                        throw new ObjectDisposedException(dependency.GetType().Name);
                    }
                }
                catch
                {
                    if (success)
                    {
                        try
                        {
                            dependency.DangerousRelease();
                        }
                        catch
                        {
                        }
                    }
                    throw;
                }

                dependencies[count++] = dependency;
            }

            return new RustDependencyTransaction(dependencies, count);
        }
        catch
        {
            RustDependencyHelpers.ReleaseNoThrow(dependencies, count);
            throw;
        }
    }

    public RustDependencyList Transfer()
    {
        SafeHandle?[]? acquired = _acquired;
        int count = _count;
        _acquired = null;
        _count = 0;
        if (acquired is null)
        {
            return RustDependencyList.Empty;
        }

        return new RustDependencyList(acquired, count);
    }

    public void Dispose()
    {
        SafeHandle?[]? acquired = _acquired;
        int count = _count;
        _acquired = null;
        _count = 0;
        if (acquired is null)
        {
            return;
        }

        RustDependencyHelpers.ReleaseNoThrow(acquired, count);
    }
}

internal abstract class RustResourceHandle : SafeHandle
{
    protected RustResourceHandle(IntPtr ptr)
        : base(IntPtr.Zero, ownsHandle: true)
    {
        SetHandle(ptr);
    }

    public abstract override bool IsInvalid { get; }
}

internal unsafe sealed class RustResourceHandle<T> : RustResourceHandle where T : unmanaged
{
    private readonly RustDestructor<T>? _destructor;
    private SafeHandle?[] _dependencies;
    private int _dependencyCount;
    private IntPtr _pointer;
    private int _cleanupArmed;

    internal RustResourceHandle(
        T* ptr,
        RustDestructor<T>? destructor,
        SafeHandle?[] dependencies,
        int dependencyCount
    )
        : base((IntPtr)ptr)
    {
        _destructor = destructor;
        _dependencies = dependencies;
        _dependencyCount = dependencyCount;
        _pointer = (IntPtr)ptr;
        _cleanupArmed = 0;

        _cleanupArmed = 1;
    }

    public override bool IsInvalid => Volatile.Read(ref _cleanupArmed) == 0 && handle == IntPtr.Zero;

    internal IntPtr Pointer => Volatile.Read(ref _pointer);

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
                    SafeHandle?[] dependencies = Interlocked.Exchange(
                        ref _dependencies,
                        System.Array.Empty<SafeHandle?>()
                    );
                    int dependencyCount = Interlocked.Exchange(ref _dependencyCount, 0);
                    RustDependencyHelpers.ReleaseNoThrow(dependencies, dependencyCount);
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
}

internal unsafe ref struct RustCallHandle<T> where T : unmanaged
{
    private RustResourceHandle<T>? _state;
    private T* _pointer;

    private RustCallHandle(RustResourceHandle<T>? state, T* pointer)
    {
        _state = state;
        _pointer = pointer;
    }

    internal static RustCallHandle<T> Empty()
    {
        return new RustCallHandle<T>(null, null);
    }

    internal static RustCallHandle<T> Acquire(RustResourceHandle<T> state)
    {
        bool success = false;
        try
        {
            state.DangerousAddRef(ref success);
            if (!success)
            {
                throw new ObjectDisposedException(typeof(T).Name);
            }

            IntPtr ptr = state.Pointer;
            if (ptr == IntPtr.Zero)
            {
                throw new ObjectDisposedException(typeof(T).Name);
            }

            return new RustCallHandle<T>(state, (T*)ptr);
        }
        catch
        {
            if (success)
            {
                try
                {
                    state.DangerousRelease();
                }
                catch
                {
                }
            }
            throw;
        }
    }

    public T* Pointer => _pointer;

    internal SafeHandle? DependencyHandle => _state;

    public void Dispose()
    {
        RustResourceHandle<T>? state = _state;
        if (state is null)
        {
            return;
        }

        _state = null;
        _pointer = null;
        try
        {
            state.DangerousRelease();
        }
        catch
        {
        }
    }
}

internal readonly unsafe struct RustHandle<T> where T : unmanaged
{
    private readonly RustResourceHandle<T>? _state;

    private RustHandle(RustResourceHandle<T>? state)
    {
        _state = state;
    }

    internal SafeHandle? DependencyHandle => _state;

    internal bool IsNull => _state is null || _state.Pointer == IntPtr.Zero;

    internal RustCallHandle<T> AcquireCallHandle()
    {
        RustResourceHandle<T>? state = _state;
        if (state is null)
        {
            throw new ObjectDisposedException(typeof(T).Name);
        }

        return RustCallHandle<T>.Acquire(state);
    }

    /// <summary>
    /// Creates an owning handle: disposal runs <paramref name="destructor"/>.
    /// </summary>
    internal static RustHandle<T> Owned(T* ptr, RustDestructor<T> destructor)
    {
        return Owned(ptr, destructor, RustDependencyList.Empty);
    }

    internal static RustHandle<T> Owned(
        T* ptr,
        RustDestructor<T> destructor,
        RustDependencyList dependencies
    )
    {
        return Create(ptr, destructor, dependencies, destroyOnFailure: true);
    }

    /// <summary>
    /// Creates a borrowed handle: disposal never destroys <paramref name="ptr"/>.
    /// </summary>
    internal static RustHandle<T> Borrowed(T* ptr)
    {
        return Borrowed(ptr, RustDependencyList.Empty);
    }

    internal static RustHandle<T> Borrowed(T* ptr, RustDependencyList dependencies)
    {
        return Create(ptr, null, dependencies, destroyOnFailure: false);
    }

    private static RustHandle<T> Create(
        T* ptr,
        RustDestructor<T>? destructor,
        RustDependencyList dependencies,
        bool destroyOnFailure
    )
    {
        SafeHandle?[] dependencyArray = dependencies.Dependencies ?? System.Array.Empty<SafeHandle?>();
        int dependencyCount = dependencies.Count;
        try
        {
            // If wrapper allocation fails after this returns, the SafeHandle
            // finalizer still runs and cleans pointer/dependencies exactly once.
            return new RustHandle<T>(
                new RustResourceHandle<T>(ptr, destructor, dependencyArray, dependencyCount)
            );
        }
        catch
        {
            RustDependencyHelpers.ReleaseNoThrow(dependencyArray, dependencyCount);
            try
            {
                if (destroyOnFailure && ptr != null && destructor is not null)
                {
                    destructor(ptr);
                }
            }
            catch
            {
            }
            throw;
        }
    }

    internal void Dispose()
    {
        _state?.Dispose();
    }
}