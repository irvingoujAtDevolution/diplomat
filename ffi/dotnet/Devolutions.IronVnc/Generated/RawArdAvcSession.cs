using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ArdAvcSession
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSession_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultArdAvcSessionIronVncError New([MarshalAs(UnmanagedType.U1)] bool isIpv6, DiplomatSliceU8 sendMasterKey, DiplomatSliceU8 recvMasterKey);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSession_decrypt_received_packet", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultArdAvcMessageIronVncError DecryptReceivedPacket(ArdAvcSession* handle, DiplomatSliceU8 raw);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSession_encrypt_rtcp", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVecU8IronVncError EncryptRtcp(ArdAvcSession* handle, DiplomatSliceU8 bytes);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSession_ard_avc_encoding_id", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern int ArdAvcEncodingId();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ArdAvcSession_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ArdAvcSession* handle);
}