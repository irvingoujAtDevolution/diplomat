using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Preset
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Preset_new_rfc6143", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Preset* NewRfc6143();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Preset_new_rfbext", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Preset* NewRfbext();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Preset_new_ultra", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Preset* NewUltra();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Preset_new_ard", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Preset* NewArd(AuthenticatedData* sessionKey);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Preset_new_ard_avc", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Preset* NewArdAvc();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Preset_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Preset* handle);
}