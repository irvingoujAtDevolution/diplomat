using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct TransportUpgrade
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TransportUpgrade_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(TransportUpgrade* handle);
}