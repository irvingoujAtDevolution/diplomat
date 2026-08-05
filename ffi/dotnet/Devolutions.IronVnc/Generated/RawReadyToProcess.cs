using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ReadyToProcess
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ReadyToProcess_is_consumed", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool IsConsumed(ReadyToProcess* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ReadyToProcess_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ReadyToProcess* handle);
}