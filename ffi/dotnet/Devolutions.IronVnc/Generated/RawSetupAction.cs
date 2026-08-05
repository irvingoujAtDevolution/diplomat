using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SetupAction
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SetupAction_new_set_viewer_info_action", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SetupAction* NewSetViewerInfoAction();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SetupAction_new_ard_auto_pasteboard_action_sync", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SetupAction* NewArdAutoPasteboardActionSync();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SetupAction_new_ard_auto_pasteboard_action_manual", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SetupAction* NewArdAutoPasteboardActionManual();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SetupAction_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SetupAction* handle);
}