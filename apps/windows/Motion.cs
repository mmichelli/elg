using System.Numerics;
using Microsoft.UI.Composition;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;

namespace Elg;

/// The little that moves (docs/design-system.md, Motion).  Nothing here changes any text,
/// and with Windows set to show no animations nothing moves.
public static class Motion
{
    /// How long a change takes.
    public static readonly TimeSpan Change = TimeSpan.FromMilliseconds(220);
    private static readonly Windows.UI.ViewManagement.UISettings Settings = new();
    // The build that films the motion runs on a Windows that is set to show none.
    public static bool Moves => Settings.AnimationsEnabled || Environment.GetEnvironmentVariable("ELG_SHOW") == "motion";

    /// Fast at first and settling, from 0 to 1.
    private static double Settling(TimeSpan passed) => 1 - Math.Pow(1 - Math.Clamp(passed / Change, 0, 1), 3);

    /// Draw a line through the words, from the first letter to the last.
    public static void Strike(TextBlock words, bool atOnce = false)
    {
        var all = words.Text;
        words.Opacity = 0.6;
        void Through(int to)
        {
            words.Inlines.Clear();
            words.Inlines.Add(new Run { Text = all[..to], TextDecorations = Windows.UI.Text.TextDecorations.Strikethrough });
            words.Inlines.Add(new Run { Text = all[to..] });
        }
        if (atOnce || !Moves) { Through(all.Length); return; }
        var began = DateTime.UtcNow;
        void Draw(object? sender, object e)
        {
            var at = Settling(DateTime.UtcNow - began);
            var to = (int)Math.Round(all.Length * at);
            // Never between the two halves of one letter.
            if (to > 0 && to < all.Length && char.IsLowSurrogate(all[to])) to++;
            // Taken back in the middle of it: that has the last word.
            if (words.Opacity == 1 || at >= 1) CompositionTarget.Rendering -= Draw;
            if (words.Opacity != 1) Through(to);
        }
        CompositionTarget.Rendering += Draw;
    }
    public static void Unstrike(TextBlock words) { var all = string.Concat(words.Inlines.OfType<Run>().Select(r => r.Text)); words.Opacity = 1; words.Inlines.Clear(); words.Text = all; }

    /// One thing on the page goes and another comes in: what is below them slides to its new place.
    public static void Fold(StackPanel page, FrameworkElement goes, FrameworkElement? comes, Action after)
    {
        if (!Moves) { after(); return; }
        var had = goes.ActualHeight;
        double needs = 0;
        if (comes is not null)
        {
            comes.Measure(new Windows.Foundation.Size(double.PositiveInfinity, double.PositiveInfinity));
            needs = comes.DesiredSize.Height;
        }
        goes.IsHitTestVisible = false; goes.MinHeight = 0;
        // The space between two things goes with them.  It is what is below that moves up:
        // something without a height cannot give up any more.
        Action<double> Below(FrameworkElement x)
        {
            var next = page.Children.IndexOf(x) + 1;
            if (next >= page.Children.Count || page.Children[next] is not FrameworkElement below) return _ => { };
            var m = below.Margin;
            return part => below.Margin = new Thickness(m.Left, m.Top - page.Spacing * part, m.Right, m.Bottom);
        }
        var closes = Below(goes);
        Action<double> opens = comes is null ? _ => { } : Below(comes);
        var began = DateTime.UtcNow;
        void Draw(object? sender, object? e)
        {
            var at = Settling(DateTime.UtcNow - began);
            goes.Height = had * (1 - at);
            closes(at); opens(1 - at);
            // Gone before the next row has moved up over it.
            goes.Opacity = Math.Max(0, 1 - 2 * at);
            if (comes is not null) { comes.Height = needs * at; comes.Opacity = at; }
            if (at < 1) return;
            CompositionTarget.Rendering -= Draw;
            after();
        }
        Draw(null, null);
        CompositionTarget.Rendering += Draw;
    }

    /// The notes on the page have just been written: they come in from the top, line after line.  What the
    /// page showed already stays where it is, and nothing is taken away first.  Asked before `next`, the note
    /// as it reads now, is put in the box; what is given back starts the motion once it is.
    public static Action? Written(MarkdownBox box, string next)
    {
        if (!Moves || box.XamlRoot is null || box.ActualHeight <= 0) return null;
        var (was, now) = (box.Text, next.Replace("\r\n", "\r").Replace('\n', '\r'));
        var same = 0;
        while (same < was.Length && same < now.Length && was[same] == now[same]) same++;
        if (same == now.Length) return null;
        // The line the first new word is on: from its top down, the page is new.
        var line = same == 0 ? 0 : was.LastIndexOf('\r', same - 1) + 1;
        box.Document.GetRange(line, line).GetPoint(HorizontalCharacterAlignment.Left, VerticalCharacterAlignment.Top, PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var place);
        var (height, top) = (box.ActualHeight, Math.Max(box.Padding.Top + place.Y - box.Scrolled, 0));
        // Below what is seen: there is nothing to bring in.
        if (top >= height) return null;
        return () =>
        {
            var visual = ElementCompositionPreview.GetElementVisual(box);
            var clip = visual.Compositor.CreateInsetClip();
            visual.Clip = clip;
            var wipe = visual.Compositor.CreateScalarKeyFrameAnimation();
            wipe.InsertKeyFrame(0, (float)(height - top));
            wipe.InsertKeyFrame(1, 0, visual.Compositor.CreateCubicBezierEasingFunction(new Vector2(0.3f, 0.6f), new Vector2(0.4f, 1)));
            wipe.Duration = TimeSpan.FromMilliseconds(700);
            var batch = visual.Compositor.CreateScopedBatch(CompositionBatchTypes.Animation);
            clip.StartAnimation("BottomInset", wipe);
            batch.Completed += (_, _) => visual.Clip = null;
            batch.End();
        };
    }

    /// Who and when has just been noted beside an item: its line glows for a moment.
    public static void Arrives(MarkdownBox box, string before, string after)
    {
        if (!Moves || box.XamlRoot is null) return;
        var (was, now) = (before.Split('\r'), after.Split('\r'));
        if (was.Length != now.Length) return;
        var changed = Enumerable.Range(0, now.Length).Where(n => was[n] != now[n]).ToList();
        // A note that was loaded is no news.
        if (changed.Count > 2) return;
        foreach (var n in changed.Where(n => now[n].StartsWith(was[n]) && now[n][was[n].Length..].Contains("\U0001F4AC")))
        {
            var start = now.Take(n).Sum(l => l.Length + 1);
            var end = start + now[n].Length;
            box.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => Glow(box, start, end));
        }
    }

    /// Something said has been put on the page: it glows.
    public static void Added(MarkdownBox box, int start, int end)
    {
        if (Moves) box.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => Glow(box, start, end));
    }

    // Where a text is on the page is told from inside the padding of its box.
    private static void Glow(MarkdownBox box, int start, int end)
    {
        if (box.XamlRoot is null) return;
        box.Document.GetRange(start, end).GetRect(PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var place, out _);
        if (place.Width <= 0 || place.Height <= 0) return;
        var top = box.Padding.Top + place.Y - box.Scrolled;
        // Not on screen: there is nothing to light up.
        if (top < 0 || top + place.Height > box.ActualHeight) return;
        var accent = ((SolidColorBrush)Application.Current.Resources["AccentFillColorDefaultBrush"]).Color;
        var light = new Border { Width = place.Width + 14, Height = place.Height + 4, CornerRadius = new CornerRadius(6), IsHitTestVisible = false,
            Background = new SolidColorBrush(accent) { Opacity = 0.16 } };
        var over = new Popup { XamlRoot = box.XamlRoot, IsHitTestVisible = false, Child = light };
        var at = box.TransformToVisual(null).TransformPoint(new Windows.Foundation.Point(box.Padding.Left + place.X - 7, top - 2));
        (over.HorizontalOffset, over.VerticalOffset) = (at.X, at.Y);
        over.IsOpen = true;
        var visual = ElementCompositionPreview.GetElementVisual(light);
        var bright = visual.Compositor.CreateScalarKeyFrameAnimation();
        bright.InsertKeyFrame(0, 0); bright.InsertKeyFrame(0.12f, 1); bright.InsertKeyFrame(0.45f, 1); bright.InsertKeyFrame(1, 0);
        bright.Duration = TimeSpan.FromMilliseconds(1400);
        var batch = visual.Compositor.CreateScopedBatch(CompositionBatchTypes.Animation);
        visual.StartAnimation("Opacity", bright);
        batch.Completed += (_, _) => over.IsOpen = false;
        batch.End();
    }
}
