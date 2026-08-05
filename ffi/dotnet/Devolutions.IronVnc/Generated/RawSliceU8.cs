using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SliceU8
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SliceU8_len", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint Len(SliceU8* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SliceU8_is_empty", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool IsEmpty(SliceU8* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SliceU8_fill", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError Fill(SliceU8* handle, DiplomatSliceMutU8 toFill);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SliceU8_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SliceU8* handle);
}