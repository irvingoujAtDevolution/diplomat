using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorStateWaitForSecurityResult
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForSecurityResult_get_version", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersion* GetVersion(ClientConnectorStateWaitForSecurityResult* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForSecurityResult_get_security", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityType* GetSecurity(ClientConnectorStateWaitForSecurityResult* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForSecurityResult_get_server_init_decoder", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ServerInitDecoder* GetServerInitDecoder(ClientConnectorStateWaitForSecurityResult* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForSecurityResult_get_authenticated_data", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern AuthenticatedData* GetAuthenticatedData(ClientConnectorStateWaitForSecurityResult* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForSecurityResult_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorStateWaitForSecurityResult* handle);
}