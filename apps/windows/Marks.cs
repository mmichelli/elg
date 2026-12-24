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
    private const float BoxRoom = 27, BulletRoom = 11, Space = 4.1f, Capitals = 10.5f, Points = 0.75f;

    /// Who and when, noted beside an item the talk came to (the core's `moment_span`).
    private static readonly Regex Moment = new(@" (\uD83D\uDCAC|\u2713\??) [^\uD83D\u2713]*(?:\d:\d\d|\]\])\s*$");
    private const float BubbleRoom = 18;

    private enum Kind { Bullet, Open, Done, Talked }
    /// A mark, the line it is in, and the words it stands before.
    private sealed record NoteMark(int Start, int End, int Words, Kind Kind);
    private readonly List<NoteMark> marks = new();
    private Canvas? over;
    private bool placing;

    /// Make room for the mark of a line that starts at `at`, and remember where it goes.
    private void Mark(int at, string line, Match m)
    {
        var box = m.Groups[3].Success;
        var room = (box ? BoxRoom : BulletRoom) * Points;
        var before = m.Groups[1].Value.Sum(c => c == '\t' ? 48 : char.IsDigit(c) ? 8.1f : Space) * Points;
        // Lines that go on start below the words, not below the mark.
        Document.GetRange(at, at + line.Length).ParagraphFormat.SetIndents(-before, room + before, 0);
        marks.Add(new NoteMark(at, at + line.Length, at + m.Length, !box ? Kind.Bullet : m.Groups[3].Value == " " ? Kind.Open : Kind.Done));
    }

    /// A box on the cursor's line, or after a number: its characters stay, unseen under it, so that the cursor and the words keep their places.
    private void MarkHere(int at, string line, Match m, ITextCharacterFormat characters, Windows.UI.Color page)
    {
        characters.ForegroundColor = page;
        // As wide as the box's room: an x is wider than a space, and after a number there is no dash.
        var wide = BoxRoom + (m.Groups[3].Value == " " ? 0 : 2.8f) - (m.Groups[2].Value[0] == '[' ? 10 : 0);
        characters.Spacing = (BoxRoom - wide) / m.Groups[2].Length * Points;
        Mark(at, line, m);
        var format = Document.GetRange(at, at + line.Length).ParagraphFormat;
        format.SetIndents(-format.LeftIndent, format.LeftIndent, 0);
    }

    /// Who and when are set apart from the words, and the speech bubble gives way to an icon.
    private void Noted(int at, Match m, Windows.UI.Color grey)
    {
        var whole = Document.GetRange(at + m.Index, at + m.Index + m.Length);
        var quiet = whole.CharacterFormat.GetClone();
        quiet.Size = 9.75f; quiet.ForegroundColor = grey;
        whole.CharacterFormat = quiet;
        var bubble = m.Groups[1];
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
        if (root.RowDefinitions.Count > 0) Grid.SetRowSpan(over, root.RowDefinitions.Count);
        if (root.ColumnDefinitions.Count > 0) Grid.SetColumnSpan(over, root.ColumnDefinitions.Count);
        root.Children.Add(over);
        if (GetTemplateChild("ContentElement") is ScrollViewer scroll) scroll.ViewChanged += (_, _) => PlaceMarksAgain();
        PlaceMarks();
    }

    /// The page moved.  When it was not the user who moved it, the text can still tell its old
    /// place for a moment: the marks are laid now, and once more when it has come to rest.
    private void PlaceMarksAgain()
    {
        PlaceMarks();
        if (atRest is null)
        {
            atRest = DispatcherQueue.CreateTimer();
            atRest.Interval = TimeSpan.FromMilliseconds(150);
            atRest.IsRepeating = false;
            atRest.Tick += (_, _) => PlaceMarks();
        }
        // Started again while it runs, it waits from the start.
        atRest.Start();
    }
    private Microsoft.UI.Dispatching.DispatcherQueueTimer? atRest;

    /// Scroll just far enough for the cursor's line to be seen.
    internal void ShowCursor()
    {
        Document.Selection.ScrollIntoView(PointOptions.None);
        PlaceMarksAgain();
    }

    /// Lay the marks where their lines are now, once the text has its place on the page.
    private void PlaceMarks()
    {
        if (placing || over is null) return;
        placing = true;
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
        {
            placing = false;
            over.Children.Clear();
            over.Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(0, 0, ActualWidth, ActualHeight) };
            foreach (var mark in marks)
            {
                Document.GetRange(mark.Words, mark.Words).GetPoint(HorizontalCharacterAlignment.Left, VerticalCharacterAlignment.Baseline, PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var place);
                // In the middle of the capitals, whatever air there is around the line.
                var y = Padding.Top + place.Y - Capitals / 2;
                if (y < -20 || y > ActualHeight + 20) continue;
                var x = Padding.Left + place.X - mark.Kind switch { Kind.Bullet => BulletRoom, Kind.Talked => BubbleRoom, _ => BoxRoom };
                var shown = mark.Kind switch { Kind.Bullet => Bullet(), Kind.Talked => Bubble(), _ => Box(mark) };
                Canvas.SetLeft(shown, x + 1); Canvas.SetTop(shown, y - shown.Height / 2);
                over.Children.Add(shown);
            }
        });
    }

    private static Brush Of(string name) => (Brush)Application.Current.Resources[name];

    private static FrameworkElement Bullet() => new Ellipse { Width = 4.5, Height = 4.5, Fill = Of("TextFillColorSecondaryBrush"), IsHitTestVisible = false };

    private static FrameworkElement Bubble() => new FontIcon { Glyph = "\uE8BD", FontSize = 12, Width = 14, Height = 14, Foreground = Of("TextFillColorSecondaryBrush"), IsHitTestVisible = false };

    private FrameworkElement Box(NoteMark mark)
    {
        var square = new Border { Width = 16, Height = 16, CornerRadius = new CornerRadius(4) };
        if (mark.Kind == Kind.Done)
        {
            square.Background = Of("AccentFillColorDefaultBrush");
            square.Child = new FontIcon { Glyph = "\uE73E", FontSize = 11, Foreground = Of("TextOnAccentFillColorPrimaryBrush") };
        }
        else
        {
            // Painted, though see-through: only then can the inside be clicked.
            square.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
            square.BorderBrush = Of("ControlStrongStrokeColorDefaultBrush");
            square.BorderThickness = new Thickness(1.25);
        }
        square.PointerPressed += (_, e) => e.Handled = true;
        square.Tapped += (_, e) => { e.Handled = true; if (!IsReadOnly) Ticked?.Invoke(mark.Start, mark.End); };
        return square;
    }
}
