using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DeterministicDropProbe
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DeterministicDropProbe_create", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DeterministicDropProbe* Create();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DeterministicDropProbe_reset_probe", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void ResetProbe();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DeterministicDropProbe_drop_count", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern ulong DropCount();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DeterministicDropProbe_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(DeterministicDropProbe* handle);
}