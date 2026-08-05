using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct IronVncError
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "IronVncError_to_display", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void ToDisplay(IronVncError* handle, DiplomatWrite* writeable);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "IronVncError_get_kind", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern IronVncErrorKind GetKind(IronVncError* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "IronVncError_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(IronVncError* handle);
}