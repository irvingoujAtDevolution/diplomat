using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct ImgVecRgbU8
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "ImgVecRgbU8_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(ImgVecRgbU8* handle);
}