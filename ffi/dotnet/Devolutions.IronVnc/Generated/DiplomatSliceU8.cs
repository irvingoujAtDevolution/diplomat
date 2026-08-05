using System.Runtime.InteropServices;

namespace Devolutions.IronVnc.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct DiplomatSliceU8
{
    public byte* Ptr;
    public nuint Len;
}