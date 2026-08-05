using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SecurityChoiceV33
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityChoiceV33_decode", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSecurityChoiceV33IronVncError Decode(DiplomatSliceU8 data);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityChoiceV33_get_enum_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityChoiceV33Enum GetEnumType(SecurityChoiceV33* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityChoiceV33_get_success", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSecurityChoiceV33SuccessIronVncError GetSuccess(SecurityChoiceV33* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityChoiceV33_get_failure", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSecurityChoiceV33FailureIronVncError GetFailure(SecurityChoiceV33* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityChoiceV33_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SecurityChoiceV33* handle);
}