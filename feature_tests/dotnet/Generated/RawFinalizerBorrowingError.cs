using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct FinalizerBorrowingError
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerBorrowingError_ping", CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.U1)]
    internal static unsafe extern bool Ping(FinalizerBorrowingError* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "FinalizerBorrowingError_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(FinalizerBorrowingError* handle);
}