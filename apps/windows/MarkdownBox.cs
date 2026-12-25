// An editor that shows Markdown formatted while you type.  The text stays
// plain Markdown; this only changes how it looks.  Markers (##, **) are hidden
// except on the line the cursor is on.  Bullets and boxes are laid over (Marks.cs).
using System.Text.RegularExpressions;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Elg;

public sealed partial class MarkdownBox : RichEditBox
{
    /// Raised when the words change (not when only the formatting does).
    public event Action? Edited;

    private bool styling, contentChanged;
    // Whether the box has been seen as it will stand: with its sizes, and its marks in their places.
    private bool drawn;
    // Whether the box takes the face of headings: tried until it once does not.
    private static bool headed = Theme.HeadingFaceInNotes is not null;
    private const float Body = 12.75f;   // points; 17 px

    private static readonly (Regex, string, int)[] Inline =
    {
        (new Regex(@"\*\*([^*\r]+)\*\*"), "bold", 2),
        (new Regex(@"`([^`\r]+)`"), "code", 1),
        (new Regex(@"\[\[([^\]\r]+)\]\]"), "link", 2),
        (new Regex(@"\*([^*\s][^*\r]*)\*"), "italic", 1),
        // Underscores inside a word, as in a file's name, are only underscores.
        (new Regex(@"(?<!\w)_([^_\s][^_\r]*)_(?!\w)"), "italic", 1),
    };

    public MarkdownBox()
    {
        TextWrapping = TextWrapping.Wrap;
        BorderThickness = new Thickness(0);
        // It is the page, not a field on it: nothing changes under the mouse, or when it is written on.
        foreach (var state in new[] { "", "PointerOver", "Focused", "Disabled" })
            Resources["TextControlBackground" + state] = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        Resources["TextControlBorderThemeThicknessFocused"] = new Thickness(0);
        // The line that tells how far the page is scrolled stands beside the words, so it is a quiet one.
        if (!Theme.Contrast) foreach (var part in new[] { "ScrollBarThumbFill", "ScrollBarPanningThumbBackground" }) Resources[part] = Theme.Ink(0.25);
        // The words start at the same left edge as the title above them.
        Padding = new Thickness(0, 5, 6, 6);
        VerticalAlignment = VerticalAlignment.Stretch;
        IsSpellCheckEnabled = false;
        FontSize = 17;
        // Formatting comes from the Markdown, not from Ctrl+B or pasted styles.
        DisabledFormattingAccelerators = DisabledFormattingAccelerators.All;
        ClipboardCopyFormat = RichEditClipboardFormat.PlainText;
        TextChanging += (_, e) => { if (e.IsContentChanging) contentChanged = true; };
        TextChanged += (_, _) =>
        {
            if (styling || !contentChanged) return;
            contentChanged = false;
            Restyle();
            Edited?.Invoke();
        };
        ActualThemeChanged += (_, _) => Restyle();
        SizeChanged += (_, _) => PlaceMarks();
        // Sizes set before the box is on screen are lost when its template is applied, so style again once it is.
        // The first time, the box is not seen until then: the page is drawn once, as it will stand.
        Loaded += (_, _) =>
        {
            if (!drawn) Opacity = 0;
            DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
            {
                Restyle();
                if (drawn) return;
                drawn = true;
                MarkNow();
                Opacity = 1;
            });
        };
        // Moving to another line shows that line's markers and hides the old line's.
        SelectionChanged += (_, _) =>
        {
            if (styling) return;
            var line = CursorLine(Raw);
            if (line != cursorLine) Restyle();
            // Once the page has followed the cursor.
            else DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, SoftenEdges);
        };
    }

    // `- [ ] words`: indent, marker, box and words.
    private static readonly Regex ListLine = new(@"^(\s*)([-*+]|\d{1,3}\.) (\[[ xX]\] )?(.*)$");

    /// Enter at the end of a list line starts the next one, or ends the list if this one is empty
    /// (the core's `next_line`, for an editor that has to answer at once).  False: an ordinary Enter.
    public bool GoOnWithTheList()
    {
        var text = Text;
        var at = Document.Selection.StartPosition;
        if (Document.Selection.EndPosition != at || at > text.Length || (at < text.Length && text[at] != '\r')) return false;
        var start = at == 0 ? 0 : text.LastIndexOf('\r', at - 1) + 1;
        var m = ListLine.Match(text[start..at]);
        if (!m.Success) return false;
        if (string.IsNullOrWhiteSpace(m.Groups[4].Value))
        {
            Document.GetRange(start, at).SetText(TextSetOptions.None, "");
            return true;
        }
        var marker = m.Groups[2].Value;
        if (int.TryParse(marker.TrimEnd('.'), out var n)) marker = $"{n + 1}.";
        Document.Selection.TypeText("\r" + m.Groups[1].Value + marker + " " + (m.Groups[3].Success ? "[ ] " : ""));
        return true;
    }

    /// Backspace right after a box takes the whole box away and leaves the words.  False when the cursor is anywhere else.
    public bool RemoveBox()
    {
        var at = Document.Selection.StartPosition;
        if (Document.Selection.EndPosition != at) return false;
        var (start, end) = LineAt(at);
        var m = Marked.Match(Text[start..end]);
        if (!m.Groups[3].Success || at != start + m.Length) return false;
        Document.GetRange(start + m.Groups[2].Index, at).SetText(TextSetOptions.None, "");
        return true;
    }

    private int cursorLine = -1;
    private int CursorLine(string text)
    {
        var at = Math.Min(Document.Selection.StartPosition, text.Length);
        var n = 0;
        for (var i = 0; i < at; i++) if (text[i] == '\r') n++;
        return n;
    }

    private string Raw { get { Document.GetText(TextGetOptions.None, out var s); return s ?? ""; } }

    /// The Markdown text.  Lines end in "\r", as in a TextBox.
    public string Text
    {
        get { var s = Raw; return s.EndsWith('\r') ? s[..^1] : s; }   // the document always ends with one paragraph mark
        set { Document.SetText(TextSetOptions.None, value ?? ""); contentChanged = false; Restyle(); MarkNow(); }
    }

    /// Put `with` where the characters `from..to` are, as an edit of the user's own.
    public void Replace(int from, int to, string with)
    {
        Document.GetRange(from, to).SetText(TextSetOptions.None, with);
        contentChanged = false;
        Restyle();
        MarkNow();
        Edited?.Invoke();
    }

    /// Where the line that the character at `at` is in begins and ends.
    public (int Start, int End) LineAt(int at)
    {
        var text = Text;
        at = Math.Clamp(at, 0, text.Length);
        var end = text.IndexOf('\r', at);
        return (at == 0 ? 0 : text.LastIndexOf('\r', at - 1) + 1, end < 0 ? text.Length : end);
    }

    public int SelectionStart
    {
        get => Document.Selection.StartPosition;
        set => Document.Selection.SetRange(value, value);
    }

    /// Where the lines end that say when a saved meeting was and who was there: those between its
    /// title and its first heading, when they open with a date or, in a transcript, with where the notes are.  0 in notes of one's own.
    private static int Facts(string[] lines)
    {
        if (!lines[0].StartsWith("# ")) return 0;
        var heading = Array.FindIndex(lines, 1, l => l.StartsWith('#'));
        var first = lines.Skip(1).FirstOrDefault(l => l.Trim().Length > 0) ?? "";
        return heading > 0 && Regex.IsMatch(first, @"^(\d{4}-\d{2}-\d{2}|\w+: \[\[)") ? heading : 0;
    }

    /// A see-through colour as it looks on the page.  The box draws text without transparency, so
    /// Windows' grey, a see-through black, came out black.
    private static Windows.UI.Color Solid(Windows.UI.Color c)
    {
        var page = c.R < 128 ? 255 : 32;
        byte On(byte part) => (byte)((part * c.A + page * (255 - c.A)) / 255);
        return Windows.UI.Color.FromArgb(255, On(c.R), On(c.G), On(c.B));
    }

    /// The colour the text is written on: what does not show against it is not seen.
    private static Windows.UI.Color Page(bool dark)
    {
        var c = ((SolidColorBrush)Application.Current.Resources["LayerFillColorDefaultBrush"]).Color;
        var under = dark ? 32 : 255;
        byte On(byte part) => (byte)((part * c.A + under * (255 - c.A)) / 255);
        return Windows.UI.Color.FromArgb(255, On(c.R), On(c.G), On(c.B));
    }

    private void Restyle()
    {
        var text = Raw;
        styling = true;
        try
        {
            var primary = ((SolidColorBrush)Application.Current.Resources["TextFillColorPrimaryBrush"]).Color;
            var grey = Solid(((SolidColorBrush)Application.Current.Resources["TextFillColorSecondaryBrush"]).Color);
            var accent = ((SolidColorBrush)Application.Current.Resources["AccentTextFillColorPrimaryBrush"]).Color;
            var all = Document.GetRange(0, text.Length).CharacterFormat;
            all.Bold = FormatEffect.Off; all.Italic = FormatEffect.Off; all.Hidden = FormatEffect.Off; all.Size = Body; all.Spacing = 0; all.ForegroundColor = primary; all.Name = "Segoe UI";
            var paragraphs = Document.GetRange(0, text.Length).ParagraphFormat;
            paragraphs.SetIndents(0, 0, 0);
            // Lines stand one and a half times their size apart.  The box counts in lines of the face's own, which are 1.33.
            paragraphs.SetLineSpacing(LineSpacingRule.Multiple, 1.13f);
            marks.Clear();
            cursorLine = CursorLine(text);
            var at = 0;
            var number = -1;
            var lines = text.Split('\r');
            var facts = Facts(lines);
            foreach (var line in lines)
            {
                number++;
                if (number > 0 && number < facts)
                {
                    // On a copy, as for the headings.  The empty lines between them are a little air.
                    var fact = Document.GetRange(at, Math.Min(at + line.Length + 1, text.Length));
                    var small = fact.CharacterFormat.GetClone();
                    small.Size = line.Length > 0 || number == facts - 1 ? 10.6f : 3f; small.ForegroundColor = grey;
                    fact.CharacterFormat = small;
                }
                ITextCharacterFormat Part(int from, int to) => Document.GetRange(at + from, at + to).CharacterFormat;
                // A marker: grey on the cursor's line, hidden everywhere else.
                void Marker(int from, int to)
                {
                    if (number == cursorLine) Part(from, to).ForegroundColor = grey; else Part(from, to).Hidden = FormatEffect.On;
                }
                var hashes = 0;
                while (hashes < line.Length && line[hashes] == '#') hashes++;
                if (hashes is >= 1 and <= 3 && line.Length > hashes && line[hashes] == ' ')
                {
                    // Set on a copy and handed back: the size does not take when set on the range's own format.
                    var whole = Document.GetRange(at, at + line.Length);
                    var h = whole.CharacterFormat.GetClone();
                    h.Bold = FormatEffect.On; h.Size = new[] { 22f, 18.4f, 15.3f }[hashes - 1];
                    whole.CharacterFormat = h;
                    // In the face of headings where the box takes it; the size and the weight hold without it.
                    if (headed) try { h.Name = Theme.HeadingFaceInNotes!; whole.CharacterFormat = h; } catch (Exception) { headed = false; }
                    // A heading's lines stand closer than the lines that are read.
                    whole.ParagraphFormat.SetLineSpacing(LineSpacingRule.Multiple, 1f);
                    Marker(0, hashes + 1);
                }
                else if (line.TrimStart().StartsWith("> "))
                {
                    var q = Part(0, line.Length);
                    q.Italic = FormatEffect.On;
                    var inside = line.Length - line.TrimStart().Length;
                    Marker(inside, inside + 2);
                    if (Moment.Match(line) is { Success: true } cited) Noted(at, cited, grey, primary);
                }
                else
                {
                    var m = Marked.Match(line);
                    if (m.Success)
                    {
                        var (from, to) = (m.Groups[2].Index, m.Groups[2].Index + m.Groups[2].Length);
                        var isBox = m.Groups[3].Success;
                        if (isBox && (number == cursorLine || char.IsDigit(line.TrimStart()[0]))) MarkHere(at, line, m, Part(from, to), Page(dark: primary.R > 128));
                        else
                        {
                            Marker(from, to);
                            if (number != cursorLine) Mark(at, line, m);
                        }
                        if (isBox && Moment.Match(line) is { Success: true } noted) Noted(at, noted, grey, primary);
                    }
                }
                var taken = new List<(int, int)>();
                foreach (var (re, kind, width) in Inline)
                {
                    foreach (Match m in re.Matches(line))
                    {
                        var (from, to) = (m.Index, m.Index + m.Length);
                        if (taken.Any(t => from < t.Item2 && t.Item1 < to)) continue;
                        taken.Add((from, to));
                        // `[[note|name]]` reads as its name.
                        var words = from + (kind == "link" && m.Value.Contains('|') ? m.Value.IndexOf('|') + 1 : width);
                        var inner = Part(words, to - width);
                        switch (kind)
                        {
                            // As heavy as bold is in the notes on Linux: semibold, where the box takes a weight.
                            case "bold": try { inner.Weight = 600; } catch (Exception) { inner.Bold = FormatEffect.On; } break;
                            case "italic": inner.Italic = FormatEffect.On; break;
                            case "code": inner.Name = "Consolas"; break;
                            default: inner.ForegroundColor = accent; break;
                        }
                        Marker(from, words);
                        Marker(to - width, to);
                    }
                }
                at += line.Length + 1;
            }
        }
        catch (Exception) { /* formatting is cosmetic: never let it break typing */ }
        finally { styling = false; }
        PlaceMarks();
    }
}
