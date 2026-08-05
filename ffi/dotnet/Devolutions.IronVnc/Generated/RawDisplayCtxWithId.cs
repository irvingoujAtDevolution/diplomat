using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DisplayCtxWithId
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DisplayCtxWithId_get_id", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern uint GetId(DisplayCtxWithId* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DisplayCtxWithId_get_width", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetWidth(DisplayCtxWithId* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DisplayCtxWithId_get_height", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint GetHeight(DisplayCtxWithId* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DisplayCtxWithId_get_scale_factor", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern double GetScaleFactor(DisplayCtxWithId* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DisplayCtxWithId_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(DisplayCtxWithId* handle);
}