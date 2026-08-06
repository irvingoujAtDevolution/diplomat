using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CrossStaticSource
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticSource_create", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossStaticSource* Create();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticSource_reset_probe", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void ResetProbe();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticSource_source_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong SourceDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticSource_dependent_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong DependentDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticSource_bad_order_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong BadOrderDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossStaticSource_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CrossStaticSource* handle);
}