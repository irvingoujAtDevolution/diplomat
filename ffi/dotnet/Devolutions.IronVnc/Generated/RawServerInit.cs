using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ServerInit
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ServerInit_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ServerInit* handle);
}