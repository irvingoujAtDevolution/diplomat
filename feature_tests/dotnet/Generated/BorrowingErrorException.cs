using System;

namespace Somelib;

public class BorrowingErrorException : Exception
{
    public BorrowingError Inner { get; }

    public BorrowingErrorException(BorrowingError inner) : base(
        $"BorrowingError: {inner}"
    )
    {
        Inner = inner;
    }
}