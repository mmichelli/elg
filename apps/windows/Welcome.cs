using System.Text.Json.Nodes;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;

namespace Elg;

/// The welcome page: setting up is the first agenda (spec: FirstRun.tla).  What it says and
/// when comes from the core, ten times a second at most; what has not changed is left alone,
/// so that a button is never made again under a click.
public sealed class Welcome
{
    private readonly Action<string, FrameworkElement> press;
    private readonly TextBlock title = new() { FontSize = 29.4, FontWeight = FontWeights.Bold, CharacterSpacing = -20, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock lead = new() { FontSize = 17, LineHeight = 25.5, Opacity = 0.7, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 10, 0, 22) };
    private readonly StackPanel items = new();
    private readonly StackPanel foot = new() { Orientation = Orientation.Horizontal, Spacing = 12, Margin = new Thickness(0, 14, 0, 0) };
    private readonly Image picture = new() { Stretch = Stretch.Uniform };
    private readonly Border frame;
    private readonly List<Row> rows = new();
    private string footShown = "", pictureShown = "";

    /// An item, and the parts of it that move by themselves.
    private sealed class Row
    {
        public string Shown = "\u0000";
        public readonly Border Place = new() { BorderThickness = new Thickness(0, 1, 0, 0), Padding = new Thickness(0, 16, 0, 16), BorderBrush = Look("DividerStrokeColorDefaultBrush") };
        public readonly List<(ProgressBar, TextBlock, TextBlock)> Bars = new();
        public readonly List<Rectangle> Meter = new();
    }

    public FrameworkElement Element { get; }

    /// `press` does what a button asks for; it is given the button too, to show a menu at.
    public Welcome(Action<string, FrameworkElement> press)
    {
        this.press = press;
        var agenda = new StackPanel();
        title.Headed();
        AutomationProperties.SetHeadingLevel(title, Microsoft.UI.Xaml.Automation.Peers.AutomationHeadingLevel.Level1);
        agenda.Children.Add(title); agenda.Children.Add(lead); agenda.Children.Add(items); agenda.Children.Add(foot);
        frame = new Border { Child = picture, CornerRadius = new CornerRadius(12), VerticalAlignment = VerticalAlignment.Top, Width = 380, Margin = new Thickness(56, 4, 0, 0) };
        var both = new Grid { MaxWidth = 1040, Padding = new Thickness(28, 28, 28, 32) };
        both.ColumnDefinitions.Add(new ColumnDefinition());
        both.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        both.Children.Add(agenda);
        Grid.SetColumn(frame, 1); both.Children.Add(frame);
        var scroll = new ScrollViewer { Content = both };
        // The picture stands beside the agenda, and goes where there is no room for both.
        scroll.SizeChanged += (_, e) => frame.Visibility = e.NewSize.Width >= 820 ? Visibility.Visible : Visibility.Collapsed;
        scroll.ActualThemeChanged += (_, _) => ShowPicture(pictureShown);
        Element = scroll;
    }

    private static Brush Look(string name) => (Brush)Application.Current.Resources[name];
    private static string Text(JsonNode? of, string key) => of?[key]?.GetValue<string>() ?? "";
    private static JsonArray List(JsonNode? of, string key) => of?[key] as JsonArray ?? new JsonArray();

    /// Bring the page in line with what the core says.
    public void Update(JsonNode page)
    {
        title.Text = Text(page, "title");
        lead.Text = Text(page, "lead");
        if (Text(page, "picture") != pictureShown) { ShowPicture(Text(page, "picture")); AutomationProperties.SetName(picture, Text(page, "picture_said")); }
        var all = List(page, "items");
        while (rows.Count < all.Count) { var row = new Row(); rows.Add(row); items.Children.Add(row.Place); }
        var filled = Filled(page);
        for (var i = 0; i < all.Count; i++) Update(rows[i], all[i]!, filled.Step == i ? filled.Act : "");
        var now = List(page, "buttons").ToJsonString() + Text(page, "note") + (filled.Step == -1 ? filled.Act : "");
        if (now == footShown) return;
        footShown = now;
        foot.Children.Clear();
        foreach (var b in List(page, "buttons")) foot.Children.Add(Press(b!, filled.Step == -1 && Text(b, "act") == filled.Act));
        if (Text(page, "note").Length > 0) foot.Children.Add(new TextBlock { Text = Text(page, "note"), Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center });
    }

    /// The one button that is filled: the first that can be pressed in a step still to be done, and the
    /// page's own once every step is done.  Step -1 is the foot of the page, -2 nowhere.
    private static (int Step, string Act) Filled(JsonNode page)
    {
        var all = List(page, "items");
        for (var i = 0; i < all.Count; i++)
        {
            if (Text(all[i], "state") == "done") continue;
            foreach (var b in List(all[i], "buttons"))
                if (b?["main"]?.GetValue<bool>() == true && b?["on"]?.GetValue<bool>() == true) return (i, Text(b, "act"));
        }
        foreach (var b in List(page, "buttons"))
            if (b?["main"]?.GetValue<bool>() == true) return (-1, Text(b, "act"));
        return (-2, "");
    }

    private void ShowPicture(string name)
    {
        pictureShown = name;
        if (name.Length == 0) return;
        // The one of Elg on a call is always by day.
        var file = name == "call" || Element.ActualTheme != ElementTheme.Dark ? name + "-day.jpg" : name + "-evening.jpg";
        var path = System.IO.Path.Combine(AppContext.BaseDirectory, "welcome", file);
        if (File.Exists(path)) picture.Source = new BitmapImage(new Uri(path));
    }

    private void Update(Row row, JsonNode item, string fill)
    {
        var bars = List(item, "bars");
        var levels = item["levels"] as JsonArray;
        var still = $"{Text(item, "state")}|{Text(item, "title")}|{Text(item, "text")}|{bars.Count}|{levels?.Count}|{List(item, "buttons").ToJsonString()}|{fill}";
        if (still != row.Shown) { row.Shown = still; Make(row, item, bars.Count, levels?.Count ?? 0, fill); }
        for (var i = 0; i < bars.Count; i++)
        {
            var (bar, left, right) = row.Bars[i];
            bar.Value = Math.Clamp(bars[i]!["share"]!.GetValue<double>(), 0, 1);
            left.Text = Text(bars[i], "left");
            right.Text = Text(bars[i], "right");
            AutomationProperties.SetName(bar, left.Text);
        }
        for (var i = 0; i < row.Meter.Count; i++) row.Meter[i].Height = 5 + 31 * Math.Clamp(levels![i]!.GetValue<double>(), 0, 1);
    }

    private void Make(Row row, JsonNode item, int bars, int levels, string fill)
    {
        row.Bars.Clear();
        row.Meter.Clear();
        var state = Text(item, "state");
        var line = new Grid { ColumnSpacing = 14 };
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        line.ColumnDefinitions.Add(new ColumnDefinition());
        var done = state == "done";
        var tick = new Border { Width = 22, Height = 22, CornerRadius = new CornerRadius(5), VerticalAlignment = VerticalAlignment.Top, BorderThickness = new Thickness(done ? 0 : 2),
            BorderBrush = Look(state switch { "now" => "AccentFillColorDefaultBrush", "stopped" => "SystemFillColorCautionBrush", _ => "ControlStrongStrokeColorDefaultBrush" }) };
        if (done)
        {
            tick.Background = Look("AccentFillColorDefaultBrush");
            tick.Child = new FontIcon { Glyph = "\uE73E", FontSize = 13, Foreground = Look("TextOnAccentFillColorPrimaryBrush") };
        }
        line.Children.Add(tick);
        var words = new StackPanel { Spacing = 5 };
        var head = new TextBlock { Text = Text(item, "title"), FontSize = 17, FontWeight = FontWeights.SemiBold, Opacity = state == "later" ? 0.6 : 1, TextWrapping = TextWrapping.Wrap };
        // The box beside it is only drawn: who can't see it hears it here.
        AutomationProperties.SetName(head, $"{head.Text}. {(done ? "Done" : state == "stopped" ? "Needs your help" : "Not done yet")}");
        words.Children.Add(head);
        if (Text(item, "text").Length > 0)
        {
            var said = new TextBlock { Text = Text(item, "text"), LineHeight = 21, TextWrapping = TextWrapping.Wrap };
            if (state == "stopped") said.Foreground = Look("SystemFillColorCautionBrush"); else said.Opacity = 0.7;
            words.Children.Add(said);
        }
        for (var i = 0; i < bars; i++)
        {
            var bar = new ProgressBar { Minimum = 0, Maximum = 1, Margin = new Thickness(0, 6, 0, 0) };
            var (left, right) = (new TextBlock { FontSize = 14 }, new TextBlock { FontSize = 14, Opacity = 0.7, HorizontalAlignment = HorizontalAlignment.Right });
            var under = new Grid { Children = { left, right } };
            words.Children.Add(bar); words.Children.Add(under);
            row.Bars.Add((bar, left, right));
        }
        if (levels > 0)
        {
            var meter = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4, Height = 36, Margin = new Thickness(0, 4, 0, 4) };
            AutomationProperties.SetName(meter, "Your microphone, moving as you speak");
            for (var i = 0; i < levels; i++)
            {
                var bar = new Rectangle { Width = 5, Height = 5, RadiusX = 2.5, RadiusY = 2.5, VerticalAlignment = VerticalAlignment.Center, Fill = Look("AccentFillColorDefaultBrush") };
                meter.Children.Add(bar); row.Meter.Add(bar);
            }
            words.Children.Add(meter);
        }
        if (List(item, "buttons").Count > 0)
        {
            var buttons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Margin = new Thickness(0, 6, 0, 0) };
            foreach (var b in List(item, "buttons")) buttons.Children.Add(Press(b!, fill.Length > 0 && Text(b, "act") == fill));
            words.Children.Add(buttons);
        }
        Grid.SetColumn(words, 1); line.Children.Add(words);
        row.Place.Child = line;
    }

    /// A button of the page: a pill, as in the bar.  One at a time is filled, the one that is next; the others are outlined.
    private Button Press(JsonNode b, bool filled)
    {
        var act = Text(b, "act");
        var made = new Button { Content = Text(b, "label"), IsEnabled = b["on"]?.GetValue<bool>() == true, Padding = new Thickness(16, 6, 16, 7),
            FontWeight = FontWeights.Medium };
        made.Pilled();
        if (filled) made.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
        else if (!Theme.Contrast)
        {
            var (clear, edge) = (new SolidColorBrush(Microsoft.UI.Colors.Transparent), Theme.Ink(0.2));
            made.Dress(clear, Theme.Ink(0.07), Theme.Ink(0.11));
            made.BorderBrush = edge;
            foreach (var state in new[] { "PointerOver", "Pressed" }) made.Resources["ButtonBorderBrush" + state] = edge;
            made.Resources["ButtonBorderBrushDisabled"] = Theme.Ink(0.1);
            made.Resources["ButtonBackgroundDisabled"] = clear;
        }
        made.Click += (_, _) => press(act, made);
        return made;
    }
}
