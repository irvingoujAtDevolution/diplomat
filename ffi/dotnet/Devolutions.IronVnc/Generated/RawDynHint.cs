using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DynHint
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DynHint_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(DynHint* handle);
}