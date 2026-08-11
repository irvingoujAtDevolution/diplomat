using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnector
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultClientConnectorIronVncError New(GenericAuthIdentity* authIdentity, SecuritySelector* securitySelector);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_new_with_ard_session_selection", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultClientConnectorIronVncError NewWithArdSessionSelection(GenericAuthIdentity* authIdentity, SecuritySelector* securitySelector, ArdSessionSelectionTarget target);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_get_state", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ClientConnectorState* GetState(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_next_frame_info", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern NextFrameInfo* NextFrameInfo(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_set_preconnection_blob", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError SetPreconnectionBlob(ClientConnector* handle, uint preconnectionId, DiplomatSliceU8 preconnectionBlob);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_step", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultNUIntIronVncError Step(ClientConnector* handle, DiplomatSliceU8 input, WriteBuf* output);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_step_no_input", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultNUIntIronVncError StepNoInput(ClientConnector* handle, WriteBuf* output);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_mark_transport_as_upgraded", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void MarkTransportAsUpgraded(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_get_security_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityType* GetSecurityType(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_get_ra2_cipher", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Ra2Cipher* GetRa2Cipher(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_get_pending_server_rsa_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ServerRsaKey* GetPendingServerRsaKey(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_approve_server_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void ApproveServerKey(ClientConnector* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnector_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnector* handle);
}