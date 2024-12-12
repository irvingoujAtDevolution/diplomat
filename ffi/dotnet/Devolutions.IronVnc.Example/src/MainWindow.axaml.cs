using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Avalonia.Threading;
using System.Diagnostics;
using System.Runtime.InteropServices;
using Image = Avalonia.Controls.Image;

namespace Devolutions.IronVnc.Example;

public partial class MainWindow : Window
{

    IronVnc ironVnc;
    IronVncConfig config = IronVncConfig.GetInstance();
    Image canvas;
    private CancellationTokenSource? terminator;

    public MainWindow()
    {
        InitializeComponent();
        ironVnc = new IronVnc(config);
        canvas = this.FindControl<Image>("VncImage")!;
        var width = canvas.Width;
        var height = canvas.Height;
        BeforeConnectSetup();

        _ = startConnection(
            width,
            height
        );
    }


    private async Task startConnection(
        double width,
        double height
    )
    {
        RegisterServerEvents();

        var connectResult = await ironVnc.Connect();
        if (connectResult.connectionResultType == ConnectResultType.Failed)
        {
            Console.WriteLine("Connection failed");
            return;
        }
        else if (connectResult.connectionResultType == ConnectResultType.TransportUpgrade)
        {
            Console.WriteLine("Transport upgrade");
            throw new NotImplementedException();
        }

        var ignitionSessionResult = await ironVnc.IgniteSession(connectResult, (ushort)width, (ushort)height);

        if (ignitionSessionResult.terminated)
        {
            throw new Exception("Ignite Session Failed");
        }

        terminator = ironVnc.StartActiveSession(ignitionSessionResult.readyToProcess!);
    }

    private void RegisterServerEvents()
    {
        ironVnc.FramebufferUpdatedEvent += (sender, imgRegion) =>
        {
            var height = imgRegion.GetHeight();
            var width = imgRegion.GetWidth();
            var top = imgRegion.GetTop();
            var left = imgRegion.GetLeft();
            var buffer = imgRegion.GetRgbaBuf();
            var bufferBytes = new byte[buffer.Len()];
            buffer.Fill(bufferBytes);
            render(top, left, height, width, bufferBytes);
        };

        ironVnc.FramebufferResizedEvent += (sender, resized) =>
        {
            var width = resized.GetWidth();
            var height = resized.GetHeight();
            Dispatcher.UIThread.Invoke(() =>
            {
                var bitmap = new WriteableBitmap(new PixelSize((int)width, (int)height),
                    new Vector(96, 96),
                    PixelFormat.Rgba8888, AlphaFormat.Opaque
                );
                canvas.Source = bitmap;
            });
        };

        ironVnc.NewDisplaysAvailableEvent += (sender, displays) =>
        {
            var display = displays.Next();
            var width = display.GetWidth();
            var height = display.GetHeight();
            Dispatcher.UIThread.Invoke(() =>
            {
                var bitmap = new WriteableBitmap(new PixelSize((int)width, (int)height),
                    new Vector(96, 96),
                    PixelFormat.Rgba8888, AlphaFormat.Opaque
                );
                canvas.Source = bitmap;
            });
        };

    }

    private void BeforeConnectSetup()
    {
        if (canvas == null)
        {
            Trace.TraceError("Error finding Image control");
            throw new NullReferenceException("image control not found");
        }


        KeyDown += (_, arg) =>
        {
            var physicalKey = arg.PhysicalKey;
            var unicodeKey = arg.KeySymbol;
            var keys = KeyMapper.map(physicalKey, unicodeKey);
            foreach (var key in keys)
            {
                ironVnc.userEventChannel.Writer.TryWrite(UserEvent.Key(true, key));
            }
        };

        KeyUp += (_, arg) =>
        {
            var physicalKey = arg.PhysicalKey;
            var unicodeKey = arg.KeySymbol;
            var keys = KeyMapper.map(physicalKey, unicodeKey);
            foreach (var key in keys)
            {
                ironVnc.userEventChannel.Writer.TryWrite(UserEvent.Key(false, key));
            }

        };

        canvas.SizeChanged += (_, arg) =>
        {
            var newSize = arg.NewSize;
            var width = newSize.Width;
            var height = newSize.Height;
            Console.WriteLine("Resize requested");
            ironVnc.userEventChannel.Writer.TryWrite(UserEvent.SetDesktopSize(width, height));
        };

    }

    private void OnPointerMoved(object sender, PointerEventArgs e)
    {
        var position = e.GetPosition((Visual?)sender);
        var x = (ushort)position.X;
        var y = (ushort)position.Y;
        ironVnc.userEventChannel.Writer.TryWrite(UserEvent.PointerMoved(x, y));
    }

    private void OnPointerButtonEvent(object sender, PointerUpdateKind mouseButton, bool press)
    {
        MouseButton buttonType = mouseButton switch
        {
            PointerUpdateKind.LeftButtonPressed => MouseButton.Left,
            PointerUpdateKind.RightButtonPressed => MouseButton.Right,
            PointerUpdateKind.MiddleButtonPressed => MouseButton.Middle,
            PointerUpdateKind.XButton1Pressed => MouseButton.X1,
            PointerUpdateKind.XButton2Pressed => MouseButton.X2,
            PointerUpdateKind.LeftButtonReleased => MouseButton.Left,
            PointerUpdateKind.MiddleButtonReleased => MouseButton.Middle,
            PointerUpdateKind.RightButtonReleased => MouseButton.Right,
            PointerUpdateKind.XButton1Released => MouseButton.X1,
            PointerUpdateKind.XButton2Released => MouseButton.X2,
            PointerUpdateKind.Other => throw new NotImplementedException(),
            _ => throw new NotImplementedException(),
        };
        ironVnc.userEventChannel.Writer.TryWrite(UserEvent.MouseButton(press, buttonType));

    }

    private void OnPointerPressed(object sender, PointerPressedEventArgs e)
    {
        PointerUpdateKind mouseButton = e.GetCurrentPoint((Visual?)sender).Properties.PointerUpdateKind;
        OnPointerButtonEvent(sender, mouseButton, true);
    }

    private void OnTerminateButtonClick(object sender, RoutedEventArgs e)
    {
        terminator?.Cancel();
    }

    private void OnPointerReleased(object sender, PointerReleasedEventArgs e)
    {
        PointerUpdateKind mouseButton = e.GetCurrentPoint((Visual?)sender).Properties.PointerUpdateKind;
        OnPointerButtonEvent(sender, mouseButton, false);
    }

    private void render(
        nuint top,
        nuint left,
        nuint height,
        nuint width,
        byte[] buffer
    )
    {
        if ((int)(height * width * 4) != buffer.Length)
        {
            throw new ArgumentException(
                "Buffer length does not match width and height"
                );
        };
        Dispatcher.UIThread.Invoke(() =>
        {
            try
            {
                if (canvas is not { Source: WriteableBitmap writableBitmap })
                {
                    throw new Exception("Canvas source is not a WritableBitmap");  
                }

                using (var bitmap = writableBitmap.Lock())
                {
                    unsafe
                    {
                        var bitmapSpan = new Span<byte>((void*)bitmap.Address, bitmap.Size.Width * bitmap.Size.Height * 4);
                        for (var row = top; row < (top + height); row++)
                        {
                            for (var col = left; col < (left + width); col++)
                            {
                                int rowInt = (int)row;
                                int colInt = (int)col;
                                int bitIndex = (rowInt * bitmap.Size.Width + colInt) * 4;


                                int bufferRowInt = rowInt - (int)top;
                                int bufferColInt = colInt - (int)left;
                                int bufferIndex = (bufferRowInt * (int)width + bufferColInt) * 4;

                                IntPtr bitmapAddrAtIndex = bitmap.Address + bitIndex;
                                Marshal.Copy(buffer, bufferIndex, bitmapAddrAtIndex, 4);
                            }
                        }
                    }

                    canvas!.InvalidateVisual();
                }
            }
            catch (Exception e)
            {
                Trace.TraceError("Error rendering: " + e.Message);
                Console.WriteLine("Rendering error: " + e.Message);
            }
        });
    }

}
