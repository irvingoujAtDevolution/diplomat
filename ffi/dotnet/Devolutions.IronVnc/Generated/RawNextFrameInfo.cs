using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct NextFrameInfo
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "NextFrameInfo_frame_length", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultOptionalUsizeIronVncError FrameLength(NextFrameInfo* handle, DiplomatSliceU8 data);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "NextFrameInfo_hint", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DynHint* Hint(NextFrameInfo* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "NextFrameInfo_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(NextFrameInfo* handle);
}