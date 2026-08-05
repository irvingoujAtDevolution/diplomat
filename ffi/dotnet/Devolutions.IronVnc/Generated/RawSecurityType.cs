using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SecurityType
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityType_get_value", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern byte GetValue(SecurityType* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityType_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SecurityType* handle);
}