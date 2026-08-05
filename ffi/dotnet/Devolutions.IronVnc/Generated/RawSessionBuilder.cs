using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SessionBuilder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SessionBuilder* New(ServerInit* serverInit);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_default_encoding", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithDefaultEncoding(SessionBuilder* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_preset", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithPreset(SessionBuilder* handle, Preset* preset);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_default_encoding_filter", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithDefaultEncodingFilter(SessionBuilder* handle, ProtocolVersion* protocolVersion);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_desktop_size", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithDesktopSize(SessionBuilder* handle, ushort width, ushort height);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_forced_encoding", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithForcedEncoding(SessionBuilder* handle, ProtocolVersion* protocolVersion, int encodingId);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_source_pixel_format", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithSourcePixelFormat(SessionBuilder* handle, byte bitsPerPixel, byte depth, [MarshalAs(UnmanagedType.U1)] bool bigEndian, [MarshalAs(UnmanagedType.U1)] bool trueColor, ushort redMax, ushort greenMax, ushort blueMax, byte redShift, byte greenShift, byte blueShift);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_with_setup_action", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultVoidIronVncError WithSetupAction(SessionBuilder* handle, SetupAction* setUpAction);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_build", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultBuilderBuildResultIronVncError Build(SessionBuilder* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SessionBuilder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SessionBuilder* handle);
}