using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CrossInstanceSource
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceSource_create", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossInstanceSource* Create();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceSource_reset_probe", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void ResetProbe();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceSource_source_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong SourceDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceSource_dependent_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong DependentDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceSource_bad_order_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong BadOrderDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceSource_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CrossInstanceSource* handle);
}