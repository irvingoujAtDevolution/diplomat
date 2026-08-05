using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorStateTransportUpgrade
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateTransportUpgrade_get_version", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersion* GetVersion(ClientConnectorStateTransportUpgrade* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateTransportUpgrade_get_security", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityType* GetSecurity(ClientConnectorStateTransportUpgrade* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateTransportUpgrade_get_upgrade_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern TransportUpgrade* GetUpgradeType(ClientConnectorStateTransportUpgrade* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateTransportUpgrade_get_handshake", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityHandshake* GetHandshake(ClientConnectorStateTransportUpgrade* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateTransportUpgrade_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorStateTransportUpgrade* handle);
}