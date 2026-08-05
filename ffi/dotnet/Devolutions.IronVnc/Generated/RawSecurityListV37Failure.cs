using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SecurityListV37Failure
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityListV37Failure_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SecurityListV37Failure* handle);
}