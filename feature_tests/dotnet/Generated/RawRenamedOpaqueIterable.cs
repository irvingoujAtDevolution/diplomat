using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedOpaqueIterable
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueIterable_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedOpaqueIterable* New(nuint size);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueIterable_iter", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedOpaqueIterator* Iter(RenamedOpaqueIterable* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueIterable_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedOpaqueIterable* handle);
}