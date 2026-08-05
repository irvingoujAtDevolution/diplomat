using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SessionCallback
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionCallback_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SessionCallback* handle);
}