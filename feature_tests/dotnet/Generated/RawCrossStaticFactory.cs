using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CrossStaticFactory
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticFactory_make", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossStaticDependent* Make(CrossStaticSource* source);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticFactory_make_with_payload", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossStaticDependent* MakeWithPayload(CrossStaticSource* source, DiplomatSliceU8 payload);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticFactory_reborrow_with_payload", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossStaticSource* ReborrowWithPayload(CrossStaticSource* source, DiplomatSliceU8 payload);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticFactory_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CrossStaticFactory* handle);
}