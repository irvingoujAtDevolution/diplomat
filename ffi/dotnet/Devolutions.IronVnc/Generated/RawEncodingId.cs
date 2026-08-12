using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct EncodingId
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_from_i32", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* FromI32(int value);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_as_i32", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern int AsI32(EncodingId* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_ard_avc", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ArdAvc();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_ard_mvs", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ArdMvs();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_zlib_halftone", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ZlibHalftone();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_zlib_16gray", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Zlib16gray();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_zlib_thousands", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ZlibThousands();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_raw_encoding", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* RawEncoding();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_copy_rect", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* CopyRect();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_rre", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Rre();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_co_rre", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* CoRre();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_hextile", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Hextile();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_zlib", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Zlib();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_tight", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Tight();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_zlibhex", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Zlibhex();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_zrle", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Zrle();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Jpeg();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_open_h264", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* OpenH264();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_tight_png", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* TightPng();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_cursor", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Cursor();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_extended_desktop_size", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ExtendedDesktopSize();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_extended_clipboard", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ExtendedClipboard();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_ard_display_info", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ArdDisplayInfo();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_ard_display_info_2", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ArdDisplayInfo2();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_ard_cursor_image_alpha", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ArdCursorImageAlpha();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_ard_cursor_position", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ArdCursorPosition();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_desktop_size", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* DesktopSize();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_continuous_updates", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* ContinuousUpdates();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_fence", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* Fence();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_desktop_name", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* DesktopName();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_last_rect", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* LastRect();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_0", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel0();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_1", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel1();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_2", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel2();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_3", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel3();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_4", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel4();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_5", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel5();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_6", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel6();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_7", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel7();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_8", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel8();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_jpeg_quality_level_9", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern EncodingId* JpegQualityLevel9();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "EncodingId_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(EncodingId* handle);
}