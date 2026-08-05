using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorState
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorState_get_enum_type", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ClientConnectorStateEnum GetEnumType(ClientConnectorState* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorState_get_exchange_security", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultClientConnectorStateExchangeSecurityIronVncError GetExchangeSecurity(ClientConnectorState* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorState_get_connected", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultClientConnectorStateConnectedIronVncError GetConnected(ClientConnectorState* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorState_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorState* handle);
}