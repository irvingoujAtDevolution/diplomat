using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerDependent
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerDependent_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(FinalizerDependent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerDependent_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerDependent* handle);
}