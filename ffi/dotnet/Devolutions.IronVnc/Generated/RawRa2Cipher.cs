using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Ra2Cipher
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Ra2Cipher_encrypt", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultNUIntIronVncError Encrypt(Ra2Cipher* handle, DiplomatSliceU8 plaintext, WriteBuf* output);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Ra2Cipher_decrypt", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultNUIntIronVncError Decrypt(Ra2Cipher* handle, DiplomatSliceU8 frame, WriteBuf* output);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Ra2Cipher_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Ra2Cipher* handle);
}