using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FrameBuffer
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FrameBuffer_to_owned_sub_image", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ImgVecRgbU8* ToOwnedSubImage(FrameBuffer* handle, nuint x, nuint y, nuint width, nuint height);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FrameBuffer_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FrameBuffer* handle);
}