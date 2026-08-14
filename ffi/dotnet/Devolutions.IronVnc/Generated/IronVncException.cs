using System;

namespace Devolutions.IronVnc;

/// <summary>
/// If <c>IronVncError</c> is an opaque error that borrows from an opaque
/// parameter or the receiver, that dependency is retained by <c>Inner</c>'s
/// own native resource state (see <c>RustHandle.cs</c>) rather than by
/// this exception class — so no separate keep-alive plumbing is needed here.
/// </summary>
public class IronVncException : Exception
{
    public IronVncError Inner { get; }

    public IronVncException(IronVncError inner) : base(
        inner.ToDisplay()
    )
    {
        Inner = inner;
    }
}