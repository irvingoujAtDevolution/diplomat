using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct RenamedMyIterable
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_MyIterable_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedMyIterable* New(DiplomatSliceU8 x);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_MyIterable_iter", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern RenamedMyIterator* Iter(RenamedMyIterable* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "namespace_MyIterable_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(RenamedMyIterable* handle);
}