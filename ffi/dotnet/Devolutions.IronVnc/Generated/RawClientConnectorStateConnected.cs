using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorStateConnected
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateConnected_get_version", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersion* GetVersion(ClientConnectorStateConnected* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateConnected_get_security", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityType* GetSecurity(ClientConnectorStateConnected* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateConnected_get_authenticated_data", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern AuthenticatedData* GetAuthenticatedData(ClientConnectorStateConnected* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateConnected_get_server_init", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ServerInit* GetServerInit(ClientConnectorStateConnected* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateConnected_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorStateConnected* handle);
}