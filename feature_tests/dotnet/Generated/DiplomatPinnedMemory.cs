using System;
using System.Buffers;
using System.Runtime.InteropServices;

namespace Somelib.Diplomat;

#nullable enable

/// <summary>
/// Keeps a caller-provided buffer pinned while a Rust-side value borrows it.
/// This is a SafeHandle dependency so native destructors run before unpinning.
/// </summary>
/// <remarks>
/// This uses <c>System.ReadOnlyMemory&lt;T&gt;</c> and
/// <c>System.Buffers.MemoryHandle</c>. Those are built in on .NET Core 2.1+ /
/// .NET Standard 2.1+, but on .NET Standard 2.0 and .NET Framework they ship in
/// the <c>System.Memory</c> NuGet package.
/// </remarks>
internal sealed unsafe class DiplomatPinnedMemory : SafeHandle
{
    private MemoryHandle _memoryHandle;

    private DiplomatPinnedMemory(MemoryHandle handle)
        : base(IntPtr.Zero, ownsHandle: true)
    {
        _memoryHandle = handle;
        SetHandle((IntPtr)handle.Pointer);
    }

    public static DiplomatPinnedMemory Pin<T>(ReadOnlyMemory<T> memory)
    {
        MemoryHandle handle = memory.Pin();
        try
        {
            return new DiplomatPinnedMemory(handle);
        }
        catch
        {
            handle.Dispose();
            throw;
        }
    }

    public void* Pointer => (void*)handle;

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        try
        {
            _memoryHandle.Dispose();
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