using System;

namespace Somelib;

public class SliceParseErrorException : Exception
{
    public SliceParseError Inner { get; }

    public SliceParseErrorException(SliceParseError inner) : base(
        $"SliceParseError: {inner}"
    )
    {
        Inner = inner;
    }
}