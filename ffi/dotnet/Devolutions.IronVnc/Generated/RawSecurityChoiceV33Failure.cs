using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SecurityChoiceV33Failure
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecurityChoiceV33Failure_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SecurityChoiceV33Failure* handle);
}