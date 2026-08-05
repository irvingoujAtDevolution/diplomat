using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ProtocolVersion
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ProtocolVersion_decode", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultProtocolVersionIronVncError Decode(DiplomatSliceU8 data);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ProtocolVersion_get_version_const", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersionConst GetVersionConst(ProtocolVersion* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ProtocolVersion_encode_buf", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultNUIntIronVncError EncodeBuf(ProtocolVersion* handle, WriteBuf* output);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ProtocolVersion_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ProtocolVersion* handle);
}