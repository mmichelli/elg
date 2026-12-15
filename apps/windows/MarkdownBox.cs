// An editor that shows Markdown formatted while you type.  The text stays
// plain Markdown; this only changes how it looks.  Markers (##, **) are greyed.
using System.Text.RegularExpressions;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace NoteTaker;

public sealed class MarkdownBox : RichEditBox
{
    /// Raised when the words change (not when only the formatting does).
    public event Action? Edited;

    private bool styling, contentChanged;
    private const float Body = 11.25f;   // points; 15 px

    private static readonly (Regex, string, int)[] Inline =
    {
        (new Regex(@"\*\*([^*\r]+)\*\*"), "bold", 2),
        (new Regex(@"`([^`\r]+)`"), "code", 1),
        (new Regex(@"\[\[([^\]\r]+)\]\]"), "link", 2),
        (new Regex(@"\*([^*\s][^*\r]*)\*"), "italic", 1),
    };

    public MarkdownBox()
    {
        TextWrapping = TextWrapping.Wrap;
        BorderThickness = new Thickness(0);
        VerticalAlignment = VerticalAlignment.Stretch;
        IsSpellCheckEnabled = false;
        FontSize = 15;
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
    }

    private string Raw { get { Document.GetText(TextGetOptions.None, out var s); return s ?? ""; } }

    /// The Markdown text.  Lines end in "\r", as in a TextBox.
    public string Text
    {
        get { var s = Raw; return s.EndsWith('\r') ? s[..^1] : s; }   // the document always ends with one paragraph mark
        set { Document.SetText(TextSetOptions.None, value ?? ""); contentChanged = false; Restyle(); }
    }

    public int SelectionStart
    {
        get => Document.Selection.StartPosition;
        set => Document.Selection.SetRange(value, value);
    }

    private void Restyle()
    {
        var text = Raw;
        styling = true;
        try
        {
            var primary = ((SolidColorBrush)Application.Current.Resources["TextFillColorPrimaryBrush"]).Color;
            var grey = ((SolidColorBrush)Application.Current.Resources["TextFillColorSecondaryBrush"]).Color;
            var accent = ((SolidColorBrush)Application.Current.Resources["AccentTextFillColorPrimaryBrush"]).Color;
            var all = Document.GetRange(0, text.Length).CharacterFormat;
            all.Bold = FormatEffect.Off; all.Italic = FormatEffect.Off; all.Size = Body; all.ForegroundColor = primary; all.Name = "Segoe UI";
            var at = 0;
            foreach (var line in text.Split('\r'))
            {
                ITextCharacterFormat Part(int from, int to) => Document.GetRange(at + from, at + to).CharacterFormat;
                var hashes = 0;
                while (hashes < line.Length && line[hashes] == '#') hashes++;
                if (hashes is >= 1 and <= 3 && line.Length > hashes && line[hashes] == ' ')
                {
                    var h = Part(0, line.Length);
                    h.Bold = FormatEffect.On; h.Size = new[] { 17.5f, 14.5f, 12.5f }[hashes - 1];
                    Part(0, hashes + 1).ForegroundColor = grey;
                }
                else if (line.StartsWith("> "))
                {
                    var q = Part(0, line.Length);
                    q.Italic = FormatEffect.On; q.ForegroundColor = grey;
                }
                else
                {
                    var indent = line.Length - line.TrimStart().Length;
                    var rest = line.Substring(indent);
                    if (rest.StartsWith("- ") || rest.StartsWith("* ")) Part(indent, indent + 1).ForegroundColor = grey;
                }
                var taken = new List<(int, int)>();
                foreach (var (re, kind, width) in Inline)
                {
                    foreach (Match m in re.Matches(line))
                    {
                        var (from, to) = (m.Index, m.Index + m.Length);
                        if (taken.Any(t => from < t.Item2 && t.Item1 < to)) continue;
                        taken.Add((from, to));
                        var inner = Part(from + width, to - width);
                        switch (kind)
                        {
                            case "bold": inner.Bold = FormatEffect.On; break;
                            case "italic": inner.Italic = FormatEffect.On; break;
                            case "code": inner.Name = "Consolas"; break;
                            default: inner.ForegroundColor = accent; break;
                        }
                        Part(from, from + width).ForegroundColor = grey;
                        Part(to - width, to).ForegroundColor = grey;
                    }
                }
                at += line.Length + 1;
            }
        }
        catch (Exception) { /* formatting is cosmetic: never let it break typing */ }
        finally { styling = false; }
    }
}
