namespace Devolutions.IronVnc;

public enum SessionEventEnum : int
{
    FramebufferSetResizing = 0,
    FramebufferResized = 1,
    FramebufferUpdated = 2,
    PointerIconRestored = 3,
    PointerHidden = 4,
    PointerIconChanged = 5,
    PointerMoved = 6,
    Clipboard = 7,
    Callback = 8,
    Custom = 9,
    FileTransfer = 10,
    NewDisplaysAvailable = 11,
    Chat = 12,
    Terminate = 13,
}