using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct OptionalUsize
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "OptionalUsize_is_some", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool IsSome(OptionalUsize* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "OptionalUsize_unwrap", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint Unwrap(OptionalUsize* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "OptionalUsize_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(OptionalUsize* handle);
}