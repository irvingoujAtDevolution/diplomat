using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FramebufferUpdated
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferUpdated_get_top", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetTop(FramebufferUpdated* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferUpdated_get_left", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetLeft(FramebufferUpdated* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferUpdated_get_width", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetWidth(FramebufferUpdated* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferUpdated_get_height", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetHeight(FramebufferUpdated* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FramebufferUpdated_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FramebufferUpdated* handle);
}