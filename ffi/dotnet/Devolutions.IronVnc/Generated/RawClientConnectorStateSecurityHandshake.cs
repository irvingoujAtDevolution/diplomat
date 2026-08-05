using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ClientConnectorStateSecurityHandshake
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateSecurityHandshake_get_version", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ProtocolVersion* GetVersion(ClientConnectorStateSecurityHandshake* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateSecurityHandshake_get_handshake", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecurityHandshake* GetHandshake(ClientConnectorStateSecurityHandshake* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ClientConnectorStateSecurityHandshake_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ClientConnectorStateSecurityHandshake* handle);
}