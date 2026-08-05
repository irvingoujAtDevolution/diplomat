using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Key
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Key_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Key* handle);
}