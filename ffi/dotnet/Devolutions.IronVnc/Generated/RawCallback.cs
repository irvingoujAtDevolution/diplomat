using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct Callback
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Callback_call", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError Call(Callback* handle, Session* session, WriteBuf* outBuffer);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "Callback_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(Callback* handle);
}