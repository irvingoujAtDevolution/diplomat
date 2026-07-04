using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedOpaqueRefIterable
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueRefIterable_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedOpaqueRefIterable* New(nuint size);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueRefIterable_iter", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedOpaqueRefIterator* Iter(RenamedOpaqueRefIterable* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueRefIterable_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedOpaqueRefIterable* handle);
}