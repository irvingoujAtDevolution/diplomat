using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Session
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_pop_event", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSessionEventIronVncError PopEvent(Session* handle, MustPoll* mustPoll);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_set_resolution_quality", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void SetResolutionQuality(Session* handle, ResolutionQuality resolutionQuality);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_poll_end", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultReadyToProcessIronVncError PollEnd(Session* handle, MustPoll* mustPoll);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_find_frame_length", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultOptionalUsizeIronVncError FindFrameLength(Session* handle, DiplomatSliceU8 src, ReadyToProcess* readyToProcess);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_process_frame", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultMustPollIronVncError ProcessFrame(Session* handle, DiplomatSliceU8 src, WriteBuf* outBuffer, ReadyToProcess* readyToProcess);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_process_action", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultMustPollIronVncError ProcessAction(Session* handle, Action* action, WriteBuf* outBuffer, ReadyToProcess* readyToProcess);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_decode_frame", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultBytesIronVncError DecodeFrame(Session* handle, DiplomatSliceMutU8 input, ReadyToProcess* readyToProcess);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_get_frame_buffer", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FrameBuffer* GetFrameBuffer(Session* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_get_pointer_icon", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern PointerIcon* GetPointerIcon(Session* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_copy_sub_image_bgra", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError CopySubImageBgra(Session* handle, nuint x, nuint y, nuint width, nuint height, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_get_displays", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Displays* GetDisplays(Session* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Session_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Session* handle);
}