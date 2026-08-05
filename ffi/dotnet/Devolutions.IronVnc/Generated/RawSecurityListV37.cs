using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SecurityListV37
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityListV37_decode", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSecurityListV37IronVncError Decode(DiplomatSliceU8 data);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityListV37_get_enum_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityListV37Enum GetEnumType(SecurityListV37* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityListV37_get_success", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSecurityListV37SuccessIronVncError GetSuccess(SecurityListV37* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityListV37_get_failure", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSecurityListV37FailureIronVncError GetFailure(SecurityListV37* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityListV37_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SecurityListV37* handle);
}