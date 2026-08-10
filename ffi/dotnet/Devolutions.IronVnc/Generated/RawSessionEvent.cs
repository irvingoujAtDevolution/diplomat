using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SessionEvent
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_get_enum_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSessionEventEnumIronVncError GetEnumType(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_take_callback", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultCallbackIronVncError TakeCallback(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_get_framebuffer_resized", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultFramebufferResizedIronVncError GetFramebufferResized(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_get_pointer_moved", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultPointerMovedIronVncError GetPointerMoved(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_get_framebuffer_updated", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultFramebufferUpdatedIronVncError GetFramebufferUpdated(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_get_framebuffer_set_resizing", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultBoolIronVncError GetFramebufferSetResizing(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_take_clipboard", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultClipboardIronVncError TakeClipboard(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_is_ard_avc_event", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultBoolIronVncError IsArdAvcEvent(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_take_ard_avc_event", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultArdAvcEventIronVncError TakeArdAvcEvent(SessionEvent* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionEvent_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SessionEvent* handle);
}