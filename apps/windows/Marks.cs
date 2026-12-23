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

    private static readonly Regex Marked = new(@"^([ \t]*)((?:[-*+]|\d{1,3}\.) \[([ xX])\] |[-*+] )");
    /// As wide as the characters are, so that the words don't move when the cursor comes to the line.
    private const float BoxRoom = 27, BulletRoom = 11, Space = 4.1f, Capitals = 10.5f, Points = 0.75f;

    private sealed record NoteMark(int Start, int End, int Words, bool Box, bool Done);
    private readonly List<NoteMark> marks = new();
    private Canvas? over;
    private bool placing;

    /// Make room for the mark of a line that starts at `at`, and remember where it goes.
    private void Mark(int at, string line, Match m)
    {
        var box = m.Groups[3].Success;
        var room = (box ? BoxRoom : BulletRoom) * Points;
        var before = m.Groups[1].Value.Sum(c => c == '\t' ? 48 : Space) * Points;
        // Lines that go on start below the words, not below the mark.
        Document.GetRange(at, at + line.Length).ParagraphFormat.SetIndents(-before, room + before, 0);
        marks.Add(new NoteMark(at, at + line.Length, at + m.Length, box, box && m.Groups[3].Value != " "));
    }

    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        if (VisualTreeHelper.GetChildrenCount(this) == 0 || VisualTreeHelper.GetChild(this, 0) is not Grid root) return;
        over = new Canvas();
        if (root.RowDefinitions.Count > 0) Grid.SetRowSpan(over, root.RowDefinitions.Count);
        if (root.ColumnDefinitions.Count > 0) Grid.SetColumnSpan(over, root.ColumnDefinitions.Count);
        root.Children.Add(over);
        if (GetTemplateChild("ContentElement") is ScrollViewer scroll) scroll.ViewChanged += (_, _) => PlaceMarks();
        PlaceMarks();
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
                var x = Padding.Left + place.X - (mark.Box ? BoxRoom : BulletRoom);
                var shown = mark.Box ? Box(mark) : Bullet();
                Canvas.SetLeft(shown, x + 1); Canvas.SetTop(shown, y - shown.Height / 2);
                over.Children.Add(shown);
            }
        });
    }

    private static Brush Of(string name) => (Brush)Application.Current.Resources[name];

    private static FrameworkElement Bullet() => new Ellipse { Width = 4.5, Height = 4.5, Fill = Of("TextFillColorSecondaryBrush"), IsHitTestVisible = false };

    private FrameworkElement Box(NoteMark mark)
    {
        var square = new Border { Width = 16, Height = 16, CornerRadius = new CornerRadius(4) };
        if (mark.Done)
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
