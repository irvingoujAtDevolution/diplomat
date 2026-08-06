using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CrossInstanceFactory
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceFactory_create", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossInstanceFactory* Create();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceFactory_make", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CrossInstanceDependent* Make(CrossInstanceFactory* handle, CrossInstanceSource* source);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CrossInstanceFactory_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CrossInstanceFactory* handle);
}