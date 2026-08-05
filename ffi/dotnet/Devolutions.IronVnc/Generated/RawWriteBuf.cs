using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct WriteBuf
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "WriteBuf_filled", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatSliceU8 Filled(WriteBuf* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "WriteBuf_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern WriteBuf* New();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "WriteBuf_clear", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Clear(WriteBuf* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "WriteBuf_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(WriteBuf* handle);
}