using System;
using System.Runtime.InteropServices;

namespace Devolutions.IronVnc.Raw;

using Devolutions.IronVnc;
using Devolutions.IronVnc.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultClientConnectorStateExchangeSecurityIronVncError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal ClientConnectorStateExchangeSecurity* ok;
        [FieldOffset(0)] internal IronVncError* err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe ClientConnectorStateExchangeSecurity* Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");
    public unsafe IronVncError* Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");
}