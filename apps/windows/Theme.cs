using System;
using System.IO;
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
        colours.ThemeDictionaries["Light"] = Page(ground: 0xF5F6F3, page: 0xFFFFFF, raised: 0xFFFFFF);
        colours.ThemeDictionaries["Default"] = Page(ground: 0x12161E, page: 0x1A2030, raised: 0x232B3D);
        // Someone who needs a contrast theme keeps its colours. Without a set of its own, Windows takes the light one.
        colours.ThemeDictionaries["HighContrast"] = (ResourceDictionary)XamlReader.Load("""
            <ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
                <SolidColorBrush x:Key="ElgGroundBrush" Color="{ThemeResource SystemColorWindowColor}" />
                <SolidColorBrush x:Key="LayerFillColorDefaultBrush" Color="{ThemeResource SystemColorWindowColor}" />
            </ResourceDictionary>
            """);
        app.Resources.MergedDictionaries.Add(colours);
        // Its colours are used throughout, so Windows need not paint a strip behind every text.
        app.HighContrastAdjustment = ApplicationHighContrastAdjustment.None;
        worn = true;
    }

    /// A dialog in the colours of what opens over the page.  It does not take them from the app by itself, as a menu does.
    public static ContentDialog Raised(this ContentDialog dialog)
    {
        var app = Application.Current.Resources;
        dialog.Background = (Brush)app["ContentDialogBackground"];
        dialog.Resources["ContentDialogTopOverlay"] = app["ContentDialogTopOverlay"];
        return dialog;
    }

    /// What is behind the page; null leaves the window's own Mica.
    public static Brush? Ground => worn ? (Brush)Application.Current.Resources["ElgGroundBrush"] : null;
    private static bool worn;

    private static ResourceDictionary Page(int ground, int page, int raised)
    {
        var colours = new ResourceDictionary
        {
            ["ElgGroundBrush"] = new SolidColorBrush(Hex(ground)),
            ["LayerFillColorDefaultBrush"] = new SolidColorBrush(Hex(page)),
            // The strip a dialog's buttons are on.
            ["ContentDialogBackground"] = new SolidColorBrush(Hex(ground)),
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
