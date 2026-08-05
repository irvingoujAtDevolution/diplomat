using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct VncStr
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "VncStr_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(VncStr* handle);
}