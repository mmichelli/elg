using Microsoft.UI.Xaml;

namespace NoteTaker;

public partial class App : Application
{
    private Window? window;
    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) => Note(e.Exception);
    }
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            window = new MainWindow();
            window.Activate();
        }
        catch (System.Exception e) { Note(e); throw; }
    }

    /// What went wrong, in a file the user can send: %LOCALAPPDATA%\NoteTaker\crash.txt
    private static void Note(System.Exception e)
    {
        try
        {
            var dir = System.IO.Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData), "NoteTaker");
            System.IO.Directory.CreateDirectory(dir);
            System.IO.File.AppendAllText(System.IO.Path.Combine(dir, "crash.txt"), $"{System.DateTime.Now:s}\n{e}\n\n");
        }
        catch (System.Exception) { }
    }
}
