using Microsoft.UI.Xaml;

namespace Elg;

public partial class App : Application
{
    private Window? window;
    public App()
    {
        MoveFromOldName();
        InitializeComponent();
        UnhandledException += (_, e) => Note(e.Exception);
    }
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            // Not before: WinUI's resources cannot be changed while the app itself is being made.
            Theme.Wear(this);
            window = new MainWindow();
            window.Activate();
        }
        catch (System.Exception e) { Note(e); throw; }
    }

    /// The app was called Note Taker before it was Elg: its folder moves over,
    /// once.  A folder already under the new name is never touched.
    private static void MoveFromOldName()
    {
        var local = System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData);
        var (old, now) = (System.IO.Path.Combine(local, "NoteTaker"), System.IO.Path.Combine(local, "Elg"));
        try { if (!System.IO.Directory.Exists(now) && System.IO.Directory.Exists(old)) System.IO.Directory.Move(old, now); }
        catch (System.Exception) { }
    }

    /// What went wrong, in a file the user can send: %LOCALAPPDATA%\Elg\crash.txt
    public static void Note(System.Exception e)
    {
        try
        {
            var dir = System.IO.Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData), "Elg");
            System.IO.Directory.CreateDirectory(dir);
            System.IO.File.AppendAllText(System.IO.Path.Combine(dir, "crash.txt"), $"{System.DateTime.Now:s}\n{e}\n\n");
        }
        catch (System.Exception) { }
    }
}
