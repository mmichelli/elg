// What was said, put on the page with a key: a few things to pick from over
// the notes' lower edge, and the change in the notes.  The core says what
// changes; it is made as if the user had typed it, so Ctrl+Z takes it back.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Elg;

public sealed partial class MainWindow
{
    private int SaidRows => IsOpen ? core.State["said"]?["rows"]?.AsArray().Count ?? 0 : 0;

    /// The key, on the line the cursor is on.
    private void AddSaid()
    {
        if (!IsOpen || screen != "meeting") return;
        var (line, _) = LineAndColumn(notes.Text, notes.SelectionStart);
        core.Send("add_said", new JsonObject { ["text"] = notes.Text, ["line"] = line });
    }

    /// The keys of the list while it is up: a number picks, Escape puts it away.
    private bool SaidKey(string key)
    {
        if (!IsOpen || core.State["said"] is null) return false;
        if (key == "escape") { core.Send("put_away"); return true; }
        if (key.Length != 6 || !key.StartsWith("ctrl+") || key[5] < '1' || key[5] >= '1' + SaidRows) return false;
        PutSaid(key[5] - '1');
        return true;
    }

    /// Make the change the core asks for: for the row that was picked, or else for the last thing said.
    private void PutSaid(int? row)
    {
        var was = notes.Text;
        core.Send("said_edit", new JsonObject { ["text"] = was, ["index"] = row ?? 0, ["on"] = row is not null }, reply =>
        {
            if (reply["result"]?["said"] is not { } edit) return;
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
            words.Children.Add(new TextBlock { Text = from, FontSize = 12, Opacity = 0.7 });
            var line = new Grid { ColumnSpacing = 10 };
            line.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(12) });
            line.ColumnDefinitions.Add(new ColumnDefinition());
            line.Children.Add(new TextBlock { Text = $"{n + 1}", FontSize = 12, Opacity = 0.7, Margin = new Thickness(0, 2, 0, 0) });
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
        // The keyboard stays in the notes, so what came up is said aloud to somebody who does not see it.
        FrameworkElementAutomationPeer.CreatePeerForElement(notes)?.RaiseNotificationEvent(AutomationNotificationKind.Other, AutomationNotificationProcessing.ImportantMostRecent, aloud, "said");
        return all;
    }
}
