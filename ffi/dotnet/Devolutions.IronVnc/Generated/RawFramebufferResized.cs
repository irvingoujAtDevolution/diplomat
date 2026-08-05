using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FramebufferResized
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferResized_get_width", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetWidth(FramebufferResized* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferResized_get_height", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetHeight(FramebufferResized* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferResized_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FramebufferResized* handle);
}