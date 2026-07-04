using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedOpaqueIterator
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueIterator_next", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern AttrOpaque1Renamed* Next(RenamedOpaqueIterator* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueIterator_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedOpaqueIterator* handle);
}