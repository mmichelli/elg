using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Windows.UI;

namespace Elg;

/// The colours the app wears: Elg's own, as on the website
/// (docs/design-system.md), or the PC's.  Light or dark follows the PC.
public static class Theme
{
    /// Put on Elg's colours, unless the user chose the PC's.  WinUI reads the
    /// accent as the first window is made, so a change is worn from the next start.
    public static void Wear(Application app)
    {
        if (OfThePc()) return;
        // Light mode draws with the darker shades, dark mode with the lighter ones.
        app.Resources["SystemAccentColor"] = Hex(0x2F63B0);
        foreach (var (shade, colour) in new[] { ("Dark1", 0x2F63B0), ("Dark2", 0x274F8E), ("Dark3", 0x1D3159), ("Light1", 0x6F97D8), ("Light2", 0x8FB1EA), ("Light3", 0xB4CBF2) })
            app.Resources["SystemAccentColor" + shade] = Hex(colour);
        var colours = new ResourceDictionary();
        // The page is the ground itself, as in the other two apps: snow by day, the night sky by night.
        colours.ThemeDictionaries["Light"] = Page(ground: 0xF5F6F3, page: 0xF5F6F3, raised: 0xFFFFFF);
        colours.ThemeDictionaries["Default"] = Page(ground: 0x12161E, page: 0x12161E, raised: 0x232B3D);
        // Someone who needs a contrast theme keeps its colours. Without a set of its own, Windows takes the light one.
        colours.ThemeDictionaries["HighContrast"] = (ResourceDictionary)XamlReader.Load("""
            <ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
                <SolidColorBrush x:Key="ElgGroundBrush" Color="{ThemeResource SystemColorWindowColor}" />
                <SolidColorBrush x:Key="LayerFillColorDefaultBrush" Color="{ThemeResource SystemColorWindowColor}" />
                <SolidColorBrush x:Key="ElgRaisedBrush" Color="{ThemeResource SystemColorWindowColor}" />
            </ResourceDictionary>
            """);
        app.Resources.MergedDictionaries.Add(colours);
        // Its colours are used throughout, so Windows need not paint a strip behind every text.
        app.HighContrastAdjustment = ApplicationHighContrastAdjustment.None;
        worn = true;
    }

    /// A dialog in the colours of what opens over the page, which it does not take from the app by itself, as a menu
    /// does; and with its title in the face of headings, as a page's title.
    public static ContentDialog Raised(this ContentDialog dialog)
    {
        var app = Application.Current.Resources;
        dialog.Background = (Brush)app["ContentDialogBackground"];
        dialog.Resources["ContentDialogTopOverlay"] = app["ContentDialogTopOverlay"];
        if (HeadingFace is not null && dialog.Title is string words)
        {
            dialog.Title = new TextBlock { Text = words, TextWrapping = TextWrapping.Wrap }.Headed();
            // A screen reader is still told the title as the dialog's name.
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(dialog, words);
        }
        return dialog;
    }

    /// What is behind the page; null leaves the window's own Mica.
    public static Brush? Ground => worn ? (Brush)Application.Current.Resources["ElgGroundBrush"] : null;
    private static bool worn;
    /// Whether Elg's own colours are worn: then the page is the ground itself, not a sheet lying on it.
    public static bool Worn => worn;

    /// What lies over the page is drawn on this: Elg's own raised colour, or Windows' with the PC's colours.
    public static Brush RaisedFill => (Brush)Application.Current.Resources[worn ? "ElgRaisedBrush" : "SolidBackgroundFillColorQuarternaryBrush"];

    /// The colour of the words, as see-through as asked: a fill or a line that holds by day and by night.
    public static Brush Ink(double part) => Thin("TextFillColorPrimaryBrush", part);
    /// The accent, as see-through as asked.
    public static Brush Accent(double part) => Thin("AccentFillColorDefaultBrush", part);
    private static Brush Thin(string name, double part)
    {
        var c = ((SolidColorBrush)Application.Current.Resources[name]).Color;
        return new SolidColorBrush(Color.FromArgb((byte)Math.Round(255 * part), c.R, c.G, c.B));
    }

    /// The face of titles and headings, as on the website: Space Grotesk, which comes with the app as a file
    /// beside it.  Null where the file is missing: there the system's face stands in.
    public static readonly string? HeadingFace = File.Exists(Path.Combine(AppContext.BaseDirectory, "fonts", "Bold.ttf"))
        ? "ms-appx:///fonts/Bold.ttf#Space Grotesk" : null;
    /// The same face as the notes take it: by a name of at most 31 letters, which is why the file's own is short.
    public static readonly string? HeadingFaceInNotes = HeadingFace is null ? null : "/fonts/Bold.ttf#Space Grotesk";

    /// Set a title in the face of headings.
    public static TextBlock Headed(this TextBlock words) { if (HeadingFace is { } face) words.FontFamily = new FontFamily(face); return words; }
    public static TextBox Headed(this TextBox words) { if (HeadingFace is { } face) words.FontFamily = new FontFamily(face); return words; }

    [StructLayout(LayoutKind.Sequential)]
    private struct ContrastAsked { public uint Size; public uint Flags; public IntPtr Scheme; }
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
    private static extern bool SystemParametersInfo(uint what, uint size, ref ContrastAsked asked, uint tell);

    /// Whether a contrast theme is on.  It keeps Windows' own buttons and edges: they are what its user knows.
    public static bool Contrast
    {
        get
        {
            var asked = new ContrastAsked { Size = (uint)Marshal.SizeOf<ContrastAsked>() };
            return SystemParametersInfo(0x42 /* SPI_GETHIGHCONTRAST */, asked.Size, ref asked, 0) && (asked.Flags & 1) != 0;
        }
    }

    /// A button in colours of its own, which it keeps under the pointer and when pressed.  Its edge is there and
    /// not seen.  Under a contrast theme only the colour of the words is taken.
    public static Button Dress(this Button button, Brush fill, Brush over, Brush pressed, Brush? words = null)
    {
        if (words is not null) button.Foreground = words;
        if (Contrast) return button;
        var clear = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        button.Background = fill;
        button.BorderBrush = clear;
        button.Resources["ButtonBackgroundPointerOver"] = over;
        button.Resources["ButtonBackgroundPressed"] = pressed;
        foreach (var state in new[] { "PointerOver", "Pressed", "Disabled" })
        {
            button.Resources["ButtonBorderBrush" + state] = clear;
            if (words is not null && state != "Disabled") button.Resources["ButtonForeground" + state] = words;
        }
        return button;
    }

    /// Round as a pill: half as round as it is high, whatever its height comes to.  A radius larger than that
    /// makes an oval of it here, not a pill.
    public static Button Pilled(this Button button)
    {
        button.CornerRadius = new CornerRadius(15);
        button.SizeChanged += (_, e) => button.CornerRadius = new CornerRadius(Math.Min(e.NewSize.Width, e.NewSize.Height) / 2);
        return button;
    }

    public static Border Pilled(this Border border)
    {
        border.CornerRadius = new CornerRadius(21);
        border.SizeChanged += (_, e) => border.CornerRadius = new CornerRadius(Math.Min(e.NewSize.Width, e.NewSize.Height) / 2);
        return border;
    }

    private static ResourceDictionary Page(int ground, int page, int raised)
    {
        var colours = new ResourceDictionary
        {
            ["ElgGroundBrush"] = new SolidColorBrush(Hex(ground)),
            ["LayerFillColorDefaultBrush"] = new SolidColorBrush(Hex(page)),
            // The strip a dialog's buttons are on.
            ["ContentDialogBackground"] = new SolidColorBrush(Hex(ground)),
            // What lies over the page: the bar, a tip, an answer.
            ["ElgRaisedBrush"] = new SolidColorBrush(Hex(raised)),
        };
        // What opens over the page.
        foreach (var name in new[] { "ContentDialogTopOverlay", "FlyoutPresenterBackground", "MenuFlyoutPresenterBackground", "ComboBoxDropDownBackground", "ToolTipBackgroundBrush" })
            colours[name] = new SolidColorBrush(Hex(raised));
        return colours;
    }

    private static Color Hex(int rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);

    private static bool OfThePc()
    {
        var file = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Elg", "data", "transcriber.json");
        try { return JsonNode.Parse(File.ReadAllText(file))?["colours"]?.GetValue<string>() == "computer"; }
        catch (Exception) { return false; }   // no settings yet
    }
}
