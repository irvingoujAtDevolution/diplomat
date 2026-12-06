using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct TraitBuffer
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitBuffer_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern TraitBuffer* New(DiplomatSliceU8 v);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitBuffer_set", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Set(TraitBuffer* handle, DiplomatSliceU8 v);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitBuffer_get", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Get(TraitBuffer* handle, DiplomatWrite* writeable);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitBuffer_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(TraitBuffer* handle);
}