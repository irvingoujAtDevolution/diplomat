using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ArdAvcSessionOpen
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_get_audio_port", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetAudioPort(ArdAvcSessionOpen* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_get_video_port", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetVideoPort(ArdAvcSessionOpen* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_copy_audio_send_master_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError CopyAudioSendMasterKey(ArdAvcSessionOpen* handle, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_copy_audio_recv_master_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError CopyAudioRecvMasterKey(ArdAvcSessionOpen* handle, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_copy_video_send_master_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError CopyVideoSendMasterKey(ArdAvcSessionOpen* handle, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_copy_video_recv_master_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError CopyVideoRecvMasterKey(ArdAvcSessionOpen* handle, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSessionOpen_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ArdAvcSessionOpen* handle);
}