using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerTransitiveLeaf
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerTransitiveLeaf_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(FinalizerTransitiveLeaf* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerTransitiveLeaf_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerTransitiveLeaf* handle);
}