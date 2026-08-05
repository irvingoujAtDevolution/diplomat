using System;

namespace Devolutions.IronVnc;

public class IronVncException : Exception
{
    public IronVncError Inner { get; }
    private readonly object[] _edges;

    public IronVncException(IronVncError inner, params object[] edges) : base(
        inner.ToDisplay()
    )
    {
        Inner = inner;
        _edges = edges;
    }
}