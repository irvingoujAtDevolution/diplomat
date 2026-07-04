using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedComparable
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_Comparable_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedComparable* New(byte @int);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_Comparable_cmp", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern sbyte Cmp(RenamedComparable* handle, RenamedComparable* other);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_Comparable_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedComparable* handle);
}