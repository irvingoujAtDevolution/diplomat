using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct StoredTraitHolder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredTraitHolder_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern StoredTraitHolder* New(DiplomatTraitStruct_StoredSendSyncTrait t);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredTraitHolder_call_compute", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultIntFFIError CallCompute(StoredTraitHolder* handle, int x);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredTraitHolder_call_from_threads", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultIntFFIError CallFromThreads(StoredTraitHolder* handle, uint threads, uint perThread);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredTraitHolder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(StoredTraitHolder* handle);
}