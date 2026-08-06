using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CrossStaticDependent
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticDependent_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(CrossStaticDependent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticDependent_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CrossStaticDependent* handle);
}