using System;

namespace Somelib;

public class FinalizerBorrowingErrorException : Exception
{
    public FinalizerBorrowingError Inner { get; }

    public FinalizerBorrowingErrorException(FinalizerBorrowingError inner) : base(
        $"FinalizerBorrowingError: {inner}"
    )
    {
        Inner = inner;
    }
}