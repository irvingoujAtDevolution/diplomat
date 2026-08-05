using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct PointerMoved
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerMoved_get_x", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetX(PointerMoved* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerMoved_get_y", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ushort GetY(PointerMoved* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "PointerMoved_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(PointerMoved* handle);
}