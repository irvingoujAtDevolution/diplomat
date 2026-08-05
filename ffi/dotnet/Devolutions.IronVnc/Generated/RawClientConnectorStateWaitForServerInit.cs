using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorStateWaitForServerInit
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForServerInit_get_version", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersion* GetVersion(ClientConnectorStateWaitForServerInit* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForServerInit_get_security", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityType* GetSecurity(ClientConnectorStateWaitForServerInit* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForServerInit_get_server_init_decoder", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ServerInitDecoder* GetServerInitDecoder(ClientConnectorStateWaitForServerInit* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForServerInit_get_authenticated_data", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern AuthenticatedData* GetAuthenticatedData(ClientConnectorStateWaitForServerInit* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateWaitForServerInit_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorStateWaitForServerInit* handle);
}