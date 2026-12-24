// The notepads answering to the keys the user chose: VS Code's, Vim's or
// Emacs'.  What a key does is the core's to say; this asks it about the keys
// it wants, and puts the answer in.  Every other key is the editor's own.
using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Elg;

public sealed partial class MainWindow
{
    /// The core is being asked about a key: those pressed meanwhile wait their turn.
    private bool askingKey;
    private readonly List<(string Key, string? Typed)> heldKeys = new();

    [DllImport("user32.dll")]
    private static extern bool GetKeyboardState(byte[] state);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int ToUnicode(uint key, uint scan, byte[] state, [Out] char[] typed, int size, uint flags);

    /// What the key types as it is held, with Shift and AltGr but not Ctrl or Alt.  An accent that waits for a letter is its own sign.
    private static string? Typed(VirtualKey key)
    {
        var state = new byte[256];
        if (!GetKeyboardState(state)) return null;
        var altGr = (state[0x11] & 0x80) != 0 && (state[0x12] & 0x80) != 0;
        if (!altGr) foreach (var held in new[] { 0x11, 0x12, 0xA2, 0xA3, 0xA4, 0xA5 }) state[held] = 0;
        var typed = new char[8];
        // 4: leave the keyboard's own state alone, so that an accent still waits for its letter in the editor.
        var n = ToUnicode((uint)key, MapVirtualKey((uint)key, 0), state, typed, typed.Length, 4);
        return n != 0 && typed[0] >= ' ' && typed[0] != 0x7F ? typed[0].ToString() : null;
    }

    /// The notepad with the cursor in it, when it can be typed in.
    private MarkdownBox? Typing() => FocusManager.GetFocusedElement(Root.XamlRoot) is MarkdownBox { IsReadOnly: false } box ? box : null;

    /// What is held with the key, but for Shift.  Nothing when it is AltGr, which only chooses the sign.
    private static string Chord(string key, string? typed)
    {
        var chord = string.Concat(key.Split('+')[..^1].Where(held => held.Length > 0 && held != "shift").Select(held => held + "+"));
        return chord == "ctrl+alt+" && typed is not null ? "" : chord;
    }

    /// The name the core knows the key by, if it wants it.
    private string? WantedKey(string key, string? typed)
    {
        if (core.State["editor"] is not { } editor) return null;
        bool Wants(string name) => editor["wants"]!.AsArray().Any(w => w!.GetValue<string>() == name);
        if (Wants(key)) return key;
        var chord = Chord(key, typed);
        // Alt+< is Alt+Shift+, on some keyboards: the sign the key types with Shift counts too.
        if (chord.Length > 0) return typed is { } sign && !char.IsLetterOrDigit(sign[0]) && Wants(chord + sign) ? chord + sign : null;
        if (editor["typing"]?.GetValue<bool>() != true) return null;
        return key is "enter" or "backspace" ? key : typed;
    }

    /// Take a key press in a notepad.  False when it is not for the core.
    private bool EditKey(string key, VirtualKey pressed)
    {
        if (!core.Running || core.Stopped || Typing() is not { } box) return false;
        var typed = Typed(pressed);
        if (askingKey) { heldKeys.Add((key, typed)); return true; }
        if (WantedKey(key, typed) is not { } name) return false;
        AskKey(box, name, key, typed);
        return true;
    }

    private void AskKey(MarkdownBox box, string name, string key, string? typed)
    {
        var selection = box.Document.Selection;
        var backward = selection.Options.HasFlag(SelectionOptions.StartActive);
        var (anchor, at) = backward ? (selection.EndPosition, selection.StartPosition) : (selection.StartPosition, selection.EndPosition);
        askingKey = true;
        core.Send("edit_key", new JsonObject { ["text"] = box.Text, ["anchor"] = anchor, ["at"] = at, ["key"] = name }, reply =>
        {
            askingKey = false;
            if (reply["result"]?["edit"] is { } edit) PutEdit(box, edit); else if (key != "escape" || !SaidKey(key)) TypeKey(box, key, typed);
            // The keys that waited, in the order they were pressed.
            while (!askingKey && heldKeys.Count > 0)
            {
                var (nextKey, nextTyped) = heldKeys[0];
                heldKeys.RemoveAt(0);
                if (Typing() is not { } now) { Press(nextKey); continue; }
                if (WantedKey(nextKey, nextTyped) is { } wanted) AskKey(now, wanted, nextKey, nextTyped);
                else if (!Press(nextKey)) TypeKey(now, nextKey, nextTyped);
            }
        });
    }

    /// What the editor does with a key that was held back and turned out to be its own.
    private static void TypeKey(MarkdownBox box, string key, string? typed)
    {
        var selection = box.Document.Selection;
        switch (key)
        {
            case "enter": if (!box.GoOnWithTheList()) selection.TypeText("\r"); break;
            case "tab": selection.TypeText("\t"); break;
            case "backspace": if (box.RemoveBox()) break; if (selection.StartPosition == selection.EndPosition) selection.MoveStart(TextRangeUnit.Character, -1); selection.Delete(TextRangeUnit.Character, 0); break;
            default: if (typed is not null && Chord(key, typed).Length == 0) selection.TypeText(typed); break;
        }
    }

    /// Enter goes on with a list.  Ctrl+Enter ticks or unticks the cursor's line.  Backspace takes a box away.
    private void ListKeys(MarkdownBox box, Func<bool> writable) => box.PreviewKeyDown += (_, e) =>
    {
        static bool Held(VirtualKey key) => Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (!writable()) return;
        if (e.Key == VirtualKey.Back && !Held(VirtualKey.Control) && !Held(VirtualKey.Shift) && !Held(VirtualKey.Menu)) e.Handled = box.RemoveBox();
        if (e.Key != VirtualKey.Enter) return;
        if (!Held(VirtualKey.Control)) { e.Handled = !Held(VirtualKey.Shift) && box.GoOnWithTheList(); return; }
        // With Shift it adds what was said, which is the keymap's to say.
        if (Held(VirtualKey.Shift)) return;
        e.Handled = true;
        var (start, end) = box.LineAt(box.SelectionStart);
        Tick(box, start, end);
    };

    /// A line of a note is ticked or unticked: the core says what it becomes.
    private void Tick(MarkdownBox box, int start, int end)
    {
        var was = box.Text;
        if (end > was.Length) return;
        core.Send("tick_line", new JsonObject { ["text"] = was[start..end] }, reply =>
        {
            // Not when the text has moved on meanwhile.
            if (box.Text != was || reply["result"]?["text"]?.GetValue<string>() is not { } now) return;
            var cursor = box.SelectionStart;
            box.Replace(start, end, now);
            // The cursor stays by the same words.
            if (cursor >= end || (cursor >= start && now.EndsWith(was[cursor..end], StringComparison.Ordinal))) cursor += now.Length - (end - start);
            box.SelectionStart = Math.Min(cursor, box.Text.Length);
        });
    }

    private void PutEdit(MarkdownBox box, JsonNode edit)
    {
        if (edit["from"] is { } from && edit["to"] is { } to && edit["with"] is { } with)
            box.Replace(from.GetValue<int>(), to.GetValue<int>(), with.GetValue<string>().Replace('\n', '\r'));
        switch (edit["then"]?.GetValue<string>())
        {
            case "undo": box.Document.Undo(); break;
            case "redo": box.Document.Redo(); break;
            case "palette": _ = Palette(); break;
            // The first place is where the selection began, the second where the cursor is.
            default: box.Document.Selection.SetRange(edit["anchor"]!.GetValue<int>(), edit["at"]!.GetValue<int>()); box.Document.Selection.ScrollIntoView(PointOptions.None); break;
        }
    }
}
