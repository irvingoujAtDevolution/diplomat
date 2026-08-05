using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorStateExchangeSecurity
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateExchangeSecurity_get_version", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersion* GetVersion(ClientConnectorStateExchangeSecurity* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateExchangeSecurity_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorStateExchangeSecurity* handle);
}