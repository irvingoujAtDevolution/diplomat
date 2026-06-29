using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Foo
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Foo_get_bar", CallingConvention = CallingConvention.Cdecl)]
internal static unsafe extern Bar* GetBar(Foo* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Foo_borrow_wrapped", CallingConvention = CallingConvention.Cdecl)]
internal static unsafe extern Foo* BorrowWrapped(WrappedFoo wrapped);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Foo_new_static_for_test", CallingConvention = CallingConvention.Cdecl)]
internal static unsafe extern Foo* NewStaticForTest();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Foo_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Foo* handle);
}