using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerTransitiveBridge
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerTransitiveBridge_make_leaf", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerTransitiveLeaf* MakeLeaf(FinalizerTransitiveBridge* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerTransitiveBridge_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(FinalizerTransitiveBridge* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerTransitiveBridge_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerTransitiveBridge* handle);
}