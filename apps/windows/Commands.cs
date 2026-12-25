// The keys and the command palette.  Which key does what is the core's to
// say: it reads the keymap file the user can change.
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Elg;

public sealed partial class MainWindow
{
    private List<(string[] Keys, string Command)> bindings = new();
    private Dictionary<string, string> keyShown = new();
    private string? firstKey;    // of two after each other
    private string wrongKey = "";

    /// An action's key as its button shows it; empty without one.
    private string KeyOf(string command) => keyShown.GetValueOrDefault(command, "");

    /// The keys from the user's keymap file; also read when the window comes forward, as it may have been changed.
    private void LoadKeys() => core.Send("keymap", null, reply =>
    {
        if (reply["result"] is not { } result) return;
        bindings = result["keys"]!.AsArray().Select(b => (b!["keys"]!.AsArray().Select(k => k!.GetValue<string>()).ToArray(), b["command"]!.GetValue<string>())).ToList();
        var shown = result["shown"]!.AsObject().ToDictionary(p => p.Key, p => p.Value!.GetValue<string>());
        var changed = shown.Count != keyShown.Count || shown.Any(p => KeyOf(p.Key) != p.Value);
        keyShown = shown;
        firstKey = null;
        if (changed) { shownScreen = ""; Render(); }
        var wrong = result["wrong"]!.AsArray().FirstOrDefault()?.GetValue<string>() ?? "";
        if (wrong.Length > 0 && wrong != wrongKey) _ = Tell($"A line in your shortcuts file was skipped ({wrong}). The rest is used.");
        wrongKey = wrong;
    });

    private void ListenForKeys()
    {
        // In the notes, the keys of the chosen editor come before the app's own.
        Root.PreviewKeyDown += (_, e) => { if (KeyName(e.Key) is { } key && ((firstKey is null && ((key != "escape" && SaidKey(key)) || EditKey(key, e.Key) || SaidKey(key))) || Press(key))) e.Handled = true; };
        Activated += (_, e) => { if (e.WindowActivationState != WindowActivationState.Deactivated) LoadKeys(); };
    }

    /// True if the key was a command's, or on its way to one.
    private bool Press(string key)
    {
        var keys = firstKey is null ? new[] { key } : new[] { firstKey, key };
        var waiting = firstKey is not null;
        firstKey = null;
        var whole = bindings.FirstOrDefault(b => b.Keys.SequenceEqual(keys));
        if (whole.Command is { } command) { Run(command); return true; }
        if (!waiting && bindings.Any(b => b.Keys.Length > 1 && b.Keys[0] == key)) { firstKey = key; return true; }
        return waiting;
    }

    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, EntryPoint = "MapVirtualKeyW")]
    private static extern uint MapVirtualKey(uint code, uint how);

    /// The key as the keymap file has it: "ctrl+alt+shift+cmd+p", in that order.  None for Ctrl, Shift and the like alone.
    private static string? KeyName(VirtualKey key)
    {
        static bool Held(VirtualKey k) => Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(k).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        var name = key switch
        {
            VirtualKey.Enter => "enter", VirtualKey.Space => "space", VirtualKey.Tab => "tab", VirtualKey.Escape => "escape",
            VirtualKey.Back => "backspace", VirtualKey.Delete => "delete", VirtualKey.Up => "up", VirtualKey.Down => "down",
            VirtualKey.Left => "left", VirtualKey.Right => "right", VirtualKey.Home => "home", VirtualKey.End => "end",
            VirtualKey.PageUp => "pageup", VirtualKey.PageDown => "pagedown",
            >= VirtualKey.F1 and <= VirtualKey.F12 => $"f{key - VirtualKey.F1 + 1}",
            // What the key types by itself on this keyboard; the top bit marks an accent that waits for a letter.
            _ => MapVirtualKey((uint)key, 2) is > 32 and < 0x80000000 and var c ? char.ToLowerInvariant((char)c).ToString() : null,
        };
        if (name is null) return null;
        var windows = Held(VirtualKey.LeftWindows) || Held(VirtualKey.RightWindows);
        return (Held(VirtualKey.Control) ? "ctrl+" : "") + (Held(VirtualKey.Menu) ? "alt+" : "") + (Held(VirtualKey.Shift) ? "shift+" : "") + (windows ? "cmd+" : "") + name;
    }

    /// Do what a key or the palette asks for, if it can be done now.
    private void Run(string command)
    {
        // The saved meeting on the page, which the commands of a note are for.
        var shown = shownScreen == "saved" ? savedPath : null;
        switch (command)
        {
            case "palette": _ = Palette(); break;
            case "new": if (!IsOpen) NewMeeting(); break;
            // The list as it was left on the way back from a meeting; asked for on the list itself, everyone's.
            case "home": if (!IsOpen) ShowPerson(shownScreen == "home" ? null : homePerson); break;
            case "start-stop": if (core.Phase == "ready") Begin(); else Stop(); break;
            case "resume": if (core.Phase == "stopped" || (shownScreen == "saved" && SavedTold?["can_resume"]?.GetValue<bool>() == true)) Resume(); break;
            case "save": Save(); break;
            case "close-meeting": if (core.Phase == "ready") CloseMeeting(); break;
            case "lookup": _ = Lookup(load: false); break;
            case "answer-open": if (core.State["answer"] is { } a) { _ = OpenNote(a["path"]!.GetValue<string>()); core.Send("put_away"); } break;
            case "answer-link": if (core.State["answer"] is { } l) { InsertInNotes($"[[{l["link"]!.GetValue<string>()}]]"); core.Send("put_away"); } break;
            case "answer-find": if (core.Phase == "recording") core.Send("find_answer"); break;
            case "said": AddSaid(); break;
            case "load": _ = Lookup(load: true); break;
            case "summary": ShowSummary(); break;
            case "transcript": if (IsOpen && screen == "meeting") ToggleTranscript(); break;
            case "write": if (screen == "saved" && savedNote is { Length: > 0 }) core.Send("write_notes", new JsonObject { ["path"] = savedNote }); break;
            case "note-transcript": if (shown is not null && savedTranscript.Length > 0) OpenSaved(shown == savedNote ? savedTranscript : savedNote); break;
            case "note-rename": if (shown is not null) _ = RenameSpeaker(shown); break;
            case "note-word": if (shown is not null && core.State["writing"] is null) _ = PutWordRight(shown); break;
            case "note-copy": if (shown is not null) CopyNotes(savedNote); break;
            case "note-open": if (shown is not null) _ = OpenNote(shown); break;
            case "note-download": if (shown is not null) _ = Download(shown); break;
            case "note-questions": if (shown is not null && savedAsked.Count > 0) _ = Questions(savedNote); break;
            case "note-follow-up": if (shown is not null) FollowUp(savedNote); break;
            case "settings": Settings(); break;
            case "keymap": core.Send("keymap_file", null, reply => { if (reply["result"]?["path"]?.GetValue<string>() is { } path) _ = OpenKeymap(path); }); break;
            case "sidebar": split.IsPaneOpen = !split.IsPaneOpen; break;
            case "quit": if (ReadyToClose()) Close(); break;
            case "vault": ChooseVault(); break;
            case "models": if (core.State["missing_models"]?.GetValue<bool>() == true) core.Send("get_models"); break;
        }
    }

    private async Task OpenKeymap(string path)
    {
        // Not every computer has a program for .json files; every one has Notepad.
        var file = await Windows.Storage.StorageFile.GetFileFromPathAsync(path);
        if (!await Launcher.LaunchFileAsync(file)) System.Diagnostics.Process.Start("notepad.exe", $"\"{path}\"");
    }

    /// Everything that can be done now, found by typing.
    private async Task Palette()
    {
        if (Root.XamlRoot is null) return;
        // With a saved meeting on the page, what is done with it is listed as well, and first.
        var onNote = shownScreen == "saved";
        var box = new TextBox { PlaceholderText = "What do you want to do?" };
        var list = new ListView { Height = 320, SelectionMode = ListViewSelectionMode.Single, IsItemClickEnabled = true };
        var none = new TextBlock { Text = "Nothing by that name. Try another word.", Opacity = 0.7, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 24, 0, 0), Visibility = Visibility.Collapsed };
        var found = new List<string>();
        void Search() => core.Send("commands", new JsonObject { ["query"] = box.Text, ["on"] = onNote }, reply =>
        {
            found.Clear();
            list.Items.Clear();
            var ofTheNote = false;
            foreach (var c in reply["result"]?["commands"]?.AsArray() ?? new JsonArray())
            {
                found.Add(c!["id"]!.GetValue<string>());
                var row = new Grid { ColumnDefinitions = { new ColumnDefinition(), new ColumnDefinition { Width = GridLength.Auto } } };
                row.Children.Add(new TextBlock { Text = c["title"]!.GetValue<string>(), VerticalAlignment = VerticalAlignment.Center });
                var key = new TextBlock { Text = c["key"]!.GetValue<string>(), FontSize = 14, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center };
                Grid.SetColumn(key, 1);
                row.Children.Add(key);
                var item = new ListViewItem { Content = row, HorizontalContentAlignment = HorizontalAlignment.Stretch };
                // A line between what is for this note and what is for everywhere.
                var note = c["note"]?.GetValue<bool>() == true;
                if (ofTheNote && !note)
                {
                    row.BorderBrush = Theme.Contrast ? (Microsoft.UI.Xaml.Media.Brush)Application.Current.Resources["TextFillColorPrimaryBrush"] : Theme.Ink(0.1);
                    row.BorderThickness = new Thickness(0, 1, 0, 0);
                    item.VerticalContentAlignment = VerticalAlignment.Stretch;
                }
                ofTheNote = note;
                list.Items.Add(item);
            }
            none.Visibility = found.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            if (found.Count > 0) list.SelectedIndex = 0;
        });
        box.TextChanged += (_, _) => Search();
        var panel = new StackPanel { Spacing = 8, Width = 460, Children = { box, new Grid { Children = { list, none } } } };
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = onNote ? "Actions" : "Commands", Content = panel, CloseButtonText = "Close" };
        string? chosen = null;
        void Pick() { if (list.SelectedIndex >= 0 && list.SelectedIndex < found.Count) { chosen = found[list.SelectedIndex]; dialog.Hide(); } }
        box.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Enter) { Pick(); e.Handled = true; }
            if (e.Key == VirtualKey.Down && list.SelectedIndex < found.Count - 1) { list.SelectedIndex++; list.ScrollIntoView(list.SelectedItem); e.Handled = true; }
            if (e.Key == VirtualKey.Up && list.SelectedIndex > 0) { list.SelectedIndex--; list.ScrollIntoView(list.SelectedItem); e.Handled = true; }
        };
        list.ItemClick += (_, e) => { list.SelectedIndex = list.Items.ToList().FindIndex(i => ((ListViewItem)i).Content == e.ClickedItem); Pick(); };
        Search();
        try { await dialog.Raised().ShowAsync(); } catch (Exception) { return; }   // another dialog is already open
        if (chosen is not null) Run(chosen);
    }
}
