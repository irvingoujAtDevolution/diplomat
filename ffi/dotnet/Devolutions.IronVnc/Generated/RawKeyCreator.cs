using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct KeyCreator
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "KeyCreator_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern KeyCreator* New();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "KeyCreator_from_named_key", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultKeyIronVncError FromNamedKey(NamedKey key, KeyLocation keyLocation);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "KeyCreator_from_char", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultKeyIronVncError FromChar(uint c);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "KeyCreator_from_keysym", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern Key* FromKeysym(uint keysym);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "KeyCreator_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(KeyCreator* handle);
}