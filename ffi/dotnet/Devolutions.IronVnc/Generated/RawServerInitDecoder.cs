using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ServerInitDecoder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ServerInitDecoder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ServerInitDecoder* handle);
}