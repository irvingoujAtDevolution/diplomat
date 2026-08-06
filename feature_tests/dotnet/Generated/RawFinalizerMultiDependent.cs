using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerMultiDependent
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerMultiDependent_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(FinalizerMultiDependent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerMultiDependent_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerMultiDependent* handle);
}