using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultFinalizerDependentFinalizerBorrowingError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal FinalizerDependent* ok;
        [FieldOffset(0)] internal FinalizerBorrowingError* err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe FinalizerDependent* Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");
    public unsafe FinalizerBorrowingError* Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");
}