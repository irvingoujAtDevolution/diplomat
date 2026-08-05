using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Log
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Log_init_with_env", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void InitWithEnv();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Log_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Log* handle);
}