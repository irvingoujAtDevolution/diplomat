using System;
using System.Runtime.InteropServices;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

namespace Devolutions.IronVnc.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct BuilderBuildResult
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "BuilderBuildResult_take_session", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultSessionIronVncError TakeSession(BuilderBuildResult* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "BuilderBuildResult_take_must_poll", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultMustPollIronVncError TakeMustPoll(BuilderBuildResult* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "BuilderBuildResult_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(BuilderBuildResult* handle);
}