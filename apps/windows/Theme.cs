using System;
using System.IO;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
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
        colours.ThemeDictionaries["Light"] = Page(ground: 0xF5F6F3, page: 0xFFFFFF);
        colours.ThemeDictionaries["Default"] = Page(ground: 0x12161E, page: 0x1A2030);
        app.Resources.MergedDictionaries.Add(colours);
        worn = true;
    }

    /// What is behind the page; null leaves the window's own Mica.
    public static Brush? Ground => worn ? (Brush)Application.Current.Resources["ElgGroundBrush"] : null;
    private static bool worn;

    private static ResourceDictionary Page(int ground, int page) => new()
    {
        ["ElgGroundBrush"] = new SolidColorBrush(Hex(ground)),
        ["LayerFillColorDefaultBrush"] = new SolidColorBrush(Hex(page)),
    };

    private static Color Hex(int rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);

    private static bool OfThePc()
    {
        var file = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Elg", "data", "transcriber.json");
        try { return JsonNode.Parse(File.ReadAllText(file))?["colours"]?.GetValue<string>() == "computer"; }
        catch (Exception) { return false; }   // no settings yet
    }
}
