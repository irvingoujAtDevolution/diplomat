using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Action
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_set_desktop_size", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* SetDesktopSize(ushort width, ushort height, uint flags);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* Key([MarshalAs(UnmanagedType.U1)] bool isDown, Key* key);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_pointer_moved", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* PointerMoved(ushort x, ushort y);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_mouse_button", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* MouseButton([MarshalAs(UnmanagedType.U1)] bool isDown, MouseButton button);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_mouse_wheel", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* MouseWheel(float deltaLineX, float deltaLineY);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_touch_wheel", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* TouchWheel(float deltaPixelX, float deltaPixelY, TouchPhase state);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_set_ard_display", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* SetArdDisplay(uint displayId);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_set_ard_server_scaling", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* SetArdServerScaling(double scalingFactor);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_ard_magnify", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* ArdMagnify(double scaleFactor);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_ard_rotation", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* ArdRotation(double rotation);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_ard_page_swipe", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* ArdPageSwipe(uint motion, uint swipeMask, float progress, float positionX, float positionY, float velocityX, float velocityY, float velocityZ, uint flagBits, uint flavor);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_ard_lookup", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* ArdLookup();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_set_ard_session_visibility", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* SetArdSessionVisibility([MarshalAs(UnmanagedType.U1)] bool show, DiplomatSliceU8 text);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_lock_ard_screen", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* LockArdScreen(DiplomatSliceU8 text);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_unlock_ard_screen", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* UnlockArdScreen();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_ard_scroll_wheel", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* ArdScrollWheel(short deltaX, short deltaY, short deltaZ, uint fixedDeltaX, uint fixedDeltaY, uint fixedDeltaZ, uint pointDeltaX, uint pointDeltaY, uint pointDeltaZ, uint scrollPhase, uint momentumPhase, uint scrollCount, uint flags);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_send_clipboard_text", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Action* SendClipboardText(DiplomatSliceU8 text);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Action_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Action* handle);
}