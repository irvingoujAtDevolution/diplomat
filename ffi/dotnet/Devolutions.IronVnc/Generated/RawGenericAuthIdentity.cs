using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct GenericAuthIdentity
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "GenericAuthIdentity_new_with_os_rand", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern GenericAuthIdentity* NewWithOsRand(DiplomatSliceU8 username, DiplomatSliceU8 password);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "GenericAuthIdentity_set_verify_server_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void SetVerifyServerKey(GenericAuthIdentity* handle, [MarshalAs(UnmanagedType.U1)] bool verify);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "GenericAuthIdentity_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(GenericAuthIdentity* handle);
}