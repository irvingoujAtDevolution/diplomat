using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerSource
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_create", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerSource* Create();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_make_dependent", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerDependent* MakeDependent(FinalizerSource* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_maybe_dependent", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerDependent* MaybeDependent(FinalizerSource* handle, [MarshalAs(UnmanagedType.U1)] bool some);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_try_dependent", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultFinalizerDependentUnit TryDependent(FinalizerSource* handle, [MarshalAs(UnmanagedType.U1)] bool fail);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_try_custom", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultFinalizerDependentFinalizerBorrowingError TryCustom(FinalizerSource* handle, [MarshalAs(UnmanagedType.U1)] bool fail);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_make_transitive_bridge", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern FinalizerTransitiveBridge* MakeTransitiveBridge(FinalizerSource* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_reset_probe", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void ResetProbe();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_source_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong SourceDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_dependent_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong DependentDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_bad_order_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong BadOrderDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_error_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong ErrorDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_error_bad_order_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong ErrorBadOrderDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_multi_dependent_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong MultiDependentDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_multi_bad_order_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong MultiBadOrderDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_transitive_bridge_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong TransitiveBridgeDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_transitive_leaf_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong TransitiveLeafDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_transitive_bad_order_drops", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong TransitiveBadOrderDrops();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_id", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong Id(FinalizerSource* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_source_drops_for", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong SourceDropsFor(ulong id);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_dependent_drops_for", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong DependentDropsFor(ulong id);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_bad_order_drops_for", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong BadOrderDropsFor(ulong id);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerSource_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerSource* handle);
}