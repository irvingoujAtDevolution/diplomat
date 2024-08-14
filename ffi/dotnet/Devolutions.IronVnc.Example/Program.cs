using Avalonia;
using Devolutions.IronVnc;
using Devolutions.IronVnc.Example;


class Program
{
    [STAThread]
    static void Main(string[] args)
    {
        ConfigManager.GetInstance().ProcessArguments(args);
        try
        {
            BuildAvaloniaApp()
            .StartWithClassicDesktopLifetime(args);
        }
        catch (Exception e)
        {
            Console.WriteLine(e);
        }

    }

    public static AppBuilder BuildAvaloniaApp()
      => AppBuilder.Configure<App>()
          .UsePlatformDetect()
          .WithInterFont();

}