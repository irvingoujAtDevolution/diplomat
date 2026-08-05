using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SecuritySelector
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecuritySelector_new_iron_security_selector", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecuritySelector* NewIronSecuritySelector();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecuritySelector_new_iron_security_selector_with_dsm_plugin", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SecuritySelector* NewIronSecuritySelectorWithDsmPlugin();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SecuritySelector_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SecuritySelector* handle);
}