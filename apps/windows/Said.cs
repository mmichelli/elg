// What was said, put on the page with a key: a few things to pick from over
// the notes' lower edge, and the change in the notes.  The core says what
// changes; it is made as if the user had typed it, so Ctrl+Z takes it back.
using System.Text.Json.Nodes;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Elg;

public sealed partial class MainWindow
{
    // The lines of the saved note with a question of the user's that is still open, and the one looked at last.
    private List<int> savedOpen = new();
    private int? savedLooked;
    private string savedLineShown = "";
    /// What stands over a saved note's lower edge: the list, or how many of the user's questions are open.
    private readonly Border savedLine = new() { Visibility = Visibility.Collapsed, VerticalAlignment = VerticalAlignment.Bottom, MaxWidth = 640,
        CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1), Padding = new Thickness(14, 8, 8, 8), Margin = new Thickness(0, 0, 0, 16) };

    /// The note of a saved meeting is on screen, and not being written by the model.
    private bool OnSavedNote => screen == "saved" && savedPath is not null && savedPath == savedNote && !savedText.IsReadOnly;
    /// The notes the key works in, and the list that is up for them.
    private MarkdownBox SaidBox => OnSavedNote ? savedText : notes;
    private JsonNode? SaidUp => core.State["said"] is { } up && (OnSavedNote ? up["path"]?.GetValue<string>() == savedPath : IsOpen && screen != "saved" && up["path"] is null) ? up : null;
    private int SaidRows => SaidUp?["rows"]?.AsArray().Count ?? 0;

    // A tip is not a message: small and light, in the corner of the window, outside the column, and it takes no clicks.
    private readonly Border tip = new() { Visibility = Visibility.Collapsed, VerticalAlignment = VerticalAlignment.Top, HorizontalAlignment = HorizontalAlignment.Right, MaxWidth = 300,
        CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1), Padding = new Thickness(10, 8, 13, 8), Margin = new Thickness(0, 10, 14, 0), IsHitTestVisible = false };
    private Microsoft.UI.Dispatching.DispatcherQueueTimer? tipStays;

    /// Show an offer for a few seconds.  One at a time, the newest.
    private void GiveTip(string text)
    {
        if (!(IsOpen && screen == "meeting")) return;
        var row = new Grid { ColumnSpacing = 8 };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition());
        row.Children.Add(new FontIcon { Glyph = "\uE735", FontSize = 11, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 4, 0, 0), Foreground = (Brush)Application.Current.Resources["AccentTextFillColorPrimaryBrush"] });
        var words = new TextBlock { Text = text, FontSize = 14, TextWrapping = TextWrapping.Wrap, Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"] };
        Grid.SetColumn(words, 1);
        row.Children.Add(words);
        Raise(tip);
        tip.Child = row;
        tip.Visibility = Visibility.Visible;
        SayAloud(text);
        if (tipStays is null)
        {
            tipStays = DispatcherQueue.CreateTimer();
            tipStays.Interval = TimeSpan.FromSeconds(9);
            tipStays.IsRepeating = false;
            tipStays.Tick += (_, _) => tip.Visibility = Visibility.Collapsed;
        }
        // Started again while it runs, it waits from the start.
        tipStays.Start();
    }

    // A message that passes: what Elg remarks and nobody has to answer.  It lies over the page's lower edge, above
    // the bar, takes no click and no key, and goes by itself.
    private readonly Border passing = new() { Visibility = Visibility.Collapsed, VerticalAlignment = VerticalAlignment.Bottom, HorizontalAlignment = HorizontalAlignment.Center, MaxWidth = 560,
        CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1), Padding = new Thickness(14, 8, 14, 9), Margin = new Thickness(20, 0, 20, BarRoom + 8), IsHitTestVisible = false };
    private Microsoft.UI.Dispatching.DispatcherQueueTimer? passes;

    /// Say something that passes.  One at a time, the newest; it is there for as long as it takes to read.
    private void Pass(string text)
    {
        Raise(passing);
        passing.Child = new TextBlock { Text = text, FontSize = 14, TextWrapping = TextWrapping.Wrap };
        passing.Visibility = Visibility.Visible;
        SayAloud(text);
        if (passes is null)
        {
            passes = DispatcherQueue.CreateTimer();
            passes.IsRepeating = false;
            passes.Tick += (_, _) => passing.Visibility = Visibility.Collapsed;
        }
        passes.Stop();
        passes.Interval = TimeSpan.FromSeconds(Math.Clamp(3 + text.Length / 14.0, 4, 12));
        passes.Start();
    }

    /// The key, on the line the cursor is on.
    private void AddSaid()
    {
        if (!OnSavedNote && !(IsOpen && screen == "meeting")) return;
        // The tip is about this key: once it is pressed, the tip has done its work.
        tip.Visibility = Visibility.Collapsed;
        var box = SaidBox;
        var (line, _) = LineAndColumn(box.Text, box.SelectionStart);
        if (OnSavedNote) savedLooked = line;
        core.Send("add_said", new JsonObject { ["text"] = box.Text, ["line"] = line, ["path"] = OnSavedNote ? savedPath : "" });
    }

    /// Go to the next question that is still open in the saved note, and look for its answer.
    private void NextOpen()
    {
        if (!OnSavedNote || savedOpen.Count == 0) return;
        var line = savedOpen.Where(l => l > (savedLooked ?? -1)).DefaultIfEmpty(savedOpen[0]).First();
        var text = savedText.Text;
        var at = 0;
        for (var n = 0; n < line && text.IndexOf('\r', at) is >= 0 and var end; n++) at = end + 1;
        savedText.SelectionStart = text.IndexOf('\r', at) is >= 0 and var stop ? stop : text.Length;
        savedText.Focus(FocusState.Programmatic);
        AddSaid();
    }

    /// The questions of the saved note that are open, as the core says after it was read or written.
    private void TakeOpen(JsonNode reply)
    {
        if (reply["result"]?["open"]?.AsArray() is { } open) savedOpen = open.Select(l => l!.GetValue<int>()).ToList();
        FillSavedLine();
    }

    private void FillSavedLine()
    {
        var up = OnSavedNote ? SaidUp : null;
        var count = OnSavedNote ? savedOpen.Count : 0;
        var more = savedLooked is { } looked && savedOpen.Any(l => l != looked);
        savedLine.Visibility = up is null && count == 0 ? Visibility.Collapsed : Visibility.Visible;
        MakeRoom(savedText, savedLine);
        var shows = up?.ToJsonString() ?? (count == 0 ? "" : $"{count}|{more}");
        if (shows == savedLineShown) return;
        savedLineShown = shows;
        if (shows.Length == 0) return;
        Raise(savedLine);
        savedLine.HorizontalAlignment = up is null ? HorizontalAlignment.Center : HorizontalAlignment.Stretch;
        if (up is not null) { savedLine.Child = SaidList(up); return; }
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        row.Children.Add(new TextBlock { Text = count == 1 ? "One question still open" : $"{count} questions still open", VerticalAlignment = VerticalAlignment.Center });
        row.Children.Add(Plain(more ? "Next question" : "Look for answers", "", NextOpen));
        row.Children.Add(Plain("×", "Close", () => core.Send("leave_questions", new JsonObject { ["path"] = savedPath }, TakeOpen)));
        savedLine.Child = row;
    }

    /// What lies over the page looks like a sheet of its own, a little above it.
    private static void Raise(Border over)
    {
        over.Background = Theme.RaisedFill;
        // A hairline of the ink around it; a contrast theme draws its own.
        over.BorderBrush = Theme.Contrast ? (Brush)Application.Current.Resources["SurfaceStrokeColorFlyoutBrush"] : Theme.Ink(0.08);
        over.Shadow ??= new ThemeShadow();
        over.Translation = new System.Numerics.Vector3(0, 0, 24);
    }

    /// The notes end above what lies over them, so the line it is about stays in sight.
    private static void MakeRoom(MarkdownBox box, Border over)
    {
        var tall = over.Visibility == Visibility.Visible ? over.ActualHeight + over.Margin.Bottom : 0;
        if (box.Margin.Bottom == tall) return;
        box.Margin = new Thickness(0, 0, 0, tall);
        // Once they have their new height.
        if (tall > 0) box.DispatcherQueue.TryEnqueue(() => box.Document.Selection.ScrollIntoView(PointOptions.None));
    }

    /// The keys of the list while it is up: a number picks, Escape puts it away.
    private bool SaidKey(string key)
    {
        if (SaidUp is null) return false;
        if (key == "escape") { core.Send("put_away"); return true; }
        if (key.Length != 6 || !key.StartsWith("ctrl+") || key[5] < '1' || key[5] >= '1' + SaidRows) return false;
        PutSaid(key[5] - '1');
        return true;
    }

    /// Make the change the core asks for: for the row that was picked, or else for the last thing said.
    private void PutSaid(int? row, bool again = true)
    {
        var (notes, path) = (SaidBox, OnSavedNote ? savedPath : null);
        var was = notes.Text;
        core.Send("said_edit", new JsonObject { ["text"] = was, ["index"] = row ?? 0, ["on"] = row is not null, ["path"] = path ?? "" }, reply =>
        {
            // Another program changed the saved note meanwhile: it is read in again first.
            if (reply["result"]?["reread"]?.GetValue<bool>() == true && path is not null) { if (again) OpenSaved(path, () => PutSaid(row, false)); return; }
            if (reply["result"]?["said"] is not { } edit || (path is not null && path != savedPath)) return;
            var (from, to) = (edit["from"]!.GetValue<int>(), edit["to"]!.GetValue<int>());
            var with = edit["with"]!.GetValue<string>().Replace('\n', '\r');
            var now = notes.Text;
            if (Moved(was, now, from, to) is not { } by) return;
            (from, to) = (from + by, to + by);
            var cursor = notes.SelectionStart;
            // On an empty line the cursor follows the words; anywhere else it stays by the same ones.
            var empty = from == 0 || now[from - 1] == '\r';
            if (cursor > from || (cursor == from && empty)) cursor = Math.Max(from, cursor + with.Length - (to - from));
            notes.Replace(from, to, with);
            notes.SelectionStart = Math.Min(cursor, notes.Text.Length);
            Motion.Added(notes, from, from + with.Length);
            SayAloud("Added");
        });
    }

    /// How far a change has moved when the user typed on while the core was asked; null when they changed that very place.
    private static int? Moved(string was, string now, int from, int to)
    {
        if (was == now) return 0;
        var most = Math.Min(was.Length, now.Length);
        int head = 0, tail = 0;
        while (head < most && was[head] == now[head]) head++;
        while (tail < most - head && was[^(tail + 1)] == now[^(tail + 1)]) tail++;
        if (from >= was.Length - tail) return now.Length - was.Length;
        return to <= head ? 0 : null;
    }

    /// For somebody who does not see it: the keyboard stays in the notes, so a screen reader would not come upon it.
    /// It is said from the notes on the page, or where there are none from the button the title bar always has.
    private void SayAloud(string words) =>
        FrameworkElementAutomationPeer.CreatePeerForElement(shownScreen == "saved" ? savedText : shownScreen == "meeting" ? (FrameworkElement)notes : listToggle)?
            .RaiseNotificationEvent(AutomationNotificationKind.Other, AutomationNotificationProcessing.ImportantMostRecent, words, "said");

    /// The key's command, in the menu of a right click in the notes.
    private void SaidInMenu(MarkdownBox box)
    {
        var there = false;
        box.Loaded += (_, _) =>
        {
            if (there || box.ContextFlyout is null) return;
            there = true;
            // The box fills its menu again each time it opens.
            box.ContextFlyout.Opening += (menu, _) =>
            {
                if (menu is not TextCommandBarFlyout items || box.IsReadOnly) return;
                var add = new AppBarButton { Label = "Add what was said" };
                add.Click += (_, _) => { items.Hide(); AddSaid(); };
                items.SecondaryCommands.Add(add);
            };
        };
    }

    private FrameworkElement SaidList(JsonNode said)
    {
        var all = new StackPanel { Spacing = 2 };
        var title = said["title"]!.GetValue<string>();
        var head = new Grid();
        head.ColumnDefinitions.Add(new ColumnDefinition());
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(new TextBlock { Text = title, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center });
        var away = Plain("×", "None of these", () => core.Send("put_away"));
        away.AllowFocusOnInteraction = false;
        Grid.SetColumn(away, 1);
        head.Children.Add(away);
        all.Children.Add(head);
        var aloud = title;
        var rows = said["rows"]!.AsArray();
        for (var n = 0; n < rows.Count; n++)
        {
            var (place, text, from) = (n, rows[n]!["text"]!.GetValue<string>(), rows[n]!["from"]!.GetValue<string>());
            var words = new StackPanel { Spacing = 2 };
            words.Children.Add(new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, MaxLines = 3, TextTrimming = TextTrimming.CharacterEllipsis });
            words.Children.Add(new TextBlock { Text = Clock(from), FontSize = 14, Opacity = 0.7 });
            var line = new Grid { ColumnSpacing = 10 };
            // As wide for every key, so that the words stand under each other.
            line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto, MinWidth = 40 });
            line.ColumnDefinitions.Add(new ColumnDefinition());
            // The whole key: a bare number would be typed.
            line.Children.Add(new TextBlock { Text = $"Ctrl {n + 1}", FontSize = 14, Opacity = 0.7, Margin = new Thickness(0, 2, 0, 0) });
            Grid.SetColumn(words, 1);
            line.Children.Add(words);
            // A click leaves the cursor where it is, in the notes.
            var row = new Button { Content = line, AllowFocusOnInteraction = false, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch,
                Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0), Padding = new Thickness(8, 4, 8, 4), Margin = new Thickness(-8, 0, 0, 0) };
            AutomationProperties.SetName(row, $"{text} {from}");
            AutomationProperties.SetAcceleratorKey(row, $"Ctrl+{n + 1}");
            row.Click += (_, _) => PutSaid(place);
            all.Children.Add(row);
            aloud += $" {n + 1}: {text} {from}";
        }
        SayAloud(aloud);
        return all;
    }
}
