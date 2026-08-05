using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct VecU8
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "VecU8_len", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint Len(VecU8* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "VecU8_is_empty", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool IsEmpty(VecU8* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "VecU8_fill", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError Fill(VecU8* handle, DiplomatSliceMutU8 toFill);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "VecU8_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(VecU8* handle);
}