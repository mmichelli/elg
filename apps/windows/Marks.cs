// Bullets and boxes in the notes.  The text stays `- ` and `- [ ] `: off the
// cursor's line those characters are hidden, and the mark is laid over the
// room they leave.  A click on a box ticks it, or takes the tick away.
using System.Text.RegularExpressions;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace Elg;

public sealed partial class MarkdownBox
{
    /// A box was clicked: the line it is in, counted in characters from the start of the text.
    public event Action<int, int>? Ticked;

    private static readonly Regex Marked = new(@"^([ \t]*(?:\d{1,3}\. (?=\[))?)((?:(?<=\d\. )|[-*+] )\[([ xX])\] |[-*+] )");
    /// As wide as the characters are, so that the words don't move when the cursor comes to the line.
    private const float BoxRoom = 30.6f, BulletRoom = 12.5f, Space = 4.65f, Capitals = 11.9f, Points = 0.75f;

    /// Who and when, noted beside an item the talk came to (the core's `moment_span`).
    private static readonly Regex Moment = new(@" (\uD83D\uDCAC|\u2713\??) [^\uD83D\u2713]*(?:\d:\d\d|\]\])\s*$");
    private const float BubbleRoom = 20.4f;

    private enum Kind { Bullet, Open, Done, Talked }
    /// A mark, the line it is in, and the words it stands before.
    private sealed record NoteMark(int Start, int End, int Words, Kind Kind);
    private readonly List<NoteMark> marks = new();
    private Canvas? over;
    private ScrollViewer? scroll;

    /// How far the page is scrolled.  The text tells its places as if it never was.
    internal double Scrolled => scroll?.VerticalOffset ?? 0;
    private bool placing;

    /// Make room for the mark of a line that starts at `at`, and remember where it goes.
    private void Mark(int at, string line, Match m)
    {
        var box = m.Groups[3].Success;
        var room = (box ? BoxRoom : BulletRoom) * Points;
        var before = m.Groups[1].Value.Sum(c => c == '\t' ? 48 : char.IsDigit(c) ? 9.2f : Space) * Points;
        // Lines that go on start below the words, not below the mark.
        Document.GetRange(at, at + line.Length).ParagraphFormat.SetIndents(-before, room + before, 0);
        marks.Add(new NoteMark(at, at + line.Length, at + m.Length, !box ? Kind.Bullet : m.Groups[3].Value == " " ? Kind.Open : Kind.Done));
    }

    /// A box on the cursor's line, or after a number: its characters stay, unseen under it, so that the cursor and the words keep their places.
    private void MarkHere(int at, string line, Match m, ITextCharacterFormat characters, Windows.UI.Color page)
    {
        characters.ForegroundColor = page;
        // As wide as the box's room: an x is wider than a space, and after a number there is no dash.
        var wide = BoxRoom + (m.Groups[3].Value == " " ? 0 : 3.2f) - (m.Groups[2].Value[0] == '[' ? 11.3f : 0);
        characters.Spacing = (BoxRoom - wide) / m.Groups[2].Length * Points;
        Mark(at, line, m);
        var format = Document.GetRange(at, at + line.Length).ParagraphFormat;
        format.SetIndents(-format.LeftIndent, format.LeftIndent, 0);
    }

    /// Who and when are set apart from the words, and the speech bubble gives way to an icon.  In the form the
    /// app has wherever it tells who and when: the name in the colour of the words, the time quiet, and upright
    /// after a quote as well.
    private void Noted(int at, Match m, Windows.UI.Color grey, Windows.UI.Color ink)
    {
        var whole = Document.GetRange(at + m.Index, at + m.Index + m.Length);
        var quiet = whole.CharacterFormat.GetClone();
        quiet.Size = 10.6f; quiet.ForegroundColor = grey; quiet.Italic = FormatEffect.Off;
        whole.CharacterFormat = quiet;
        var bubble = m.Groups[1];
        var said = m.Value.TrimEnd();
        var (name, time) = (bubble.Index + bubble.Length + 1, m.Index + said.LastIndexOf(' '));
        if (time > name && char.IsDigit(said[^1])) Document.GetRange(at + name, at + time).CharacterFormat.ForegroundColor = ink;
        if (bubble.Value == "\u2713") return;
        var words = at + bubble.Index + bubble.Length + 1;
        Document.GetRange(at + bubble.Index, words).CharacterFormat.Hidden = FormatEffect.On;
        Document.GetRange(at + m.Index, at + m.Index + 1).CharacterFormat.Spacing = BubbleRoom * Points;
        marks.Add(new NoteMark(at, at, words, Kind.Talked));
    }

    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        if (VisualTreeHelper.GetChildrenCount(this) == 0 || VisualTreeHelper.GetChild(this, 0) is not Grid root) return;
        over = new Canvas();
        above = Edge(VerticalAlignment.Top);
        below = Edge(VerticalAlignment.Bottom);
        foreach (var layer in new FrameworkElement[] { over, above, below })
        {
            if (root.RowDefinitions.Count > 0) Grid.SetRowSpan(layer, root.RowDefinitions.Count);
            if (root.ColumnDefinitions.Count > 0) Grid.SetColumnSpan(layer, root.ColumnDefinitions.Count);
            root.Children.Add(layer);
        }
        scroll = GetTemplateChild("ContentElement") as ScrollViewer;
        if (scroll is not null) scroll.ViewChanged += (_, _) => { SoftenEdges(); PlaceMarks(); };
        PlaceMarks();
    }

    // Where the text goes on above or below the box, the end of what is seen passes into the page: no line is cut
    // through the middle.  A contrast theme keeps its plain edge, and so do the PC's colours, whose page is see-through.
    private const double SoftEdge = 24;
    private Border? above, below;
    private Windows.UI.Color softInto;
    private static Border Edge(VerticalAlignment side) => new() { Height = SoftEdge, VerticalAlignment = side, IsHitTestVisible = false, Opacity = 0 };

    private void SoftenEdges()
    {
        if (scroll is null || above is null || below is null) return;
        if (Theme.Contrast || Theme.Ground is not SolidColorBrush ground) { above.Opacity = below.Opacity = 0; return; }
        if (above.Background is null || softInto != ground.Color)
        {
            softInto = ground.Color;
            var clear = Windows.UI.Color.FromArgb(0, softInto.R, softInto.G, softInto.B);
            (above.Background, below.Background) = (Downwards(softInto, clear), Downwards(clear, softInto));
        }
        // At the end of the text there is nothing more to come, and its last line is seen in full.
        above.Opacity = Math.Clamp(Scrolled / SoftEdge, 0, 1);
        below.Opacity = Math.Clamp((scroll.ScrollableHeight - Scrolled) / SoftEdge, 0, 1);
        if (FocusState == FocusState.Unfocused) return;
        // So is the line being written on, wherever on the page it is.
        Document.Selection.GetPoint(HorizontalCharacterAlignment.Left, VerticalCharacterAlignment.Baseline, PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var cursor);
        var baseline = Padding.Top + cursor.Y - Scrolled;
        var (top, bottom) = (baseline - FontSize, baseline + FontSize / 2);
        if (bottom > 0 && top < SoftEdge) above.Opacity = 0;
        if (top < ActualHeight && bottom > ActualHeight - SoftEdge) below.Opacity = 0;
    }

    private static LinearGradientBrush Downwards(Windows.UI.Color from, Windows.UI.Color to) => new()
    {
        StartPoint = new Windows.Foundation.Point(0, 0), EndPoint = new Windows.Foundation.Point(0, 1),
        GradientStops = { new GradientStop { Offset = 0, Color = from }, new GradientStop { Offset = 1, Color = to } },
    };

    /// Lay the marks where their lines are now, once the text has its place on the page.
    private void PlaceMarks()
    {
        if (placing || over is null) return;
        placing = true;
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => { placing = false; LayMarks(); });
    }

    /// Lay the marks where their lines are at this moment.
    private void LayMarks()
    {
        if (over is null) return;
        SoftenEdges();
        over.Children.Clear();
        over.Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(0, 0, ActualWidth, ActualHeight) };
        var contrast = Theme.Contrast;
        foreach (var mark in marks)
        {
            Document.GetRange(mark.Words, mark.Words).GetPoint(HorizontalCharacterAlignment.Left, VerticalCharacterAlignment.Baseline, PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var place);
            // In the middle of the capitals, whatever air there is around the line.
            var y = Padding.Top + place.Y - Scrolled - Capitals / 2;
            if (y < -20 || y > ActualHeight + 20) continue;
            var x = Padding.Left + place.X - mark.Kind switch { Kind.Bullet => BulletRoom, Kind.Talked => BubbleRoom, _ => BoxRoom };
            var shown = mark.Kind switch { Kind.Bullet => Bullet(), Kind.Talked => Bubble(), _ => Box(mark, contrast) };
            Canvas.SetLeft(shown, x + 1); Canvas.SetTop(shown, y - shown.Height / 2);
            over.Children.Add(shown);
        }
    }

    /// Lay the marks at once, so that they come with the words they belong to and not a moment after them.
    /// They are laid again when the page has settled, so one that cannot be placed yet is no loss.
    private void MarkNow()
    {
        if (!drawn) return;
        try { LayMarks(); } catch (Exception) { /* a mark is cosmetic: never let it break the page */ }
    }

    private static Brush Of(string name) => (Brush)Application.Current.Resources[name];

    private static FrameworkElement Bullet() => new Ellipse { Width = 5, Height = 5, Fill = Of("TextFillColorSecondaryBrush"), IsHitTestVisible = false };

    private static FrameworkElement Bubble() => new FontIcon { Glyph = "\uE8BD", FontSize = 13, Width = 15, Height = 15, Foreground = Of("TextFillColorSecondaryBrush"), IsHitTestVisible = false };

    private FrameworkElement Box(NoteMark mark, bool contrast)
    {
        var square = new Border { Width = 18, Height = 18, CornerRadius = new CornerRadius(5) };
        if (mark.Kind == Kind.Done)
        {
            square.Background = Of("AccentFillColorDefaultBrush");
            square.Child = new FontIcon { Glyph = "\uE73E", FontSize = 12, Foreground = Of("TextOnAccentFillColorPrimaryBrush") };
        }
        else
        {
            // Painted, though see-through: only then can the inside be clicked.
            square.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
            // A contrast theme has no colour for a quiet edge: there the box is drawn in the colour of the words.
            square.BorderBrush = Of(contrast ? "TextFillColorPrimaryBrush" : "ControlStrongStrokeColorDefaultBrush");
            square.BorderThickness = new Thickness(1.5);
        }
        square.PointerPressed += (_, e) => e.Handled = true;
        square.Tapped += (_, e) => { e.Handled = true; if (!IsReadOnly) Ticked?.Invoke(mark.Start, mark.End); };
        return square;
    }
}
