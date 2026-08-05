namespace Devolutions.IronVnc;

public enum IronVncErrorKind : int
{
    Generic = 0,
    Consumed = 1,
    IncorrectEnumType = 2,
    NotEnoughBytes = 3,
    InvalidMessage = 4,
    FieldTooBig = 5,
    UnexpectedMessageType = 6,
    ConnectorError = 7,
    BufferTooSmall = 8,
    OutOfBounds = 9,
    UnknownKeyboardKey = 10,
}