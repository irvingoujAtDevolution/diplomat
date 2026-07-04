using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedOpaqueRefIterator
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueRefIterator_next", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern AttrOpaque1Renamed* Next(RenamedOpaqueRefIterator* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_OpaqueRefIterator_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedOpaqueRefIterator* handle);
}