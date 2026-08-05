using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ImgRegion
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultImgRegionIronVncError New(nuint left, nuint top, ImgVecRgbU8* pixels);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_get_width", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetWidth(ImgRegion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_get_height", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetHeight(ImgRegion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_get_top", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetTop(ImgRegion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_get_left", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetLeft(ImgRegion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_get_rgb_buf", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatOwnedSliceU8 GetRgbBuf(ImgRegion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_get_rgba_buf", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatOwnedSliceU8 GetRgbaBuf(ImgRegion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgRegion_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ImgRegion* handle);
}