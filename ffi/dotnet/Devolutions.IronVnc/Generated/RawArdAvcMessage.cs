using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ArdAvcMessage
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcMessage_into_video_action", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultActionIronVncError IntoVideoAction(ArdAvcMessage* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcMessage_into_audio_action", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultActionIronVncError IntoAudioAction(ArdAvcMessage* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcMessage_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ArdAvcMessage* handle);
}