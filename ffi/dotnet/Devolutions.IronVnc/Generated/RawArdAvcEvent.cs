using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ArdAvcEvent
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcEvent_get_enum_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultArdAvcEventEnumIronVncError GetEnumType(ArdAvcEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcEvent_take_session_open", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultArdAvcSessionOpenIronVncError TakeSessionOpen(ArdAvcEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcEvent_take_audio_rtcp_response", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVecU8IronVncError TakeAudioRtcpResponse(ArdAvcEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcEvent_take_video_rtcp_response", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVecU8IronVncError TakeVideoRtcpResponse(ArdAvcEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcEvent_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ArdAvcEvent* handle);
}