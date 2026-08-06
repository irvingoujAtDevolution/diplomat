using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerMultiFactory
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerMultiFactory_make", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerMultiDependent* Make(FinalizerSource* first, FinalizerSource* second, FinalizerSource* third);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerMultiFactory_make_with_payload", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerMultiDependent* MakeWithPayload(FinalizerSource* first, FinalizerSource* second, FinalizerSource* third, DiplomatSliceU8 payload);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerMultiFactory_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerMultiFactory* handle);
}