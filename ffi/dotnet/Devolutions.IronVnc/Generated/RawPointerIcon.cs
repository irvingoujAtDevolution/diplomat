using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct PointerIcon
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_is_valid", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool IsValid(PointerIcon* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_get_hotspot_x", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetHotspotX(PointerIcon* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_get_hotspot_y", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetHotspotY(PointerIcon* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_get_width", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetWidth(PointerIcon* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_get_height", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetHeight(PointerIcon* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_get_pixels_byte_len", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetPixelsByteLen(PointerIcon* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_fill_pixels_rgba", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError FillPixelsRgba(PointerIcon* handle, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerIcon_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(PointerIcon* handle);
}