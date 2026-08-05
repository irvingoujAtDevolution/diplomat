using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Clipboard
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Clipboard_get_kind", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ClipboardKind GetKind(Clipboard* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Clipboard_get_text", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError GetText(Clipboard* handle, DiplomatWrite* writeable);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Clipboard_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Clipboard* handle);
}