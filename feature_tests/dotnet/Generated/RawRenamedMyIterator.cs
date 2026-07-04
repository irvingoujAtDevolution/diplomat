using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedMyIterator
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_MyIterator_next", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatOptionByte Next(RenamedMyIterator* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_MyIterator_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedMyIterator* handle);
}