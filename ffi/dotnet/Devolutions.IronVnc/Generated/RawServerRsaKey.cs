using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ServerRsaKey
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ServerRsaKey_modulus", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatSliceU8 Modulus(ServerRsaKey* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ServerRsaKey_public_exponent", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatSliceU8 PublicExponent(ServerRsaKey* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ServerRsaKey_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ServerRsaKey* handle);
}