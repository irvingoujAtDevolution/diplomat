using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CrossInstanceDependent
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceDependent_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(CrossInstanceDependent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceDependent_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CrossInstanceDependent* handle);
}