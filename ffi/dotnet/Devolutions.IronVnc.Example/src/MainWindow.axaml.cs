using Avalonia;
using Avalonia.Controls;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Avalonia.Threading;
using System.Diagnostics;
using Image = Avalonia.Controls.Image;

namespace Devolutions.IronVnc.Example;

public partial class MainWindow : Window
{

    IronVnc ironVnc;
    ConfigManager config = ConfigManager.GetInstance();
    Image canvas;

    private int width = 1980;
    private int height = 1200;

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
        ironVnc.repaintEvent += (sender, imgRegion) =>
        {
            var height = imgRegion.GetHeight();
            var width = imgRegion.GetWidth();
            var buffer = imgRegion.GetRgbaBuf();
            var bufferBytes = new byte[buffer.Len()];
            buffer.Fill(bufferBytes);
            render(height, width, bufferBytes);
        };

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

        var ignitSessionRes = await ironVnc.IgniteSession(connectResult.connected!, (ushort)width, (ushort)height);

        ironVnc.StartActiveSession(ignitSessionRes.readyToProcess!);
    }

    private void BeforeConnectSetup()
    {
        if (canvas == null)
        {
            Trace.TraceError("Error finding Image control");
            throw new NullReferenceException("image control not found");
        }

        var bitmap = new WriteableBitmap(new PixelSize(width, height),
            new Vector(96, 96),
            PixelFormat.Rgba8888, AlphaFormat.Opaque
        );
        canvas.Source = bitmap;
    }

    private void render(
        nuint height,
        nuint width,
        byte[] buffer
    )
    {
        Dispatcher.UIThread.Invoke(() =>
{
    try
    {

        if (canvas is not { Source: WriteableBitmap writableBitmap })
        {

            throw new InvalidOperationException("canvas is not writable bitmap");
        }

        var currentBitmapSize = writableBitmap.Size.Width * writableBitmap.Size.Height * 4;
        if (Math.Abs(buffer.Length - currentBitmapSize) > 1)
        {
            var newBitmap =
                new WriteableBitmap(new PixelSize((int)width, (int)height),
                    new Vector(96, 96), PixelFormat.Rgba8888, AlphaFormat.Opaque);
            canvas.Source = newBitmap;
            writableBitmap = newBitmap;
        }

        using (var bitmap = writableBitmap.Lock())
        {
            unsafe
            {
                var bitmapSpan = new Span<byte>((void*)bitmap.Address,
                    bitmap.Size.Width * bitmap.Size.Height * (bitmap.Format.BitsPerPixel / 8));
                bitmapSpan.Clear();
                var bufferSpan = new Span<byte>(buffer);
                if (buffer.Length > bitmapSpan.Length)
                {
                    throw new InvalidOperationException("buffer size does not match");
                }
                else
                {
                    bufferSpan.CopyTo(bitmapSpan);
                }
            }
        }
        canvas!.InvalidateVisual();
    }
    catch (Exception e)
    {
        Trace.TraceError("error rendering");
        Console.WriteLine("rendering error: " + e.Message);
    }
});
    }
}
