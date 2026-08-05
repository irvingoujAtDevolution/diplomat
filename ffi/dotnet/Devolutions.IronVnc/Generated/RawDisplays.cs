using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Displays
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Displays_next", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DisplayCtxWithId* Next(Displays* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Displays_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Displays* handle);
}