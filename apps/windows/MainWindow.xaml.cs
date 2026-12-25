using System.Text.Json.Nodes;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using Windows.UI.Text;

namespace Elg;

/// One window: a list of meetings that stays closed until asked for, and
/// the notepad, summary or saved meeting beside it.
public sealed partial class MainWindow : Window
{
    private readonly Core core;
    private readonly SplitView split = new() { DisplayMode = SplitViewDisplayMode.Inline, IsPaneOpen = false, OpenPaneLength = 260 };
    private readonly StackPanel meetings = new() { Spacing = 2 };
    private readonly TextBlock vaultLabel = new() { TextWrapping = TextWrapping.Wrap, Opacity = 0.7, FontSize = 14 };
    private readonly StackPanel people = new() { Orientation = Orientation.Horizontal, Spacing = 6 };
    private readonly ScrollViewer peopleScroll = new() { HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled, HorizontalScrollMode = ScrollMode.Auto };
    private readonly StackPanel transcript = new() { Spacing = 14, Padding = new Thickness(18) };
    private readonly ScrollViewer transcriptScroll = new() { Width = 360, Visibility = Visibility.Collapsed, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
    private string? homePerson;
    // Earlier meetings ticked on the home screen, for the next meeting to follow.
    private readonly List<string> homePicked = new();
    private string summaryMarkdown = "";
    private string peopleKey = "\u0000";
    private bool naming;
    private readonly TextBox title = new() { BorderThickness = new Thickness(0), FontWeight = FontWeights.Bold, FontSize = 29.4, MinWidth = 240, PlaceholderText = "Meeting title",
        // It wraps, as words on a page do: a field of one line has an × beside it to empty it with.
        TextWrapping = TextWrapping.Wrap, Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), Padding = new Thickness(0), Margin = new Thickness(0, 20, 0, 4) };
    private readonly TextBlock status = new() { VerticalAlignment = VerticalAlignment.Center, FontSize = 14, Padding = new Thickness(8), Margin = new Thickness(0, 0, 150, 0) };
    private readonly ContentPresenter body = new() { HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch };
    private readonly ContentPresenter footer = new() { HorizontalContentAlignment = HorizontalAlignment.Stretch };
    private const string TypeHere = "Type your notes, or what you want to find out.\nCtrl+Enter makes a checkbox.\nCtrl+Shift+Enter adds what was just said.";
    private readonly MarkdownBox notes = new() { PlaceholderText = TypeHere };
    private readonly MarkdownBox savedText = new MarkdownBox().Named("Notes");
    private readonly DispatcherTimer clock = new() { Interval = TimeSpan.FromSeconds(1) };
    // In the title bar on every page: shows or hides the list of meetings.
    private readonly Button listToggle = new() { Content = new FontIcon { Glyph = "\uE700", FontSize = 16 }, Width = 40, Height = 36, Padding = new Thickness(0), Margin = new Thickness(4, 0, 4, 0),
        Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) };

    private string screen = "meeting";      // meeting | summary | saved
    private string? savedPath;
    /// The button with what can be done to the saved note.
    private Button? savedActions;
    // The saved file on screen is a note or its transcript: the note it belongs to, where the transcript is, and who spoke.
    private string savedNote = "", savedTranscript = "";
    private List<string> savedSpeakers = new();
    // The voices in it nobody has named, each with something it said, and names they may have.
    private JsonArray savedUnnamed = new(), savedNames = new();
    private bool allTodo;   // every item still to do is listed, not only the first few
    private readonly HashSet<string> foldedTodo = new();   // finished items that have folded away
    private bool justWritten;   // the notes read in next have just been written
    private string? opening;   // the saved meeting that is being read in
    private int opened;   // how many times one was: only the last reading is shown
    private bool saving;   // a meeting is being saved, and its note is the next page
    private CheckBox? firstTodo;   // for the film of what moves
    // The questions asked in the saved meeting on screen.
    private JsonArray savedAsked = new();
    // Whether there is a folder of questions and answers: only then is it said how many were asked.
    private bool keepsAnswers;
    private string? writingPath;   // the meeting whose notes are being written, as last seen
    // The offer on the home screen: a call that has started, or the calendar's meeting.
    private InfoBar offer = new();
    private string? caller, notNow;
    // The call an open meeting is recording, and the offer to stop once it has let go of the microphone.
    private string? onCall; private int callGone;
    private string? justRecorded;   // no new offer for the call whose meeting has just been saved
    private int seenRev;            // the core's count of note changes that were not typing, as last taken in
    private string renderKey = "", homeKey = "";
    private readonly InfoBar ended = new() { IsOpen = false, IsClosable = true, Severity = InfoBarSeverity.Informational, IsIconVisible = false };
    // Whether the call app has let go of the microphone in this meeting, when the question was last asked, and when
    // somebody last made a sound, as far as the app can tell from what the core says of the meeting.
    private bool endedLeft;
    private DateTime? endedAsked, lastSound;
    private int heardSegments;
    private int Segments => core.State["segments"]?.AsArray().Count ?? 0;
    // The offer on a page that waits, when a call app takes the microphone: one line at the lower edge, with Start.
    private readonly InfoBar callLine = new() { IsOpen = false, IsClosable = true, Severity = InfoBarSeverity.Informational, IsIconVisible = false };
    // The call the offer was made for, how many times, and when last.
    private string? offeredTo;
    private int offeredTimes;
    private DateTime offeredAt;
    // The sheet the page is on.  Its colours are set in code, and set again when Windows turns light or dark.
    private readonly Border sheet = new();
    // When the page of a meeting that waits came up: its bar lets the second click of a double click pass.
    private long readySince;
    // Search while it is on its way up after being opened by typing: it is given what is typed meanwhile.
    private Action<char>? typedMore;
    private int ticks;
    // In the title bar while a saved meeting is on the page: whose its voices are and how many questions were asked,
    // what Elg is doing with its notes, and the offer to write them now.  Nothing stands above the note's title.
    private readonly Grid savedDoing = new() { ColumnSpacing = 10, Margin = new Thickness(0, 0, 150, 0), Visibility = Visibility.Collapsed };
    private readonly StackPanel savedChips = new() { Orientation = Orientation.Horizontal, Spacing = 6 };
    private readonly TextBlock savedWhere = new() { Opacity = 0.7, FontSize = 14, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center, MaxWidth = 460 };
    private readonly HyperlinkButton savedOffer = new() { Content = "Write them now", Padding = new Thickness(6, 3, 6, 4), VerticalAlignment = VerticalAlignment.Center, Visibility = Visibility.Collapsed };
    /// What the core tells of the saved meeting on the page: the line that goes with it, and whether its notes can be written now and its stop undone.
    private JsonNode? SavedTold => core.State["saved"] is { } told && told["path"]?.GetValue<string>() == savedPath ? told : null;
    private string shownScreen = "";
    /// What the page is of, the summary that is on it, and what the bar has on it.
    private string pageOf = "", summaryKey = "", barSays = "";
    /// In the bar: how long until a stopped meeting is saved, and the button that fetches what Elg still needs.  Both say something else by the second.
    private TextBlock? stoppedLine;
    private Button? getting;
    /// What was just pressed for, where that makes its page anew: a line of the summary, or a meeting to follow up.  And its button on the new page.
    private object? pressed;
    private Button? pressedAgain;
    private readonly Welcome welcome;
    private bool welcomeTried;   // for the screenshots
    private int countdown;
    private int demo;
    private bool loading;
    // The request in which the core was last told the notes.
    private int sentNotes;
    // How many of the moments beside items the editor has shown ("ticks_made"), and the line the cursor is on.
    private int seenTicks;
    private int? cursorLine;

    /// The line (from 0) and column of an offset in the editor's text, whose lines end in '\r'.
    private static (int, int) LineAndColumn(string text, int at)
    {
        at = Math.Clamp(at, 0, text.Length);
        var start = at == 0 ? 0 : text.LastIndexOf('\r', at - 1) + 1;
        return (text[..at].Count(c => c == '\r'), at - start);
    }
    /// The offset of a line and column, kept inside that line and the text.
    private static int OffsetOf(string text, int line, int column)
    {
        var start = 0;
        for (var n = 0; n < line; n++) { var next = text.IndexOf('\r', start); if (next < 0) return text.Length; start = next + 1; }
        var end = text.IndexOf('\r', start);
        return Math.Min(start + column, end < 0 ? text.Length : end);
    }
    // What the app has to say during a meeting: never a dialog, which would take the keyboard from the notes.
    private readonly InfoBar trouble = new() { IsOpen = false, IsClosable = true, Severity = InfoBarSeverity.Warning };
    // What Elg remarks of the meeting and that stays: one side is not heard at all, or Elg has stopped listening.
    // Which of the two it is, and the sides that were not heard when it was said.
    private readonly InfoBar stays = new() { IsOpen = false, IsClosable = true, Severity = InfoBarSeverity.Warning };
    private string staysAbout = "", notHeardThen = "";
    // The answer to a question that was just asked: one quiet line over the notes' lower edge.  It leaves them and the keyboard alone.
    private readonly Border answer = new() { Visibility = Visibility.Collapsed, VerticalAlignment = VerticalAlignment.Bottom, HorizontalAlignment = HorizontalAlignment.Stretch, MaxWidth = 640,
        CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1), Padding = new Thickness(14, 8, 8, 8), Margin = new Thickness(0, 0, 0, 12) };
    // Vim's mode, when its keys are the chosen ones.
    private readonly TextBlock mode = new() { FontSize = 14, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center };
    private readonly StackPanel bars = new() { Spacing = 6 };
    private static readonly string Rescue = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Elg", "unsaved-notes.md");

    /// Tell the core what the notes are now.  If the core has stopped, keep them in a file instead.
    private void PushNotes()
    {
        sentNotes = core.Send("set_notes", new JsonObject { ["text"] = notes.Text, ["line"] = cursorLine, ["seen_ticks"] = seenTicks });
        if (!core.Stopped) return;
        try { Directory.CreateDirectory(Path.GetDirectoryName(Rescue)!); File.WriteAllText(Rescue, notes.Text.Replace("\r\n", "\n").Replace("\r", "\n")); }
        catch (IOException) { }
    }
    private static string ConfigPath => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Elg", "config.json");

    public MainWindow()
    {
        InitializeComponent();
        answer.SizeChanged += (_, _) => MakeRoom(notes, answer);
        savedLine.SizeChanged += (_, _) => MakeRoom(savedText, savedLine);
        SystemBackdrop = new MicaBackdrop();
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1200, 820));
        var icon = Path.Combine(AppContext.BaseDirectory, "elg.ico");
        if (File.Exists(icon)) AppWindow.SetIcon(icon);
        core = new Core(DispatcherQueue);
        core.Changed += Render;
        welcome = new Welcome(PressWelcome);
        core.WelcomeMoved += () => { if (core.Welcome is { } page) welcome.Update(page); if (core.Welcome is not null != (shownScreen == "welcome")) Render(); };
        core.Failed += message => _ = Tell(message);
        core.Said += Remark;
        core.Written += NotesReady;
        Activated += (_, e) => inFront = e.WindowActivationState != WindowActivationState.Deactivated;
        core.Tip += GiveTip;
        core.UpdateInstalling += () => Application.Current.Exit();
        AppWindow.Closing += (_, e) => { if (!ReadyToClose()) e.Cancel = true; };
        trouble.CloseButtonClick += (_, _) => trouble.IsOpen = false;
        callLine.ActionButton = new Button { Content = "Start", Style = (Style)Application.Current.Resources["AccentButtonStyle"] }.OnClick(() => { callLine.IsOpen = false; Begin(); });
        // Put away by hand it is answered; taken away by Elg it is not.
        callLine.CloseButtonClick += (_, _) => OfferAnswered();
        Closed += (_, _) => { if (core.Phase != "none" && core.Phase != "idle") PushNotes(); core.Close(); };

        // --- pane: meetings ---
        var pane = new Grid { Padding = new Thickness(12) };
        pane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        pane.RowDefinitions.Add(new RowDefinition());
        pane.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        pane.Children.Add(Heading("Meetings"));
        var scroll = new ScrollViewer { Content = meetings, Margin = new Thickness(0, 8, 0, 8) };
        Grid.SetRow(scroll, 1); pane.Children.Add(scroll);
        var paneFoot = new StackPanel { Spacing = 4 };
        paneFoot.Children.Add(vaultLabel);
        paneFoot.Children.Add(new HyperlinkButton { Content = "Change folder…", Padding = new Thickness(0) }.OnClick(ChooseVault));
        Grid.SetRow(paneFoot, 2); pane.Children.Add(paneFoot);
        split.Pane = pane;

        // --- title bar: the window's own, with the meetings button and the recording status in it ---
        ExtendsContentIntoTitleBar = true;
        AppWindow.TitleBar.PreferredHeightOption = Microsoft.UI.Windowing.TitleBarHeightOption.Tall;
        var bar = new Grid { Height = 48 };
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        bar.ColumnDefinitions.Add(new ColumnDefinition());
        bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        listToggle.OnClick(() => split.IsPaneOpen = !split.IsPaneOpen).Named("Show or hide the list of meetings");
        ToolTipService.SetToolTip(listToggle, "Show or hide the list of meetings");
        bar.Children.Add(listToggle);
        var drag = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        var caption = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 0, 0) };
        if (File.Exists(icon)) caption.Children.Add(new Image { Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri(icon)), Width = 16, Height = 16 });
        caption.Children.Add(new TextBlock { Text = "Elg", FontSize = 14, VerticalAlignment = VerticalAlignment.Center });
        caption.Children.Add(mode);
        drag.Children.Add(caption);
        Grid.SetColumn(drag, 1); bar.Children.Add(drag);
        // Beside the part that drags the window: hovering does nothing there.
        Grid.SetColumn(status, 2); bar.Children.Add(status);
        // The same place has what is said of a saved meeting.  Its chips take the room that is left, and scroll sideways where that is too little.
        savedDoing.ColumnDefinitions.Add(new ColumnDefinition());
        savedDoing.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        savedDoing.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        savedDoing.Children.Add(new ScrollViewer { Content = savedChips, VerticalAlignment = VerticalAlignment.Center, HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled, HorizontalScrollMode = ScrollMode.Auto });
        Grid.SetColumn(savedWhere, 1); savedDoing.Children.Add(savedWhere);
        Grid.SetColumn(savedOffer, 2); savedDoing.Children.Add(savedOffer);
        savedOffer.Click += (_, _) => core.Send("write_notes", new JsonObject { ["path"] = savedNote });
        Grid.SetColumn(savedDoing, 2); bar.Children.Add(savedDoing);
        Root.SizeChanged += (_, _) => savedDoing.MaxWidth = Math.Max(160, Root.ActualWidth - 330);
        SetTitleBar(drag);
        title.HorizontalAlignment = HorizontalAlignment.Stretch;
        // The title is words on the page, as the notes are: no field shows around it, and no line under it while it is typed in.
        foreach (var state in new[] { "", "PointerOver", "Focused", "Disabled" }) title.Resources["TextControlBackground" + state] = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        title.Resources["TextControlBorderThemeThicknessFocused"] = new Thickness(0);
        title.Headed();
        title.LostFocus += (_, _) => { if (IsOpen && title.Text != core.Text("title")) core.Send("set_title", new JsonObject { ["title"] = title.Text }); };
        title.KeyDown += (_, e) => { if (e.Key is VirtualKey.Enter or VirtualKey.Tab) { notes.Focus(FocusState.Programmatic); e.Handled = true; } };

        // The transcript stands beside the notes with a hairline between them.
        transcriptScroll.BorderThickness = new Thickness(1, 0, 0, 0);

        // --- the page, and its commands in a pill that floats over its lower edge ---
        var main = new Grid();
        main.Children.Add(body);
        footer.VerticalAlignment = VerticalAlignment.Bottom;
        main.Children.Add(footer);
        main.Children.Add(passing);
        split.PaneBackground = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        // In Elg's colours the page is the ground itself, with a line only towards the list of meetings; in the PC's it is a sheet on the window's Mica.
        sheet.Child = main;
        sheet.CornerRadius = new CornerRadius(Theme.Worn ? 0 : 8, 0, 0, 0);
        sheet.BorderThickness = new Thickness(1, Theme.Worn ? 0 : 1, 0, 0);
        split.Content = sheet;
        Colour();
        // Windows turns light or dark while Elg is open: what is coloured in code is coloured again, and at once.
        Root.ActualThemeChanged += (_, _) => { Colour(); ColourCaption(); shownScreen = ""; renderKey = ""; paneKey = ""; peopleKey = "\u0000"; Render(); };
        Root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        Root.RowDefinitions.Add(new RowDefinition());
        Root.Children.Add(bar);
        Grid.SetRow(split, 1); Root.Children.Add(split);
        // Windows would show the page's first shortcut as a tooltip, wherever the mouse rests.
        Root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;

        notes.Edited += () => { if (!loading && IsOpen) PushNotes(); };
        notes.Ticked += (start, end) => Tick(notes, start, end);
        savedText.Ticked += (start, end) => Tick(savedText, start, end);
        // Nothing is noted on the line being typed on: the core is told where the cursor is.
        notes.SelectionChanged += (_, _) =>
        {
            if (loading || !IsOpen) return;
            var (line, _) = LineAndColumn(notes.Text, notes.SelectionStart);
            if (line != cursorLine) { cursorLine = line; core.Send("set_line", new JsonObject { ["line"] = line }); }
        };
        // Leaving the notes: no line is being typed on, so what was held back for one lands.
        notes.LostFocus += (_, _) =>
        {
            if (!IsOpen || cursorLine is null) return;
            cursorLine = null;
            core.Send("set_line", new JsonObject { ["line"] = null });
        };
        SaidInMenu(notes); SaidInMenu(savedText);
        ListKeys(notes, () => IsOpen);
        ListKeys(savedText, () => !savedText.IsReadOnly);
        // While the notes are being written the file is the model's to finish.
        savedText.Edited += () => { if (!loading && savedPath is not null && writingPath != savedPath) WriteSaved(savedPath); };

        // Shortcuts work wherever the focus is.
        ListenForKeys();
        Accelerator(VirtualKey.Escape, VirtualKeyModifiers.None, () => { if (screen == "summary") { screen = "meeting"; Render(); } });
        Root.KeyDown += (_, e) =>
        {
            var ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
            if (e.Key == VirtualKey.Z && ctrl && core.Phase == "stopped") { Resume(); e.Handled = true; }
        };
        // A letter or a figure typed on the home screen begins a search with it.  A key held with Ctrl, Alt or the
        // Windows key is a command; AltGr holds the first two and types a letter of its own.
        Root.CharacterReceived += (sent, e) =>
        {
            bool Pressed(VirtualKey one) => Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(one).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
            if (!char.IsLetterOrDigit(e.Character) || Pressed(VirtualKey.Control) != Pressed(VirtualKey.Menu) || Pressed(VirtualKey.LeftWindows) || Pressed(VirtualKey.RightWindows)) return;
            // Search is on its way up: what is typed before its field has the keyboard is for that field.
            if (typedMore is { } takes) { takes(e.Character); e.Handled = true; return; }
            if (shownScreen != "home" || e.OriginalSource is TextBox or PasswordBox or RichEditBox or AutoSuggestBox) return;
            e.Handled = true;
            _ = Lookup(load: false, typed: e.Character.ToString());
        };

        clock.Tick += (_, _) =>
        {
            // For screenshots in CI: ELG_SHOW=home|ready|meeting|transcript|summary|saved|actions|word|questions walks to one screen.
            if (core.Phase != "none" && Environment.GetEnvironmentVariable("ELG_SHOW") is { } want)
            {
                demo++;
                if (demo == 1 && want is "saved" or "actions" or "word" or "taken" && core.State["library"]?.AsArray().FirstOrDefault() is { } m) OpenSaved(m["path"]!.GetValue<string>());
                // A voice without a name is given the name of somebody else in the meeting: Elg asks first.
                if (demo == 3 && want == "taken" && savedPath is not null && savedUnnamed.FirstOrDefault()?["label"]?.GetValue<string>() is { } unnamed
                    && savedSpeakers.FirstOrDefault(spoken => spoken != unnamed && savedUnnamed.All(nameless => nameless?["label"]?.GetValue<string>() != spoken)) is { } taken) NameSpeaker(savedPath, unnamed, taken);
                if (demo == 1 && want == "questions" && core.State["library"]?.AsArray().LastOrDefault() is { } last) OpenSaved(last["path"]!.GetValue<string>());
                if (demo == 3 && want == "questions" && savedPath is not null) _ = Questions(savedPath);
                if (demo == 3 && want == "actions") savedActions?.Flyout.ShowAt(savedActions);
                if (demo == 3 && want == "word" && savedPath is not null) _ = PutWordRight(savedPath, "tiers", "plans");
                if (demo == 1 && want == "ready") NewMeeting();
                if (demo == 1 && want is "meeting" or "transcript" or "summary") NewMeeting(now: true);
                if (demo == 2 && want is "meeting" or "transcript" or "summary") core.Send("add_people", new JsonObject { ["name"] = "Anna, Tomas" });
                if (demo == 1) AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(0, 0, 1024, 740));
                if (demo == 5 && want == "summary") { screen = "summary"; core.Send("summarize"); }
                if (demo == 5 && want == "transcript") ToggleTranscript();
                // For a film of what moves: something is ticked, an item comes up, the notes are written.
                if (want == "motion")
                {
                    if (demo == 3 && firstTodo is { } box) { box.IsChecked = true; TickTodo(box); }
                    if (demo == 10) NewMeeting(now: true);
                    if (demo == 11) { notes.Text = "What we need to get through:\r- [ ] annual discount\r- [ ] migration email"; PushNotes(); }
                    if (demo == 28) Stop();
                }
                if (demo == 2 && want == "settings") Settings();
                if (want == "welcome" && !welcomeTried) { welcomeTried = true; core.Send("welcome_listen"); }
            }
            if (++ticks % 3 == 0) WatchForCalls();
            if (ticks % 30 == 0 && core.Phase == "idle") Render();   // "next" becomes "now" as the clock moves
            if (core.Phase == "recording") core.Send("state");
            if (core.Phase == "stopped" && countdown > 0)
            {
                countdown--; if (countdown == 0) Save(); else Render();
            }
        };
        clock.Start();
        RegisterGlobalKey();
        try
        {
            // A notification is answered where it is: Take notes opens the meeting already listening, and
            // Stop and save stops it.  A click anywhere else on it brings the app forward with what it is about.
            Microsoft.Windows.AppNotifications.AppNotificationManager.Default.NotificationInvoked += (_, e) =>
            {
                var chosen = e.Arguments.TryGetValue("action", out var action) ? action : "";
                var written = e.Arguments.TryGetValue("note", out var note) ? note : null;
                DispatcherQueue.TryEnqueue(() =>
                {
                    Activate();
                    if (chosen == "start" && core.Phase == "idle") NewMeeting(now: true);
                    else if (chosen == "start" && core.Phase == "ready") { screen = "meeting"; LeaveSaved(); Begin(); }
                    else if (chosen == "stop") Stop();
                    else if (chosen == "meeting" && IsOpen) { screen = "meeting"; LeaveSaved(); Render(); }
                    else if (written is not null) OpenSaved(written);
                });
            };
            Microsoft.Windows.AppNotifications.AppNotificationManager.Default.Register();
            canNotify = true;
        }
        catch (Exception) { /* no notifications on this system; the offer still shows in the window */ }

        if (!core.Running) Root.Loaded += (_, _) => _ = Tell("Elg couldn't start: elg-service.exe is missing or was blocked. Installing it again may help.");
        var vault = Environment.GetEnvironmentVariable("ELG_VAULT") ?? ReadConfig("vault");
        // Asked first: whether the welcome page is the one to show.
        core.Send("welcome", new JsonObject { ["data_dir"] = DataDir, ["path"] = Documents, ["engine"] = Engine, ["all"] = !string.IsNullOrEmpty(vault),
            // How the computer is set up: from it the core guesses what is spoken here.
            ["paths"] = new JsonArray(System.Globalization.CultureInfo.CurrentUICulture.Name, System.Globalization.CultureInfo.CurrentCulture.Name) });
        if (!string.IsNullOrEmpty(vault) && Directory.Exists(vault)) OpenVault(vault);
        Render();
    }

    private bool IsOpen => core.Phase is "ready" or "recording" or "stopped";
    private bool canNotify;
    // Whether Elg's window is the one in front.
    private bool inFront = true;

    /// What Elg remarks.  That a side is not heard at all, or that Elg has stopped listening, has to be known while
    /// there is a meeting left to mend: a line that stays, and with Elg's window behind others a notification as
    /// well.  Why the download stopped stands on the home screen for as long as it holds.  Everything else passes.
    private void Remark(string about, string text)
    {
        if (about is "unheard" or "not_listening" && core.Phase == "recording")
        {
            (staysAbout, notHeardThen) = (about, NotHeard());
            stays.Message = text;
            stays.IsOpen = true;
            var two = text.Split(". ", 2);
            if (!inFront) Notify(two[0], two.Length > 1 ? two[1] : "", "action", "meeting");
        }
        else if (about != "download_stopped") Pass(text);
        else if (shownScreen != "home") _ = Tell(text);
    }

    /// A meeting's notes are written.  With Elg in front that is a word that passes; behind other windows the
    /// person has gone back to other work, and is called back to the notes themselves.
    private void NotesReady(string path, JsonNode? ready)
    {
        if (ready is null) return;
        var says = ready["title"]!.GetValue<string>();
        if (inFront) Pass(says);
        else Notify(says, ready["body"]!.GetValue<string>(), "note", path);
    }

    /// The sides not heard yet in the meeting that is on.
    private string NotHeard() => string.Join(",", new[] { "you", "call" }.Where(side => core.State["hears"]?[side]?.GetValue<string>() == "not_yet"));

    /// Said as a notification as well: for what has to be known while Elg's window is behind others.  A click on
    /// it brings Elg forward with what it is about, which `key` and `value` name.
    private void Notify(string title, string text, string key, string value)
    {
        if (!canNotify) return;
        try
        {
            var said = new Microsoft.Windows.AppNotifications.Builder.AppNotificationBuilder().AddArgument(key, value).AddText(title);
            if (text.Length > 0) said.AddText(text);
            Microsoft.Windows.AppNotifications.AppNotificationManager.Default.Show(said.BuildNotification());
        }
        catch (Exception) { canNotify = false; }
    }

    /// The program that has the microphone open, as Windows records it for its
    /// privacy settings: a use that has started and not stopped.  Not this app.
    private static string? MicrophoneUser()
    {
        try
        {
            using var root = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone");
            if (root is null) return null;
            string? Using(Microsoft.Win32.RegistryKey parent, bool paths)
            {
                foreach (var name in parent.GetSubKeyNames())
                {
                    if (name == "NonPackaged") continue;
                    using var key = parent.OpenSubKey(name);
                    if (key?.GetValue("LastUsedTimeStop") is not long stop || stop != 0 || key.GetValue("LastUsedTimeStart") is not long start || start == 0) continue;
                    var app = paths ? Path.GetFileNameWithoutExtension(name.Replace('#', '\\')) : name.Split('_')[0].Split('.').Last();
                    if (app.Contains("elg", StringComparison.OrdinalIgnoreCase) || app.Length == 0) continue;
                    return char.ToUpperInvariant(app[0]) + app[1..];
                }
                return null;
            }
            using var desktop = root.OpenSubKey("NonPackaged");
            return (desktop is null ? null : Using(desktop, paths: true)) ?? Using(root, paths: false);
        }
        catch (Exception) { return null; }
    }

    /// Notice a call starting and offer to take notes, in the window and as a notification.  And while Elg
    /// listens, ask whether the meeting is over when it looks that way.  Elg asks, and never stops by itself: a
    /// call app can let go of the microphone for a moment, and people can sit quiet.
    private void WatchForCalls()
    {
        var offers = core.State["offer_on_call"]?.GetValue<bool>() != false;
        var now = DateTime.UtcNow;
        if (core.Phase != "recording" || !offers)
        {
            if (core.Phase != "recording") (endedLeft, endedAsked) = (false, null);
            (onCall, callGone) = (null, 0);
            ended.IsOpen = false;
        }
        else
        {
            if (MicrophoneUser() is { } talking) { onCall = talking; justRecorded = talking; callGone = 0; }
            else if (onCall is not null) callGone++;
            var left = callGone >= 2;
            var quiet = lastSound is { } then && now - then >= TimeSpan.FromMinutes(10);
            // The call app is back at the microphone, or somebody made a sound: the question goes with its reason.
            if (!left && !quiet) ended.IsOpen = false;
            // Asked once when the call app lets go, and when nobody has made a sound for ten minutes, in a room as
            // well; once asked, not again for half an hour.
            var due = (left && !endedLeft) || (quiet && (endedAsked is not { } asked || now - asked >= TimeSpan.FromMinutes(30)));
            endedLeft |= left;
            if (due)
            {
                endedAsked = now;
                ended.Message = left ? $"{onCall} has left the microphone. Has the call ended?" : "It's been quiet for a while. Has the meeting ended?";
                ended.ActionButton = new Button { Content = "Stop and save", Style = (Style)Application.Current.Resources["AccentButtonStyle"] }.OnClick(Stop);
                ended.IsOpen = true;
                // With the notes in front, the line in the window is enough.
                if (canNotify && !inFront)
                {
                    try
                    {
                        Microsoft.Windows.AppNotifications.AppNotificationManager.Default.Show(
                            new Microsoft.Windows.AppNotifications.Builder.AppNotificationBuilder().AddArgument("action", "meeting").AddText(left ? "Has the call ended?" : "Has the meeting ended?").AddText("Elg is still listening.")
                                // Answered where it is asked, and on the screen for as long as Windows lets a notification stay.
                                .AddButton(new Microsoft.Windows.AppNotifications.Builder.AppNotificationButton("Stop and save").AddArgument("action", "stop"))
                                .SetDuration(Microsoft.Windows.AppNotifications.Builder.AppNotificationDuration.Long).BuildNotification());
                    }
                    catch (Exception) { canNotify = false; }
                }
            }
        }
        // The offer is for the home screen, and for a page that waits.
        var waits = core.Phase is "idle" or "ready";
        var found = waits && offers ? MicrophoneUser() : null;
        if (waits) { if (found is null) justRecorded = null; else if (found == justRecorded) found = null; }
        // Asked when a call app takes the microphone, and once more a minute later while it still has it and nobody
        // has answered: never more than twice for a call.
        if (found != offeredTo) (offeredTo, offeredTimes) = (found, 0);
        var ask = found is not null && (offeredTimes == 0 || (offeredTimes == 1 && now - offeredAt >= TimeSpan.FromMinutes(1)));
        if (ask) { offeredTimes++; offeredAt = now; }
        if (found != caller)
        {
            // The call is over, or Elg listens now: its notification is taken back.  A new call's takes the old one's place.
            if (found is null) { notNow = null; WithdrawOffer(); }
            caller = found;
            callLine.IsOpen = false;
            Render();
        }
        // A page closed with its line still up: from here on the home screen asks.
        if (core.Phase != "ready") callLine.IsOpen = false;
        if (found is null || !ask) return;
        if (core.Phase == "ready")
        {
            callLine.Message = $"{found} is using the microphone. Take notes of this call?";
            callLine.IsOpen = true;
        }
        // With a page that waits in front, its line is enough.
        if (!canNotify || (core.Phase == "ready" && inFront)) return;
        try
        {
            Microsoft.Windows.AppNotifications.AppNotificationManager.Default.Show(
                new Microsoft.Windows.AppNotifications.Builder.AppNotificationBuilder().AddArgument("action", "start").AddText($"{found} is using the microphone").AddText("Take notes of this call?")
                    .AddButton(new Microsoft.Windows.AppNotifications.Builder.AppNotificationButton("Take notes").AddArgument("action", "start"))
                    // It stays on the screen until it is answered or put away; asked again, it takes the first one's place.
                    .SetTag("call").SetScenario(Microsoft.Windows.AppNotifications.Builder.AppNotificationScenario.Reminder).BuildNotification());
        }
        catch (Exception) { canNotify = false; }
    }

    /// The offer has its answer, yes or not now: this call is not asked about again.
    private void OfferAnswered() { if (offeredTimes > 0) offeredTimes = 2; WithdrawOffer(); }

    /// The offer's notification is taken back: it has its answer, or the call it was about is over.
    private void WithdrawOffer()
    {
        if (!canNotify) return;
        try { _ = Microsoft.Windows.AppNotifications.AppNotificationManager.Default.RemoveByTagAsync("call"); } catch (Exception) { }
    }

    /// The offer on the home screen, from the call that has started and the calendar.
    private void FillOffer()
    {
        var now = core.State["calendar"]?["now"];
        var next = core.State["calendar"]?["next"];
        string Line(JsonNode e) { var who = string.Join(", ", (e["people"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>())); return $"{e["title"]!.GetValue<string>()} · {e["time"]!.GetValue<string>()}" + (who.Length > 0 ? " · " + who : ""); }
        var asking = caller is not null && caller != notNow;
        offer.IsClosable = asking;
        offer.Title = asking ? $"{caller} is using the microphone" : now is not null ? "Now" : "Next";
        offer.Message = asking ? (now is not null ? $"Take notes for {now["title"]!.GetValue<string>()}?" : "Take notes of this call?") : now is not null ? Line(now) : next is not null ? Line(next) : "";
        offer.ActionButton = asking || now is not null ? new Button { Content = "Take notes", Style = (Style)Application.Current.Resources["AccentButtonStyle"] }.OnClick(() => NewMeeting(now: asking)) : null;
        // The offer is the question and the press is the answer: with a call on, the meeting opens already listening.
        offer.IsOpen = core.Phase == "idle" && (asking || now is not null || next is not null);
    }

    private void Accelerator(VirtualKey key, VirtualKeyModifiers mods, Action run)
    {
        var a = new KeyboardAccelerator { Key = key, Modifiers = mods };
        a.Invoked += (_, e) => { run(); e.Handled = true; };
        Root.KeyboardAccelerators.Add(a);
    }

    // ---------- actions ----------
    private static string DataDir => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Elg", "data");
    /// Where notes go for somebody who has no folder in mind.
    private static string Documents => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "Elg");
    /// An engine the user chose in place of the app's own.
    private static string Engine => Environment.GetEnvironmentVariable("ELG_ENGINE") ?? ReadConfig("engine") ?? "";

    /// What a button on the welcome page asks for.
    private void PressWelcome(string act, FrameworkElement button)
    {
        switch (act)
        {
            case "documents":
                try { Directory.CreateDirectory(Documents); OpenVault(Documents); }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException) { _ = Tell($"I can't use that folder. Choose another one. ({e.Message})"); }
                break;
            case "choose": ChooseVault(); break;
            case "download": core.Send("get_models"); break;
            case "why": _ = Tell("The last message from the download:\n\n" + (core.Welcome?["details"]?.GetValue<string>() ?? "")); break;
            case "listen": core.Send("welcome_listen"); break;
            case "quiet": core.Send("welcome_quiet"); break;
            case "microphone":
                core.Send("settings", null, reply =>
                {
                    var menu = new MenuFlyout();
                    foreach (var name in (reply["result"]?["inputs"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>()).Prepend(""))
                    {
                        var one = new MenuFlyoutItem { Text = name.Length == 0 ? "System default" : name };
                        one.Click += (_, _) => core.Send("welcome_microphone", new JsonObject { ["name"] = name });
                        menu.Items.Add(one);
                    }
                    // The button may have been made again meanwhile: then the menu opens at the page.
                    menu.ShowAt(button.XamlRoot is not null && button.IsLoaded ? button : (FrameworkElement)welcome.Element);
                });
                break;
            case "start": NewMeeting(now: true); break;
            case "type": core.Send("welcome_done", null, _ => NewMeeting()); break;
            case "look": core.Send("welcome_done"); break;
            // What is spoken in meetings: the core has the answers.
            case var speak when speak.StartsWith("speak_"): core.Send("welcome_" + speak); break;
        }
    }

    private void OpenVault(string vault)
    {
        core.Send("open", new JsonObject { ["data_dir"] = DataDir, ["vault"] = vault, ["engine"] = Engine }, reply =>
        {
            if (reply["ok"]?.GetValue<bool>() != true) return;
            WriteConfig("vault", vault);
            LoadKeys();
            if (core.Phase == "stopped") countdown = 30;   // a meeting cut off by a crash is saved like any other, with time to press Resume
        });
    }

    private async Task<string?> PickFolder()
    {
        var picker = new Windows.Storage.Pickers.FolderPicker();
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        return (await picker.PickSingleFolderAsync())?.Path;
    }

    private async void ChooseVault()
    {
        if (await PickFolder() is { } folder) OpenVault(folder);
    }

    /// A new meeting waits for Start, unless `now` or the user's setting says otherwise.
    private void NewMeeting(bool now = false)
    {
        if (core.Phase == "none") { if (core.Welcome is null) ChooseVault(); return; }
        screen = "meeting"; LeaveSaved();
        if (IsOpen) { Render(); return; }
        if (homePicked.Count > 0)
        {
            var earlier = new JsonArray(); foreach (var e in homePicked) earlier.Add(e);
            homePicked.Clear();
            core.Send("follow_up", new JsonObject { ["paths"] = earlier }, _ => { shownScreen = ""; Render(); });
            return;
        }
        // With a calendar event on, the meeting arrives already named; otherwise the title is the first thing to type.
        var named = core.State["calendar"]?["now"] is not null;
        core.Send("start", new JsonObject { ["title"] = "Untitled meeting", ["now"] = now }, _ => GiveKeyboard(named ? notes : title));
    }
    private void Begin()
    {
        if (core.Phase != "ready") return;
        PushNotes();
        core.Send("begin");
    }
    /// Close a meeting that was never started; what was written in it is kept as a note.
    private void CloseMeeting()
    {
        PushNotes();
        saving = true;
        core.Send("close", null, Saved);
    }
    private void Stop()
    {
        if (core.Phase != "recording") return;
        PushNotes();
        core.Send("stop", null, _ => { countdown = 5; Render(); });
    }
    private void Resume() { countdown = 0; core.Send("resume"); }
    private void Save()
    {
        if (core.Phase != "stopped") return;
        countdown = 0;
        PushNotes();
        saving = true;
        core.Send("save", null, Saved);
    }
    private void Saved(JsonNode reply)
    {
        if (reply["result"]?["saved"]?.GetValue<string>() is { } path) { OpenSaved(path); return; }
        saving = false; Render();
    }
    private void ShowSummary()
    {
        if (!IsOpen) return;
        screen = "summary";
        core.Send("summarize");
    }
    /// The page goes into its file, unless another program changed that: then theirs is read
    /// in, and a note that was moved or deleted is not put back.
    private void WriteSaved(string path) =>
        core.Send("write_saved", new JsonObject { ["path"] = path, ["text"] = savedText.Text }, reply =>
        {
            if (savedPath != path || screen != "saved") return;
            TakeOpen(reply);
            if (reply["result"]?["reread"]?.GetValue<bool>() == true)
            {
                OpenSaved(path);
                _ = Tell("This note was changed in another program, so I read it in again. Your last edit here isn't in it.");
            }
            else if (reply["result"]?["gone"]?.GetValue<bool>() == true)
            {
                ShowPerson(null);
                _ = Tell("That note was moved or deleted in another program. I haven't put it back.");
            }
        });

    /// Another page comes up: a note that is still being read in stays away.
    private void LeaveSaved() { if (core.State["said"]?["path"] is not null) core.Send("put_away"); savedOpen.Clear(); savedLooked = null; savedPath = null; opened++; opening = null; saving = false; }

    private void OpenSaved(string path, Action? then = null)
    {
        if (path != savedPath) savedLooked = null;
        var turn = ++opened;
        opening = path;
        core.Send("read_saved", new JsonObject { ["path"] = path }, reply =>
        {
            // Asked for another since, or for this one again because its notes have been written.
            if (turn != opened) return;
            var text = reply["result"]?["text"]?.GetValue<string>() ?? "";
            var note = reply["result"]?["note"]?.GetValue<string>() ?? "";
            savedNote = note.Length > 0 ? note : path;
            savedTranscript = reply["result"]?["transcript"]?.GetValue<string>() ?? "";
            savedOpen = (reply["result"]?["open"]?.AsArray() ?? new JsonArray()).Select(l => l!.GetValue<int>()).ToList();
            savedSpeakers = (reply["result"]?["speakers"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>()).ToList();
            savedUnnamed = reply["result"]?["unnamed"]?.DeepClone().AsArray() ?? new JsonArray();
            savedNames = reply["result"]?["names"]?.DeepClone().AsArray() ?? new JsonArray();
            core.Send("questions", new JsonObject { ["path"] = savedNote }, r =>
            {
                if (turn != opened) return;
                opening = null; saving = false;
                savedAsked = r["result"]?["questions"]?.AsArray() ?? new JsonArray();
                keepsAnswers = r["result"]?["keeps"]?.GetValue<bool>() == true;
                // Notes that have just been written come in below what the page shows already: nothing is taken away first.
                var comeIn = justWritten && shownScreen == "saved" && savedPath == path ? Motion.Written(savedText, text) : null;
                justWritten = false;
                // The words go on the page as the page becomes theirs.
                loading = true; savedText.Text = text;
                // Under the title: the line the cursor is on shows its Markdown.
                if (savedText.Text.IndexOf('\r') is >= 0 and var end) savedText.SelectionStart = end + 1;
                loading = false;
                savedPath = path; screen = "saved"; shownScreen = ""; Render();
                comeIn?.Invoke();
                then?.Invoke();
            });
        });
    }

    // ---------- drawing ----------
    private static TextBlock Heading(string text) => new() { Text = text, FontWeight = FontWeights.SemiBold, Opacity = 0.7, FontSize = 14, Margin = new Thickness(0, 14, 0, 0) };

    /// The page's one column.  It ends above the bar, which floats over the page's lower edge.
    private static FrameworkElement Column(FrameworkElement child, double width) =>
        new Grid { MaxWidth = width, Padding = new Thickness(20, 20, 20, BarRoom), Children = { child } };
    private const double BarRoom = 72;

    // The phase last drawn: a meeting can also be started or stopped from outside (the assistant's server).
    private string lastPhase = "";
    // A recording is asked about before the window closes; notes being written are finished first.
    private bool mayClose, closeAfterWriting, cutOffSaid;

    /// Whether the window may close now; if not, what has to come first is under way.
    public bool ReadyToClose()
    {
        // A core that has stopped can save nothing and would never answer; the meeting is on disk.
        if (mayClose || core.Stopped) return true;
        if (core.Phase == "recording") { _ = AskBeforeClosing(); return false; }
        // The end of the meeting is still being transcribed, and would be lost.
        if (core.Phase == "stopped" && core.State["left"] is not null) { _ = CloseOnceTranscribed(); return false; }
        if (core.State["writing"] is not null) { CloseOnceWritten(); return false; }
        return true;
    }

    private async Task AskBeforeClosing()
    {
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Elg is listening",
            PrimaryButtonText = "Stop, save, and close", CloseButtonText = "Keep listening", DefaultButton = ContentDialogButton.Close };
        ContentDialogResult answer;
        try { answer = await dialog.Raised().ShowAsync(); } catch (Exception) { return; }   // another dialog is already open
        if (answer != ContentDialogResult.Primary) return;
        PushNotes();
        core.Send("stop");
        // The core saves once the last words are in; then the notes are written.
        core.Send("save", null, _ => CloseOnceWritten());
    }

    /// How many minutes of a stopped meeting are still to be transcribed; 0 for the last seconds, or none.
    private int Left => core.State["left"]?.GetValue<int>() ?? 0;

    /// Save the stopped meeting once all of it is transcribed, then close; asked about when that takes minutes.
    private async Task CloseOnceTranscribed()
    {
        if (Left > 0)
        {
            var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Elg is still transcribing", Content = $"The last {Left} min aren't written down yet.",
                PrimaryButtonText = "Close when done", CloseButtonText = "Stay open", DefaultButton = ContentDialogButton.Primary };
            ContentDialogResult answer;
            try { answer = await dialog.Raised().ShowAsync(); } catch (Exception) { return; }   // another dialog is already open
            if (answer != ContentDialogResult.Primary) return;
        }
        PushNotes();
        core.Send("save", null, _ => CloseOnceWritten());
    }

    /// Close once the notes being written are done, out of sight until then; at once when none are.
    private void CloseOnceWritten()
    {
        if (core.State["writing"] is null) { mayClose = true; Close(); return; }
        closeAfterWriting = true;
        AppWindow.Hide();
    }

    private void Render()
    {
        if (closeAfterWriting && core.State["writing"] is null) { closeAfterWriting = false; mayClose = true; Close(); return; }
        if (!cutOffSaid && core.State["cut_off"]?.GetValue<bool>() == true)
        {
            cutOffSaid = true;
            _ = Tell("Elg closed while listening, so the meeting stopped there. Press Resume to carry on.");
        }
        var (phase, now) = (core.Phase, DateTime.UtcNow);
        StayAwake(phase == "recording" || core.State["left"] is not null);
        // The remark that stays is taken away once it no longer holds: the side has been heard, or the meeting is no longer listened to.
        if (stays.IsOpen && (phase != "recording" || (staysAbout == "unheard" && NotHeard() != notHeardThen))) stays.IsOpen = false;
        // The offer on a page that waits goes with the waiting.
        if (callLine.IsOpen && phase != "ready") callLine.IsOpen = false;
        if (phase != lastPhase)
        {
            // Stopped from outside: saved after a few seconds, as when the button is pressed.
            if (lastPhase == "recording" && phase == "stopped" && countdown == 0) countdown = 5;
            // Started from outside while a saved meeting was on screen, or that meeting open again: show it.
            if (lastPhase == "idle" && phase is "recording" or "ready" && screen == "saved") { screen = "meeting"; LeaveSaved(); }
            if (phase == "ready") readySince = Environment.TickCount64;
            if (phase == "recording") (lastSound, heardSegments) = (null, Segments);
            lastPhase = phase;
        }
        // Somebody makes a sound: a side speaks now, or words have come into the transcript.
        if (phase == "recording" && (Segments != heardSegments || new[] { "you", "call" }.Any(side => core.State["hears"]?[side]?.GetValue<string>() == "now")))
            (lastSound, heardSegments) = (now, Segments);
        var writing = core.State["writing"];
        var nowWriting = writing?["path"]?.GetValue<string>();
        // The notes are written: show them, also when they were done before the page was up.
        if (writingPath is { } done && nowWriting is null && done == (opening ?? (screen == "saved" ? savedPath : null))) { writingPath = null; justWritten = true; OpenSaved(done); return; }
        writingPath = nowWriting;
        // From the meeting straight to its note, without the home screen in between.
        if (saving && !IsOpen) return;
        var view = core.Welcome is not null && !IsOpen && screen != "saved" ? "welcome" : phase == "none" ? "novault" : screen == "saved" && savedPath is not null ? "saved" : !IsOpen ? "home" : screen;

        // header
        title.Visibility = view is "meeting" or "summary" ? Visibility.Visible : Visibility.Collapsed;
        title.IsReadOnly = view != "meeting";
        var wanted = view == "saved" ? Path.GetFileNameWithoutExtension(savedPath) ?? "" : core.Text("title");
        if (title.FocusState == FocusState.Unfocused && title.Text != wanted) title.Text = wanted;
        // While Elg listens: the sides, a red dot and the word Listening; the time is there on hover.
        status.Visibility = view is "meeting" or "summary" && (phase is "recording" or "ready") ? Visibility.Visible : Visibility.Collapsed;
        var canListen = core.State["has_engine"]?.GetValue<bool>() == true;
        // Without its download Elg cannot listen: said before a meeting starts, and while it is on.
        const string cannot = "Elg can't listen yet. Finish setting up on the home screen.";
        var grey = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"];
        var recording = $"Listening · {Clock(core.Text("elapsed"))}";
        status.Inlines.Clear();
        if (phase == "ready" || !canListen)
        {
            // A page that waits says so, and one that cannot be listened to says that, with what to do on hover.
            // The red dot and the word Listening are for a meeting that is heard.
            recording = !canListen ? cannot : "Not listening yet";
            status.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = phase != "ready" ? "Only what you type is saved" : canListen ? "Not listening yet" : "Can't listen yet", Foreground = grey });
        }
        else
        {
            // Which side Elg hears, each as the core draws it: its name, its ring, and what is said of it on hover and to a
            // screen reader.  The ring tells it, never a heavier word, which would push its neighbour; all of it is the one
            // grey but for a side that speaks now, and the red.
            foreach (var side in core.State["hears"]?["sides"]?.AsArray() ?? new JsonArray())
            {
                var ring = side!["ring"]!.GetValue<string>() switch { "filled" => "●", "whole" => "○", _ => "◌" };
                status.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = $"{ring} {side["name"]!.GetValue<string>()}   ", FontWeight = FontWeights.Medium,
                    Foreground = ring == "●" ? (Brush)Application.Current.Resources["TextFillColorPrimaryBrush"] : grey });
                recording += "\n" + side["says"]!.GetValue<string>();
            }
            status.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = "●", Foreground = (Brush)Application.Current.Resources["SystemFillColorCriticalBrush"] });
            status.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = " Listening", Foreground = grey });
        }
        // An empty page says in its first line, in words, where Elg is not listening: it waits for Start, or cannot listen at all.
        var empty = (!canListen ? cannot + "\n" : phase == "ready" ? "Press Start when the meeting begins.\n" : "") + TypeHere;
        if (notes.PlaceholderText != empty) notes.PlaceholderText = empty;
        ToolTipService.SetToolTip(status, recording);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(status, recording);

        // Most of what follows is rebuilt, and a rebuilt button loses a click that is under way: so only
        // when something other than the clock, the notes or the words being written has changed.
        // The large parts are not read through for that: they have come anew, or they have not.
        var seen = string.Join("|", core.State.AsObject().Where(part => !Fast.Contains(part.Key) && !Core.Large.Contains(part.Key)).Select(part => part.Key switch
        {
            // Without the words that grow while notes are written.
            "writing" => part.Value?["path"]?.ToJsonString(),
            "saved" => $"{part.Value?["path"]}|{part.Value?["write_now"]}|{part.Value?["can_resume"]}",
            _ => part.Value?.ToJsonString(),
        }));
        var key = $"{seen}|{core.LargeRead}|{view}|{shownScreen}|{countdown}|{string.Join(",", homePicked)}|{homePerson}|{caller}|{notNow}|{savedPath}";
        var changed = key != renderKey;
        renderKey = key;

        // pane
        var listed = $"{core.LibraryRead}|{(IsOpen ? phase + core.Text("title") : "")}|{allMeetings}";
        var anew = listed != paneKey;
        paneKey = listed;
        if (anew) meetings.Children.Clear();
        if (anew && IsOpen) meetings.Children.Add(MeetingRow(core.Text("title"), phase switch { "ready" => "Not started yet", "recording" => "Listening now", _ => "Stopped, not saved yet" }, () => { screen = "meeting"; LeaveSaved(); Render(); }));
        var library = core.State["library"]?.AsArray() ?? new JsonArray();
        foreach (var m in anew ? library.Take(allMeetings ? library.Count : MeetingsFirst) : Enumerable.Empty<JsonNode?>())
        {
            var path = m!["path"]!.GetValue<string>();
            meetings.Children.Add(MeetingRow(m["title"]!.GetValue<string>(), (m["day"] ?? m["date"])!.GetValue<string>(), () => OpenSaved(path)));
        }
        if (anew && !allMeetings && library.Count > MeetingsFirst) meetings.Children.Add(MoreMeetings(library.Count - MeetingsFirst));
        vaultLabel.Text = "Folder: " + (core.State["vault"]?.GetValue<string>() ?? "not chosen");

        // notes arriving from the core (a loaded note, or a restart)
        var coreNotes = core.Text("notes").Replace("\r\n", "\n").Replace("\n", "\r");
        // The core says when its notes changed by something other than typing (a loaded note, a follow-up,
        // a meeting found again).  Only then, and only once it has seen everything typed here, is the
        // editor's text replaced: a reply to an earlier key press must never put older text back.
        var rev = core.State["notes_rev"]?.GetValue<int>() ?? 0;
        if (IsOpen && rev != seenRev && (core.State["notes_from"]?.GetValue<int>() ?? 0) >= sentNotes)
        {
            seenRev = rev;
            seenTicks = core.State["ticks_made"]?.GetValue<int>() ?? 0;
            if (notes.Text != coreNotes)
            {
                // The cursor keeps its line and column: a tick on another line must not move it.
                var (line, column) = LineAndColumn(notes.Text, notes.SelectionStart);
                var before = notes.Text;
                loading = true; notes.Text = coreNotes; notes.SelectionStart = OffsetOf(coreNotes, line, column); loading = false;
                Motion.Arrives(notes, before, coreNotes);
            }
            // What was typed after the core stopped last time belongs to the meeting it left open.
            try
            {
                if (File.Exists(Rescue))
                {
                    var kept = File.ReadAllText(Rescue).Replace("\r\n", "\n").Replace("\n", "\r");
                    File.Delete(Rescue);
                    if (kept != notes.Text) { loading = true; notes.Text = kept; notes.SelectionStart = kept.Length; loading = false; PushNotes(); }
                }
            }
            catch (IOException) { }
        }

        // What is said of a saved meeting's written notes, as the core tells it of the meeting it read last: in the title bar,
        // with Write them now where they can be had for the asking.
        savedDoing.Visibility = view == "saved" ? Visibility.Visible : Visibility.Collapsed;
        if (view == "saved")
        {
            var said = SavedTold?["notes"]?.GetValue<string>() ?? "";
            if (said != savedWhere.Text) { savedWhere.Text = said; ToolTipService.SetToolTip(savedWhere, said); }
            savedWhere.Visibility = said.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            savedOffer.Visibility = SavedTold?["write_now"]?.GetValue<bool>() == true ? Visibility.Visible : Visibility.Collapsed;
            FillSavedLine();
        }

        FillAnswer();
        mode.Text = core.State["editor"]?["mode"]?.GetValue<string>() ?? "";
        if (!changed) return;
        FillOffer();
        // What the home screen tells of may come in after it was made.  A tick changes its own row.
        var tells = $"{core.LibraryRead}|{allMeetings}|" + string.Join("|", new[] { "everyone", "open_questions", "newer", "can_update", "updating", "update_waits", "download_stopped" }.Select(k => core.State[k]?.ToJsonString()));
        if (view == "home" && tells != homeKey) { homeKey = tells; shownScreen = ""; }
        // A page and its bar are made anew only when they say something else: what is made anew forgets how far down it
        // was read, loses a click that is under way, and lets go of the keyboard.
        var another = view != shownScreen;
        var summary = view != "summary" ? "" : string.Join("|", new[] { "upto", "points", "decisions", "actions", "questions" }.Select(k => core.State["summary"]?[k]?.ToJsonString()));
        var says = BarSays(view, phase, nowWriting);
        var (pageAnew, barAnew) = (another || summary != summaryKey, another || says != barSays);
        (summaryKey, barSays) = (summary, says);
        var (inPage, inBar) = (pageAnew ? Holds(body) : null, barAnew ? Holds(footer) : null);
        pressedAgain = null;
        if (pageAnew)
        {
            // Somebody reading further down the same page stays there.
            var of = $"{view}|{homePerson}";
            var down = of == pageOf && body.Content is ScrollViewer read ? read.VerticalOffset : 0;
            pageOf = of;
            body.Content = view switch
            {
                "novault" => HomePage("Choose the folder your notes go in: your Obsidian vault, or any other."),
                "home" => HomePage(core.State["library"]?.AsArray() is { Count: > 0 } ? "" : "No meetings yet."),
                "saved" => SavedPage(),
                "welcome" => welcome.Element,
                "summary" => SummaryPage(),
                _ => MeetingPage(),
            };
            pressed = null;
            if (down > 0 && body.Content is ScrollViewer page) page.Loaded += (_, _) => { page.UpdateLayout(); page.ChangeView(null, down, null, true); };
        }
        shownScreen = view;
        PlaceBar();

        if (view == "meeting") { FillPeople(); FillTranscript(); }
        if (barAnew) footer.Content = BarFor(view, phase, nowWriting);
        FillBar(view);
        if (inPage is not null || inBar is not null) GiveKeyboard(KeyboardFor(view, inPage, inBar), unlessTaken: true);
    }

    /// What has the keyboard in this part of the window, by its name; null when nothing in it has.
    private string? Holds(DependencyObject part)
    {
        var one = Root.XamlRoot is null ? null : FocusManager.GetFocusedElement(Root.XamlRoot) as DependencyObject;
        for (var at = one; at is not null; at = VisualTreeHelper.GetParent(at))
            if (Equals(at, part)) return Microsoft.UI.Xaml.Automation.AutomationProperties.GetName(one);
        return null;
    }

    /// Where the keyboard goes when what had it, in the page or in the bar, is made anew: to the same button, to the notes,
    /// or to the page itself, where the arrows move it and no key presses anything by mistake.  Left alone it would land on
    /// the title bar's first button, in a frame and with its tip.
    private FrameworkElement KeyboardFor(string view, string? inPage, string? inBar)
    {
        var bar = ((footer.Content as Border)?.Child as Panel)?.Children.OfType<Button>() ?? Enumerable.Empty<Button>();
        if (inBar is { Length: > 0 } && bar.FirstOrDefault(b => b.Visibility == Visibility.Visible && Microsoft.UI.Xaml.Automation.AutomationProperties.GetName(b) == inBar) is { } same) return same;
        if (pressedAgain is not null) return pressedAgain;
        if (view == "meeting") return notes;
        if (view == "saved" && inPage == "Notes") return savedText;
        var page = (FrameworkElement)body.Content;
        (page.IsTabStop, page.UseSystemFocusVisuals) = (true, false);
        return page;
    }

    /// The keyboard for something on a page: at once, or as soon as it is on screen, as what is not there yet cannot take it.
    private void GiveKeyboard(FrameworkElement to, bool unlessTaken = false)
    {
        var asked = Environment.TickCount64;
        bool Took()
        {
            if (!to.Focus(FocusState.Programmatic)) return false;
            if (to == title) title.SelectAll();
            return true;
        }
        void There(object sender, RoutedEventArgs e)
        {
            to.Loaded -= There;
            // What comes on screen much later comes for something else.
            if (Environment.TickCount64 - asked < 5000 && !(unlessTaken && Holds(body) is not null)) Took();
        }
        if (!Took()) to.Loaded += There;
    }

    /// What there is to fetch before Elg can do all it does, or is being fetched.
    private bool ToFetch => core.State["missing_models"]?.GetValue<bool>() == true || core.Text("models") == "downloading";

    /// What the bar of a page has on it, in words: it is made anew when this changes.
    private string BarSays(string view, string phase, string? nowWriting) => view switch
    {
        "home" => $"{ToFetch}|{homePicked.Count}",
        "meeting" => phase,
        "summary" => $"{core.State["summary"]?["until"]}|{core.State["summary"]?["more"]}|{Summed(core.State["summary"])}",
        "saved" => $"{nowWriting}|{SavedTold?["can_resume"]}|{core.State["can_write"]}|{core.LibraryRead}",
        _ => "",
    };

    /// What changes by the second is put into the bar that is there.
    private void FillBar(string view)
    {
        if (view == "meeting" && stoppedLine is not null)
            stoppedLine.Text = Left > 0 ? $"Stopped · still writing down the last {Left} min" : countdown > 0 ? $"Stopped · saving in {countdown} s" : "Stopped · not saved yet";
        if (view == "home" && getting is not null)
        {
            var busy = core.Text("models") == "downloading";
            // While it runs, the button says how much of how much is here and about how long is left, as the core tells it.
            var says = core.Text(busy ? "downloading" : "to_fetch");
            if (says.Length == 0) says = busy ? "Downloading…" : "Finish setting up";
            (getting.Content, getting.IsEnabled) = (says, !busy);
            getting.Named(says);
        }
    }

    /// The bar at the page's lower edge.
    private FrameworkElement? BarFor(string view, string phase, string? nowWriting)
    {
        if (view == "welcome") return null;
        if (view == "meeting") return phase switch { "ready" => ReadyBar(), "stopped" => StoppedBar(), _ => RecordingBar() };
        if (view == "summary")
        {
            var s = core.State["summary"];
            var more = Plain($"Add what was said since {Clock(s?["until"]?.GetValue<string>() ?? "")}", "", () => core.Send("summarize"));
            more.Visibility = s?["more"]?.GetValue<bool>() == true ? Visibility.Visible : Visibility.Collapsed;
            var copy = Plain("Copy", "", () =>
                {
                    var data = new Windows.ApplicationModel.DataTransfer.DataPackage(); data.SetText(summaryMarkdown);
                    Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(data);
                });
            copy.Visibility = Summed(s) ? Visibility.Visible : Visibility.Collapsed;
            return FloatBar(Plain("Back to notes", "", () => { screen = "meeting"; Render(); }, key: "Esc"), copy, more);
        }
        if (view == "saved" && savedPath is { } shown)
        {
            // The buttons act on the meeting, whichever of its two files is on screen.
            var saved = savedNote;
            var onNotes = shown == saved;
            // What is done to the note is in one menu, so that the bar holds only where to go from it.
            // The bar is at the page's lower edge: its menu opens upwards.
            var does = new MenuFlyout { Placement = Microsoft.UI.Xaml.Controls.Primitives.FlyoutPlacementMode.Top };
            void Does(string name, bool can, Action act)
            {
                var item = new MenuFlyoutItem { Text = name, IsEnabled = can };
                item.Click += (_, _) => act();
                does.Items.Add(item);
            }
            // The stop undone, for as long as the note is still only what the meeting was.
            if (SavedTold?["can_resume"]?.GetValue<bool>() == true) { Does("Resume the meeting", true, Resume); does.Items.Add(new MenuFlyoutSeparator()); }
            // Where nothing was said there is nothing to write them from.
            if (core.State["can_write"]?.GetValue<bool>() == true && savedSpeakers.Count > 0) Does("Write the notes again", nowWriting is null, () =>
            {
                if (!onNotes) OpenSaved(saved);
                core.Send("write_notes", new JsonObject { ["path"] = saved });
            });
            Does("Correct a word", nowWriting is null, () => _ = PutWordRight(shown));
            Does("Rename a speaker", savedSpeakers.Count > 0, () => _ = RenameSpeaker(shown));
            Does("Questions from this meeting", savedAsked.Count > 0, () => _ = Questions(saved));
            // What takes the note out of Elg.
            does.Items.Add(new MenuFlyoutSeparator());
            Does("Copy the notes", true, () => CopyNotes(saved));
            Does("Open the note", true, () => _ = OpenNote(shown));
            Does("Save a copy…", true, () => _ = Download(shown));
            var entry = (core.State["library"]?.AsArray() ?? new JsonArray()).FirstOrDefault(m => m!["path"]!.GetValue<string>() == saved);
            var others = new MenuFlyoutSubItem { Text = "Other meetings with" };
            foreach (var x in entry?["people"]?.AsArray() ?? new JsonArray())
            {
                var name = x!.GetValue<string>();
                var with = new MenuFlyoutItem { Text = name };
                with.Click += (_, _) => ShowPerson(name);
                others.Items.Add(with);
            }
            if (others.Items.Count > 0) { does.Items.Add(new MenuFlyoutSeparator()); does.Items.Add(others); }
            var actions = Plain("Actions", "", () => { });
            actions.Flyout = does;
            savedActions = actions;
            var said = Plain(onNotes ? "Transcript" : "Back to notes", "", () => OpenSaved(onNotes ? savedTranscript : saved));
            said.Visibility = savedTranscript.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            return FloatBar(
                // Back to the list as it was left: one person's meetings are still theirs.
                Plain("All meetings", "", () => ShowPerson(homePerson)),
                said,
                actions,
                Plain("Follow-up", "", () => FollowUp(saved), accent: true));
        }
        if (view == "home")
        {
            getting = Plain("", "", () => core.Send("get_models"));
            getting.Visibility = ToFetch ? Visibility.Visible : Visibility.Collapsed;
            return FloatBar(
                Plain("Settings", "", () => Settings(), key: KeyOf("settings")),
                Plain("Search", "", () => _ = Lookup(load: false), key: KeyOf("lookup")),
                getting,
                Plain(homePicked.Count == 0 ? "New meeting" : $"Follow up {homePicked.Count} meeting{(homePicked.Count == 1 ? "" : "s")}", "", () => NewMeeting(), accent: true, key: KeyOf("new")));
        }
        return FloatBar(Plain("Choose your folder…", "", ChooseVault, accent: true));
    }

    private static TextBlock PageTitle(string text) => new TextBlock { Text = text, FontSize = 29.4, FontWeight = FontWeights.Bold, TextTrimming = TextTrimming.CharacterEllipsis }.Headed();
    /// What is beside the point, in the one grey: small, or at the size the page is read at.
    private static TextBlock Quiet(string text, double size = 14) => new() { Text = text, FontSize = size, Opacity = 0.7, TextWrapping = TextWrapping.Wrap };

    private static readonly System.Text.RegularExpressions.Regex PastTheHour = new(@"\b(\d{2,4}):(\d\d)\b");
    /// Who said it and when, in the one form the app has for it: the name, a thin space, and the time in grey.
    private static TextBlock ByLine(string who, string when)
    {
        var line = new TextBlock { FontSize = 14 };
        line.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = who, FontWeight = FontWeights.Medium });
        // As wide as half a letter is high: after a thinner space "Speaker 2" and "1:59:24" read as "Speaker 21:59:24".
        line.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = "\u2002" + when, Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"] });
        return line;
    }

    /// A time as the core tells it, in minutes and seconds, read as a clock shows it: "119:18" is "1:59:18".
    private static string Clock(string time) => PastTheHour.Replace(time, found =>
    {
        var minutes = int.Parse(found.Groups[1].Value);
        return minutes < 60 ? found.Value : $"{minutes / 60}:{minutes % 60:00}:{found.Groups[2].Value}";
    });

    /// The colours that are set in code and not by a style: those of light or of dark, as it is now.
    private void Colour()
    {
        transcriptScroll.BorderBrush = Theme.Contrast ? (Brush)Application.Current.Resources["TextFillColorPrimaryBrush"] : Theme.Ink(0.1);
        sheet.Background = (Brush)Application.Current.Resources["LayerFillColorDefaultBrush"];
        sheet.BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"];
        if (Theme.Ground is { } ground) Root.Background = ground;
    }

    /// The window's own three buttons are drawn by Windows, in the colours of the start: after a change of light or
    /// dark they are given the new ones.  A contrast theme keeps Windows' own.
    private void ColourCaption()
    {
        if (Theme.Contrast) return;
        var dark = ((SolidColorBrush)Application.Current.Resources["TextFillColorPrimaryBrush"]).Color.R > 128;
        var ink = dark ? Microsoft.UI.Colors.White : Microsoft.UI.Colors.Black;
        var buttons = AppWindow.TitleBar;
        buttons.ButtonForegroundColor = ink;
        buttons.ButtonHoverForegroundColor = ink;
        buttons.ButtonPressedForegroundColor = ink;
        buttons.ButtonInactiveForegroundColor = Windows.UI.Color.FromArgb(255, 138, 138, 138);
        buttons.ButtonHoverBackgroundColor = Windows.UI.Color.FromArgb(24, ink.R, ink.G, ink.B);
        buttons.ButtonPressedBackgroundColor = Windows.UI.Color.FromArgb(16, ink.R, ink.G, ink.B);
    }

    // Show the meetings list, for one person or (null) everyone.
    private void ShowPerson(string? person)
    {
        homePerson = person; LeaveSaved(); screen = "meeting"; shownScreen = ""; Render();
    }

    // The meetings, newest first; `text` stands over them where there are none.
    private FrameworkElement HomePage(string text)
    {
        var p = new StackPanel { Spacing = 6 };
        p.Children.Add(PageTitle("Meetings"));
        if (text.Length > 0) p.Children.Add(Quiet(text, 17));
        // A newer version, when there is one: a line to the side, gone once it is installed.
        if (core.State["newer"]?.GetValue<string>() is string newer && Uri.TryCreate(core.Text("download"), UriKind.Absolute, out var page))
        {
            if (core.State["can_update"]?.GetValue<bool>() == true)
            {
                var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10 };
                var busy = core.State["updating"]?.GetValue<bool>() == true;
                var waits = core.Text("update_waits");
                row.Children.Add(new TextBlock { Text = $"Elg {newer} is out.", VerticalAlignment = VerticalAlignment.Center });
                var update = Pill(busy ? "Updating…" : "Update now", () => core.Send("update_now"));
                update.IsEnabled = !busy && waits == "";
                ToolTipService.SetToolTip(update, waits != "" ? waits : "Elg restarts.");
                row.Children.Add(update);
                row.Children.Add(new HyperlinkButton { Content = "What's new", NavigateUri = page, Padding = new Thickness(0) });
                p.Children.Add(row);
            }
            else p.Children.Add(new HyperlinkButton { Content = $"Elg {newer} is out. Get it from the website.", NavigateUri = page, Padding = new Thickness(0) });
        }
        // Why the download stopped, for as long as it stands still.  Elg takes it up again by itself, and the button in the bar does so now.
        if (core.Text("download_stopped") is { Length: > 0 } stopped)
            p.Children.Add(new InfoBar { IsOpen = true, IsClosable = false, Severity = InfoBarSeverity.Warning, Message = stopped, Margin = new Thickness(0, 4, 0, 0) });
        // A new bar with each home page: a control can sit in one page only.
        offer = new InfoBar { IsOpen = false, Severity = InfoBarSeverity.Informational, IsIconVisible = false, Margin = new Thickness(0, 4, 0, 6) };
        offer.CloseButtonClick += (_, _) => { notNow = caller; OfferAnswered(); Render(); };
        FillOffer();
        p.Children.Add(offer);
        // Questions nobody could answer, until somebody has.
        var open = core.State["open_questions"]?.AsArray() ?? new JsonArray();
        if (open.Count > 0) p.Children.Add(Heading("Questions without an answer"));
        foreach (var q in open.Take(3))
        {
            var file = q!["path"]!.GetValue<string>();
            var b = new Button { Content = new TextBlock { Text = q["question"]!.GetValue<string>(), FontSize = 17, TextTrimming = TextTrimming.CharacterEllipsis },
                Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0), Padding = new Thickness(12, 5, 12, 6), Margin = new Thickness(-12, 0, 0, 0) }.OnClick(() => _ = OpenNote(file));
            p.Children.Add(b);
        }
        if (open.Count > 3) p.Children.Add(Quiet($"and {open.Count - 3} more"));
        AddTodo(p);
        // Everyone met so far: click a person to see only their meetings.
        var everyone = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        foreach (var e in core.State["everyone"]?.AsArray() ?? new JsonArray())
        {
            var name = e!["name"]!.GetValue<string>();
            var b = Pill(name, () => ShowPerson(homePerson == name ? null : name));
            if (homePerson == name) Lit(b);
            everyone.Children.Add(b);
        }
        // The people narrow the list of meetings, so they stand beside its heading.
        if (core.State["library"]?.AsArray() is { Count: > 0 })
        {
            var earlier = new Grid { ColumnSpacing = 14 };
            earlier.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            earlier.ColumnDefinitions.Add(new ColumnDefinition());
            var over = Heading("Earlier meetings"); over.VerticalAlignment = VerticalAlignment.Center;
            earlier.Children.Add(over);
            var row = new ScrollViewer { Content = everyone, Margin = new Thickness(0, 14, 0, 0), HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled, HorizontalScrollMode = ScrollMode.Auto };
            Grid.SetColumn(row, 1); earlier.Children.Add(row);
            p.Children.Add(earlier);
        }
        List<string> Who(JsonNode? m) => (m!["people"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>()).ToList();
        var listed = (core.State["library"]?.AsArray() ?? new JsonArray()).Where(m => homePerson is null || Who(m).Contains(homePerson)).ToList();
        foreach (var m in listed.Take(allMeetings ? listed.Count : MeetingsFirst))
        {
            var path = m!["path"]!.GetValue<string>();
            var who = Who(m);
            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var name2 = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, VerticalAlignment = VerticalAlignment.Center };
            // A meeting in the list is set at the size the notes are read at.
            name2.Children.Add(new TextBlock { Text = m["title"]!.GetValue<string>(), FontSize = 17, FontWeight = FontWeights.Medium, TextTrimming = TextTrimming.CharacterEllipsis });
            name2.Children.Add(new TextBlock { Text = string.Join(", ", who), FontSize = 17, Opacity = 0.7, TextTrimming = TextTrimming.CharacterEllipsis });
            row.Children.Add(name2);
            var date = new TextBlock { Text = (m["day"] ?? m["date"])!.GetValue<string>(), FontSize = 14, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center };
            Grid.SetColumn(date, 2); row.Children.Add(date);
            // Tick earlier meetings for the next one to follow.
            var on = homePicked.Contains(path);
            var tick = Pill(on ? "✓" : "+", () => { pressed = path; if (on) homePicked.Remove(path); else homePicked.Add(path); shownScreen = ""; Render(); });
            if (Equals(pressed, path)) pressedAgain = tick;
            tick.Margin = new Thickness(12, 0, 12, 0);
            const string follows = "Follow this up in your next meeting";
            ToolTipService.SetToolTip(tick.Named(on ? $"{follows}: on" : $"{follows}: off"), follows);
            Grid.SetColumn(tick, 1); row.Children.Add(tick);
            // The words stand on the page's left edge; what lights up under the pointer reaches past it.
            var open2 = new Button { Content = row, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Stretch,
                Padding = new Thickness(12, 2, 12, 2), Margin = new Thickness(-12, 0, -12, 0), MinHeight = 36,
                Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) }.OnClick(() => OpenSaved(path));
            // What can be done to a row shows when it is pointed at or reached with the keyboard.
            if (homePicked.Count == 0)
            {
                tick.Opacity = 0;
                open2.PointerEntered += (_, _) => tick.Opacity = 1;
                open2.PointerExited += (_, _) => tick.Opacity = 0;
                tick.GotFocus += (_, _) => tick.Opacity = 1;
                tick.LostFocus += (_, _) => tick.Opacity = 0;
            }
            p.Children.Add(open2.Named(string.Join(", ", new[] { m["title"]!.GetValue<string>(), string.Join(", ", who), date.Text }.Where(x => x.Length > 0))));
        }
        if (!allMeetings && listed.Count > MeetingsFirst) p.Children.Add(MoreMeetings(listed.Count - MeetingsFirst));
        return new ScrollViewer { Content = new Grid { Children = { Column(p, 680) } } };   // the grid keeps the column centred
    }

    /// So many meetings are listed at first: each is several things on the page, and a list of years takes seconds to make.
    private const int MeetingsFirst = 150;
    private bool allMeetings;
    private string paneKey = "";
    /// What moves all the time, and is shown by itself.
    private static readonly string[] Fast = { "elapsed", "notes", "notes_from", "hears" };

    private HyperlinkButton MoreMeetings(int more) => new HyperlinkButton { Content = $"Show {more} more", Padding = new Thickness(0), Margin = new Thickness(0, 8, 0, 8) }.OnClick(() => { allMeetings = true; renderKey = ""; Render(); });

    private static Button MeetingRow(string name, string sub, Action open)
    {
        var p = new StackPanel { Padding = new Thickness(4, 2, 4, 2) };
        p.Children.Add(new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis });
        p.Children.Add(new TextBlock { Text = sub, FontSize = 14, Opacity = 0.7 });
        return new Button { Content = p, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left,
            Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) }.OnClick(open).Named($"{name}, {sub}");
    }

    private FrameworkElement MeetingPage()
    {
        var g = new Grid { RowSpacing = 8 };
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition());
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        if (bars.Children.Count == 0) { bars.Children.Add(ended); bars.Children.Add(callLine); bars.Children.Add(stays); bars.Children.Add(trouble); }
        Detach(bars); Grid.SetRow(bars, 4); g.Children.Add(bars); held[bars] = g;
        Detach(answer); Grid.SetRow(answer, 3); Canvas.SetZIndex(answer, 1); g.Children.Add(answer); held[answer] = g;
        Detach(title); g.Children.Add(title); held[title] = g;
        Detach(peopleScroll); Grid.SetRow(peopleScroll, 1); g.Children.Add(peopleScroll); held[peopleScroll] = g;
        Detach(notes); Grid.SetRow(notes, 3); g.Children.Add(notes); held[notes] = g;
        // The live transcript sits beside the notes when asked for.
        var both = new Grid();
        both.ColumnDefinitions.Add(new ColumnDefinition());
        both.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        both.Children.Add(Column(g, 680));
        Detach(transcriptScroll); transcriptScroll.Content ??= transcript;
        Grid.SetColumn(transcriptScroll, 1); both.Children.Add(transcriptScroll); held[transcriptScroll] = both;
        // A tip stands in the window's corner, outside the column: out of the way of the notes.
        Detach(tip); Grid.SetColumnSpan(tip, 2); Canvas.SetZIndex(tip, 1); both.Children.Add(tip); held[tip] = both;
        return both;
    }

    // Who, when, what.  Only drawn while the panel is open.  Finished turns are in one panel and what is
    // being said in another below it: words come several times a second, and two hours are over a thousand turns.
    private readonly StackPanel turns = new() { Spacing = 14 };
    private readonly StackPanel onTheirWay = new() { Spacing = 14 };
    private readonly List<string> turnsShown = new();
    private readonly TextBlock nothingSaid = Quiet("Nothing has been said yet.");
    private int turnsRead = -1;
    private string wordsShown = "";

    private void FillTranscript()
    {
        if (transcriptScroll.Visibility != Visibility.Visible) return;
        if (transcript.Children.Count == 0) foreach (var part in new UIElement[] { nothingSaid, turns, onTheirWay }) transcript.Children.Add(part);
        var saying = core.State["saying"]?.AsArray() ?? new JsonArray();
        var words = saying.ToJsonString();
        if (turnsRead == core.LargeRead && wordsShown == words) return;
        // Somebody reading further up stays there.
        var following = transcriptScroll.ScrollableHeight - transcriptScroll.VerticalOffset < 40;
        if (turnsRead != core.LargeRead) FillTurns();
        turnsRead = core.LargeRead;
        wordsShown = words;
        // Words on their way: not the transcript yet, and shown as such.
        onTheirWay.Children.Clear();
        foreach (var x in saying)
        {
            var line = new StackPanel { Spacing = 2 };
            line.Children.Add(new TextBlock { Text = x!["speaker"]!.GetValue<string>(), FontWeight = FontWeights.Medium, FontSize = 14 });
            line.Children.Add(new TextBlock { Text = x["text"]!.GetValue<string>() + " …", TextWrapping = TextWrapping.Wrap, Opacity = 0.6, FontStyle = Windows.UI.Text.FontStyle.Italic });
            onTheirWay.Children.Add(line);
        }
        nothingSaid.Visibility = turns.Children.Count + onTheirWay.Children.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        turns.Visibility = turns.Children.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        if (following) ToTranscriptEnd();
    }

    /// Only the turns that are new or changed are made, each in its place.
    private void FillTurns()
    {
        var segments = core.State["segments"]?.AsArray() ?? new JsonArray();
        while (turns.Children.Count > segments.Count) { turns.Children.RemoveAt(turns.Children.Count - 1); turnsShown.RemoveAt(turnsShown.Count - 1); }
        for (var i = 0; i < segments.Count; i++)
        {
            var (speaker, at, text, keep) = (segments[i]!["speaker"]!.GetValue<string>(), Clock(segments[i]!["at"]!.GetValue<string>()), segments[i]!["text"]!.GetValue<string>(), segments[i]!["keep"]!.GetValue<bool>());
            var key = $"{speaker}|{at}|{keep}|{text}";
            if (i < turnsShown.Count && turnsShown[i] == key) continue;
            var line = new StackPanel { Spacing = 2 };
            line.Children.Add(ByLine(speaker, at));
            line.Children.Add(new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true,
                Opacity = keep ? 1 : 0.6, TextDecorations = keep ? TextDecorations.None : TextDecorations.Strikethrough });
            if (i < turnsShown.Count) { turns.Children[i] = line; turnsShown[i] = key; }
            else { turns.Children.Add(line); turnsShown.Add(key); }
        }
    }

    private void ToTranscriptEnd()
    {
        transcriptScroll.UpdateLayout();
        transcriptScroll.ChangeView(null, transcriptScroll.ScrollableHeight, null);
    }

    private void ToggleTranscript()
    {
        transcriptScroll.Visibility = transcriptScroll.Visibility == Visibility.Visible ? Visibility.Collapsed : Visibility.Visible;
        // Only while the transcript is open does the engine report words as they are said.
        core.Send("watching", new JsonObject { ["on"] = transcriptScroll.Visibility == Visibility.Visible });
        PlaceBar();
        FillTranscript();
        if (transcriptScroll.Visibility == Visibility.Visible) ToTranscriptEnd();
    }

    // Where each reused control sits now.  (Parent is not set until the page is on screen,
    // and a page can be replaced before that.)
    private readonly Dictionary<FrameworkElement, Panel> held = new();
    private void Detach(FrameworkElement e)
    {
        if (held.Remove(e, out var was)) was.Children.Remove(e);
        if (e.Parent is Panel p) p.Children.Remove(e);
    }

    private FrameworkElement Bar(params UIElement[] items)
    {
        var g = new Grid { Padding = new Thickness(20, 12, 20, 12), ColumnSpacing = 12, BorderThickness = new Thickness(0, 1, 0, 0),
            BorderBrush = (Brush)Application.Current.Resources["DividerStrokeColorDefaultBrush"] };
        for (var i = 0; i < items.Length; i++)
        {
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = items[i] is Border ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
            Grid.SetColumn((FrameworkElement)items[i], i);
            g.Children.Add(items[i]);
        }
        return g;
    }

    // The people in the meeting as pills.  The one who is talking is lit;
    // clicking a name says "this is who is talking".
    private void FillPeople()
    {
        var names = core.State["people"]?.AsArray().Select(n => n!.GetValue<string>()).ToList() ?? new List<string>();
        var speaking = core.State["speaking"];
        // Only redraw when something changed, so an open "add people" box is not closed under the user.
        var ready = core.State["phase"]?.GetValue<string>() == "ready";
        var key = string.Join("\n", names) + $"|{speaking?.ToJsonString()}|{ready}|{core.State["in_room"]?.ToJsonString()}";
        if (key == peopleKey || naming) return;
        peopleKey = key;
        peopleScroll.Content ??= people;
        people.Children.Clear();
        var lit = speaking?["name"]?.GetValue<string>() ?? "";
        var now = speaking?["now"]?.GetValue<bool>() ?? false;
        for (var i = 0; i < names.Count; i++)
        {
            var name = names[i];
            var b = Pill(name, () => core.Send("name_speaking", new JsonObject { ["name"] = name }));
            ToolTipService.SetToolTip(b, "Click while they talk. Right-click to remove.");
            if (name == lit && now) Lit(b);
            else if (name == lit) Ringed(b);
            var remove = new MenuFlyoutItem { Text = $"Remove {name}" };
            remove.Click += (_, _) => core.Send("remove_person", new JsonObject { ["name"] = name });
            b.ContextFlyout = new MenuFlyout { Items = { remove } };
            people.Children.Add(b);
        }
        // A voice without a name: say whose it is.  The name goes to the voice it was asked about,
        // whoever is talking once it is typed.
        Button? asks = null;
        if (speaking is not null && lit.Length == 0)
        {
            var since = speaking["since"]?.DeepClone();
            Button? who = null;
            who = Pill(now ? "Who's this?" : "Who was that?", () =>
            {
                // Not redrawn while a name is being given.
                naming = true;
                core.Send("who_was_that", new JsonObject { ["since"] = since?.DeepClone() }, reply =>
                {
                    var names = (reply["result"]?["names"]?.AsArray() ?? new JsonArray()).Select(n => n!.GetValue<string>());
                    var ask = WhoAsks(reply["result"]?["voice"]?.GetValue<string>(), names, name => core.Send("name_speaking", new JsonObject { ["name"] = name, ["since"] = since?.DeepClone() }));
                    ask.Closed += (_, _) => { naming = false; peopleKey = ""; FillPeople(); };
                    ask.ShowAt(who);
                });
            });
            // The colour for accent text: the fill's colour is a background, and in a contrast theme it is the button's own.
            who.Dress(Theme.Accent(0.12), Theme.Accent(0.18), Theme.Accent(0.24), (Brush)Application.Current.Resources["AccentTextFillColorPrimaryBrush"]);
            // As wide as its longer wording, so that it keeps its size when the wording changes.
            var longer = new TextBlock { Text = "Who was that?", FontWeight = FontWeights.Medium };
            longer.Measure(new Windows.Foundation.Size(double.PositiveInfinity, double.PositiveInfinity));
            who.MinWidth = Math.Ceiling(longer.DesiredSize.Width) + 24;
            asks = who;
        }
        var box = new TextBox { PlaceholderText = "Names, separated by commas", Width = 260 };
        var flyout = new Flyout { Content = box };
        box.KeyDown += (_, e) =>
        {
            if (e.Key != VirtualKey.Enter) return;
            if (!string.IsNullOrWhiteSpace(box.Text)) core.Send("add_people", new JsonObject { ["name"] = box.Text });
            flyout.Hide();
        };
        var add = Pill(names.Count == 0 ? "+ Add people" : "+", () => { });
        add.Flyout = flyout;
        add.Named("Add people");
        if (names.Count > 0) ToolTipService.SetToolTip(add, "Add people");
        people.Children.Add(add);
        // Who is asked about comes and goes: last in the row, where nothing stands behind it to be pushed.
        if (asks is not null) people.Children.Add(asks);
        if (ready) people.Children.Add(InRoom());
    }

    // A chip: a pill filled with a little of the ink.  "+" and "✓" are drawn with the system's icons.
    // Its edge is there and not seen, so that a ring around it (who spoke last) moves nothing.
    private static Button Pill(string text, Action run)
    {
        object content = text switch { "+" => new FontIcon { Glyph = "\uE710", FontSize = 12 }, "✓" => new FontIcon { Glyph = "\uE73E", FontSize = 12 }, _ => text };
        return new Button { Content = content, Padding = new Thickness(10.5, 3.5, 10.5, 4.5), BorderThickness = new Thickness(1.5), BackgroundSizing = BackgroundSizing.OuterBorderEdge,
            MinHeight = 30, FontWeight = FontWeights.Medium }
            .OnClick(run).Dress(Theme.Ink(0.07), Theme.Ink(0.11), Theme.Ink(0.15)).Pilled();
    }

    /// The chip of who is talking, or of the one that is chosen: filled with the accent, under the pointer too.
    private static void Lit(Button chip)
    {
        var (fill, words) = ((Brush)Application.Current.Resources["AccentFillColorDefaultBrush"], (Brush)Application.Current.Resources["TextOnAccentFillColorPrimaryBrush"]);
        chip.Background = fill; chip.Foreground = words;
        foreach (var state in new[] { "PointerOver", "Pressed" }) { chip.Resources["ButtonBackground" + state] = fill; chip.Resources["ButtonForeground" + state] = words; }
    }

    /// A ring in the accent colour around a chip: who spoke last, or a choice that is on.  The chip keeps its size.
    private static void Ringed(Button chip)
    {
        var accent = (Brush)Application.Current.Resources["AccentFillColorDefaultBrush"];
        chip.BorderBrush = accent;
        foreach (var state in new[] { "PointerOver", "Pressed" }) chip.Resources["ButtonBorderBrush" + state] = accent;
    }

    // The page's commands, as words in one pill that floats over the page's lower edge; the main one is filled.
    private FrameworkElement FloatBar(params UIElement[] items)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 2 };
        foreach (var item in items) row.Children.Add(item);
        var pill = new Border { Child = row, Padding = new Thickness(5), BorderThickness = new Thickness(1),
            HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(20, 0, 20, 18) };
        Raise(pill.Pilled());
        return pill;
    }

    /// The bar is centred under the notes: beside the transcript when that is open, not over it.
    private void PlaceBar() => footer.Margin = new Thickness(0, 0, shownScreen == "meeting" && transcriptScroll.Visibility == Visibility.Visible ? transcriptScroll.Width : 0, 0);

    /// Start a meeting with the same people as a saved one, from what was decided in it.
    private void FollowUp(string note) => core.Send("follow_up", new JsonObject { ["path"] = note }, _ => { LeaveSaved(); screen = "meeting"; shownScreen = ""; Render(); });

    /// The notes of a saved meeting on the clipboard, to send to the others: formatted for what shows that, a mail
    /// or a chat, and as plain text with their marks for everything else.
    private void CopyNotes(string note) => core.Send("copy_notes", new JsonObject { ["path"] = note }, reply =>
    {
        if (reply["result"]?["html"]?.GetValue<string>() is not { } html) return;
        var data = new Windows.ApplicationModel.DataTransfer.DataPackage();
        data.SetHtmlFormat(Windows.ApplicationModel.DataTransfer.HtmlFormatHelper.CreateHtmlFormat(html));
        // Lines end as Windows ends them: a program that takes only plain text may show the others as one line.
        data.SetText((reply["result"]?["plain"]?.GetValue<string>() ?? "").Replace("\r\n", "\n").Replace("\n", "\r\n"));
        Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(data);
        Pass("Notes copied");
    });

    /// <summary>Open a note in the app this computer opens Markdown files with: Obsidian, if that is the one.</summary>
    private static async Task OpenNote(string path) => await Launcher.LaunchFileAsync(await Windows.Storage.StorageFile.GetFileFromPathAsync(path));

    /// A command in words.  `key` is its shortcut, shown beside the name; `accent` fills it, one on a page at most.
    private static Button Plain(string text, string tip, Action run, bool accent = false, string key = "")
    {
        object content = text;
        if (text == "×") content = new FontIcon { Glyph = "\uE711", FontSize = 12 };
        else if (key.Length > 0)
        {
            var named = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            named.Children.Add(new TextBlock { Text = text });
            named.Children.Add(new TextBlock { Text = key, FontWeight = FontWeights.Normal, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center });
            content = named;
        }
        var b = new Button { Content = content, Padding = text == "×" ? new Thickness(10) : new Thickness(14, 6, 14, 7), FontWeight = FontWeights.Medium }.OnClick(run).Pilled();
        if (accent) b.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
        else b.Dress(new SolidColorBrush(Microsoft.UI.Colors.Transparent), Theme.Ink(0.07), Theme.Ink(0.11));
        b.Named(text == "×" ? tip : text);
        if (tip.Length > 0) ToolTipService.SetToolTip(b, tip);
        return b;
    }

    private string answerShown = "";
    /// Show what the core has above the bar now: the list the user asked for with a key
    /// (or that Elg is listening for the question), an answer that came up by itself, or nothing.
    private void FillAnswer()
    {
        var recording = core.Phase == "recording";
        var up = screen == "saved" ? null : SaidUp;
        if (up?["due"]?.GetValue<bool>() == true) { PutSaid(null); up = null; }
        var list = recording && up is null ? core.State["answers"] : null;
        var one = recording && up is null && list is null ? core.State["answer"] : null;
        answer.Visibility = up is null && list is null && one is null ? Visibility.Collapsed : Visibility.Visible;
        MakeRoom(notes, answer);
        var key = (up ?? list ?? one)?.ToJsonString() ?? "";
        // What comes up again after it was gone is said aloud again.
        if (key.Length == 0) answerShown = "";
        if (key.Length == 0 || key == answerShown) return;
        answerShown = key;
        Raise(answer);
        if (up is not null) { answer.Child = SaidList(up); return; }
        var said = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Spacing = 4 };
        var found = list?["found"]?.AsArray() ?? (one is null ? new JsonArray() : new JsonArray(one.DeepClone()));
        var chosen = list?["chosen"]?.GetValue<int>() ?? 0;
        if (list?["listening"]?.GetValue<bool>() == true) said.Children.Add(new TextBlock { Text = "Listening…", Opacity = 0.7 });
        else if (found.Count == 0) said.Children.Add(new TextBlock { Text = "Nothing about that in your questions and answers", Opacity = 0.7 });
        for (var n = 0; n < found.Count; n++)
        {
            var words = new StackPanel();
            words.Children.Add(new TextBlock { Text = found[n]!["question"]!.GetValue<string>(), FontSize = 14, Opacity = 0.7, TextTrimming = TextTrimming.CharacterEllipsis });
            words.Children.Add(new TextBlock { Text = found[n]!["text"]!.GetValue<string>(), TextTrimming = TextTrimming.CharacterEllipsis });
            // With several to choose from, the chosen one stands out, and a click chooses another.
            var item = new Border { Child = words, CornerRadius = new CornerRadius(6), Padding = new Thickness(8, 3, 8, 3), Margin = new Thickness(-8, 0, 0, 0),
                Background = found.Count > 1 && n == chosen ? (Brush)Application.Current.Resources["SubtleFillColorSecondaryBrush"] : new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
            var place = n;
            if (list is not null) item.Tapped += (_, _) => core.Send("choose_answer", new JsonObject { ["index"] = place });
            said.Children.Add(item);
        }
        var row = new Grid { ColumnSpacing = 4 };
        row.ColumnDefinitions.Add(new ColumnDefinition());
        row.Children.Add(said);
        var buttons = new List<Button>();
        if (list is not null && found.Count > 1) buttons.Add(Plain("Next", "", () => Run("answer-find"), key: KeyOf("answer-find")));
        if (found.Count > 0)
        {
            buttons.Add(Plain("Open", "", () => Run("answer-open"), key: KeyOf("answer-open")));
            buttons.Add(Plain("Link", "", () => Run("answer-link"), key: KeyOf("answer-link")));
        }
        buttons.Add(Plain("×", "Hide this answer", () => core.Send("put_away")));
        foreach (var button in buttons)
        {
            // A click leaves the cursor where it is, in the notes.
            button.AllowFocusOnInteraction = false;
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            Grid.SetColumn(button, row.ColumnDefinitions.Count - 1);
            row.Children.Add(button);
        }
        answer.Child = row;
    }

    private FrameworkElement RecordingBar()
    {
        var stop = Plain("Stop", "", Stop, key: KeyOf("start-stop"));
        stop.Dress(new SolidColorBrush(Microsoft.UI.Colors.Transparent), Theme.Ink(0.07), Theme.Ink(0.11), (Brush)Application.Current.Resources["SystemFillColorCriticalBrush"]);
        return FloatBar(
            Plain("Look up", "", () => _ = Lookup(load: false), key: KeyOf("lookup")),
            Plain("Transcript", "", ToggleTranscript, key: KeyOf("transcript")),
            Plain("Summary", "", ShowSummary, key: KeyOf("summary")),
            stop);
    }

    private FrameworkElement ReadyBar() => FloatBar(
        Plain("Start from a note", "", Rested(() => _ = Lookup(load: true)), key: KeyOf("load")),
        Plain("Look up", "", Rested(() => _ = Lookup(load: false)), key: KeyOf("lookup")),
        Plain("Close", "", Rested(CloseMeeting)),
        Plain("Start", "", Rested(Begin), accent: true, key: KeyOf("start-stop")));

    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern uint GetDoubleClickTime();
    /// A bar that has only just come up lets a click pass: the second click of a double click on New meeting was
    /// meant for the button that stood there before, and must not start the listening.
    private Action Rested(Action run) => () => { if (Environment.TickCount64 - readySince > GetDoubleClickTime()) run(); };

    /// Where they are, beside who they are: a call, or one room.  Chosen before Start.
    private Button InRoom()
    {
        var on = core.State["in_room"]?.GetValue<bool>() ?? false;
        var b = Pill("Everyone is in the room", () => core.Send("set_in_room", new JsonObject { ["on"] = !on }));
        if (on) Ringed(b);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(b, on ? "Everyone is in the room: on" : "Everyone is in the room: off");
        return b;
    }

    private FrameworkElement StoppedBar() => FloatBar(
        stoppedLine = new TextBlock { VerticalAlignment = VerticalAlignment.Center, Opacity = 0.7, Margin = new Thickness(14, 0, 8, 0) },
        Plain("Resume", "", Resume, key: "Ctrl Z"),
        Plain("Save now", "", Save, accent: true));

    /// Whether there is anything in the summary.
    private static bool Summed(JsonNode? s) => new[] { "points", "decisions", "actions", "questions" }.Any(key => s?[key]?.AsArray().Count > 0);

    private FrameworkElement SummaryPage()
    {
        var s = core.State["summary"];
        var p = new StackPanel { Spacing = 8 };
        var upto = s?["upto"]?.GetValue<int>() ?? 0;
        var until = Clock(s?["until"]?.GetValue<string>() ?? "");
        p.Children.Add(PageTitle("Summary"));
        p.Children.Add(Quiet(upto == 0 ? "Nothing has been said yet." : Summed(s) ? $"What was said up to {until}." : $"No decisions, action items, or questions up to {until}.", 17));
        var markdown = new System.Text.StringBuilder();
        foreach (var (key, name) in new[] { ("points", "Key points"), ("decisions", "Decisions"), ("actions", "Action items"), ("questions", "Open questions") })
        {
            var lines = s?[key]?.AsArray() ?? new JsonArray();
            if (lines.Count == 0) continue;
            var kept = lines.Where(l => l!["keep"]!.GetValue<bool>()).ToList();
            p.Children.Add(new TextBlock { Text = name, FontWeight = FontWeights.Bold, FontSize = 20.4, Margin = new Thickness(0, 16, 0, 0) }.Headed());
            if (kept.Count > 0) markdown.Append($"## {name}\n\n");
            foreach (var l in lines)
            {
                var keep = l!["keep"]!.GetValue<bool>();
                var index = l["index"]!.GetValue<int>();
                var text = l["text"]!.GetValue<string>();
                if (keep) markdown.Append($"- {text} ({l["speaker"]!.GetValue<string>()}, {l["at"]!.GetValue<string>()})\n");
                var row = new Grid { ColumnSpacing = 14, Padding = new Thickness(0, 4, 0, 0) };
                row.ColumnDefinitions.Add(new ColumnDefinition());
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                var words = new StackPanel { Spacing = 2 };
                words.Children.Add(new TextBlock { Text = text, FontSize = 17, TextWrapping = TextWrapping.Wrap, Opacity = keep ? 1 : 0.6, TextDecorations = keep ? TextDecorations.None : TextDecorations.Strikethrough });
                words.Children.Add(ByLine(l["speaker"]!.GetValue<string>(), Clock(l["at"]!.GetValue<string>())));
                var drop = Plain(keep ? "×" : "Undo", keep ? "Leave this line out of the saved note" : "Put this line back", () => { pressed = index; core.Send("toggle_keep", new JsonObject { ["index"] = index }); });
                drop.Opacity = 0.7; drop.VerticalAlignment = VerticalAlignment.Center;
                if (Equals(pressed, index)) pressedAgain = drop;
                Grid.SetColumn(drop, 1);
                row.Children.Add(words); row.Children.Add(drop);
                p.Children.Add(row);
            }
            if (kept.Count > 0) markdown.Append('\n');
        }
        summaryMarkdown = markdown.ToString();
        return new ScrollViewer { Content = new Grid { Children = { Column(p, 680) } } }.Named("Summary");   // the grid keeps the column centred
    }

    private FrameworkElement SavedPage()
    {
        var g = new Grid { RowSpacing = 8 };
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition());
        var path = savedPath!;
        // A note that opens with its own title is not given the file's name above it as well.
        if (!savedText.Text.StartsWith("# ")) g.Children.Add(PageTitle(Path.GetFileNameWithoutExtension(path)));
        // Nothing stands above the title: whose the voices are and how many questions were asked are in the title bar.
        savedChips.Children.Clear();
        // Notes on their way were asked for with the old labels, and would bring them back.
        if (core.State["writing"]?["path"]?.GetValue<string>() != savedNote) foreach (var voice in savedUnnamed) savedChips.Children.Add(WhoIs(path, voice!));
        if (path == savedNote && keepsAnswers && savedAsked.Count > 0)
        {
            savedChips.Children.Add(Pill(savedAsked.Count == 1 ? "One question from the meeting" : $"{savedAsked.Count} questions from the meeting", () => _ = Questions(path)));
        }
        Detach(savedText); Grid.SetRow(savedText, 1); g.Children.Add(savedText); held[savedText] = g;
        Detach(savedLine); Grid.SetRow(savedLine, 1); Canvas.SetZIndex(savedLine, 1); g.Children.Add(savedLine); held[savedLine] = g;
        return Column(g, 680);
    }

    /// A voice in a saved meeting that nobody has named: something it said, and who it may be.
    private Button WhoIs(string path, JsonNode voice)
    {
        var label = voice["label"]!.GetValue<string>();
        var ask = Pill($"Who is {label}?", () => { }).Dress(Theme.Accent(0.12), Theme.Accent(0.18), Theme.Accent(0.24), (Brush)Application.Current.Resources["AccentTextFillColorPrimaryBrush"]);
        ask.Flyout = WhoAsks(voice["said"]!.GetValue<string>(), savedNames.Select(x => x!.GetValue<string>()), who => NameSpeaker(path, label, who));
        return ask;
    }

    /// What opens where Elg asks who a voice is, on a saved meeting and while one runs: what it said, the names it may
    /// have, and a field for another.
    private static Flyout WhoAsks(string? said, IEnumerable<string> names, Action<string> named)
    {
        var panel = new StackPanel { Spacing = 8, Width = 260 };
        var ask = new Flyout { Content = panel };
        void Name(string who)
        {
            who = who.Trim();
            if (who.Length == 0) return;
            ask.Hide();
            named(who);
        }
        if (said is not null) panel.Children.Add(new TextBlock { Text = $"“{said}”", FontStyle = FontStyle.Italic, Opacity = 0.7, TextWrapping = TextWrapping.Wrap });
        foreach (var who in names) panel.Children.Add(new Button { Content = who, HorizontalAlignment = HorizontalAlignment.Stretch }.OnClick(() => Name(who)));
        var box = new TextBox { PlaceholderText = "Their name" };
        box.KeyDown += (_, e) => { if (e.Key == VirtualKey.Enter) { e.Handled = true; Name(box.Text); } };
        panel.Children.Add(box);
        ask.Opened += (_, _) => box.Focus(FocusState.Programmatic);
        return ask;
    }

    /// What is still to do from the last meetings: yours first, or one person's when the list is
    /// theirs.  A tick here is a tick in the note.
    private void AddTodo(StackPanel page)
    {
        const int first = 4;
        var everything = (core.State["todo"]?.AsArray() ?? new JsonArray()).Where(t => homePerson is null || t!["who"]!.GetValue<string>() == homePerson).ToList();
        firstTodo = null;
        if (everything.Count == 0) return;
        foldedTodo.RemoveWhere(key => !everything.Any(t => t!["key"]!.GetValue<string>() == key && t["done"]!.GetValue<bool>()));
        var list = everything.Where(t => !foldedTodo.Contains(t!["key"]!.GetValue<string>())).ToList();
        page.Children.Add(Heading("Still to do"));
        if (list.Count == 0) page.Children.Add(Quiet("Nothing left. Well done."));
        // One more is shown rather than hidden behind a button of its own size.
        var shown = allTodo || list.Count == first + 1 ? list.Count : first;
        foreach (var t in list.Take(shown)) page.Children.Add(TodoRow(t!));
        var foot = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 14, Tag = "done" };
        if (list.Count > shown) foot.Children.Add(new HyperlinkButton { Content = $"Show {list.Count - shown} more", Padding = new Thickness(0) }.OnClick(() => { allTodo = true; shownScreen = ""; renderKey = ""; Render(); }));
        if (everything.Count > list.Count)
            foot.Children.Add(new HyperlinkButton { Content = $"{everything.Count - list.Count} done", Padding = new Thickness(0) }.OnClick(() => { foldedTodo.Clear(); shownScreen = ""; renderKey = ""; Render(); }));
        if (foot.Children.Count > 0) page.Children.Add(foot);
    }

    private sealed record Todo(string Key, Grid Row, TextBlock Words);

    private Grid TodoRow(JsonNode t)
    {
        var (key, who, what, done, path) = (t["key"]!.GetValue<string>(), t["who"]!.GetValue<string>(), t["what"]!.GetValue<string>(), t["done"]!.GetValue<bool>(), t["path"]!.GetValue<string>());
        var row = new Grid { ColumnSpacing = 8, Tag = "todo" };
        row.ColumnDefinitions.Add(new ColumnDefinition());
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        // A thing to do is set at the size the notes are read at.
        var words = new TextBlock { Text = who.Length == 0 ? what : $"{who}: {what}", FontSize = 17, TextWrapping = TextWrapping.Wrap };
        if (done) Motion.Strike(words, atOnce: true);
        var tick = new CheckBox { IsChecked = done, Content = words, Tag = new Todo(key, row, words) };
        // Not on Checked: that is also raised when the page is made.
        tick.Click += (_, _) => TickTodo(tick);
        // Windows draws the box halfway down all of the words.  It belongs to the first line, however large that is set.
        tick.Loaded += (_, _) =>
        {
            if (VisualTreeHelper.GetChildrenCount(tick) == 0 || VisualTreeHelper.GetChild(tick, 0) is not Grid { Children: [Grid box, ..] }) return;
            var line = words.ContentStart.GetCharacterRect(Microsoft.UI.Xaml.Documents.LogicalDirection.Forward).Height;
            (box.VerticalAlignment, box.Margin) = (VerticalAlignment.Top, new Thickness(0, Math.Max(0, tick.Padding.Top + (line - box.Height) / 2), 0, 0));
        };
        firstTodo ??= tick;
        row.Children.Add(tick);
        // Where it comes from stands on the first line of the words, as the box does, however many there are.
        string From(string name) => $"{t[name]!.GetValue<string>()} · {t["day"]!.GetValue<string>()}";
        var from = new HyperlinkButton { Content = new TextBlock { Text = From("beside"), FontSize = 14, FontWeight = FontWeights.Medium, Opacity = 0.7 }, Padding = new Thickness(0), VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 7, 0, 0) }.OnClick(() => OpenSaved(path)).Named(From("title"));
        Grid.SetColumn(from, 1); row.Children.Add(from);
        return row;
    }

    /// The user ticked an item, or took that back.  This row shows it at once; the page is not made again under the click.
    private void TickTodo(CheckBox tick)
    {
        if (tick.Tag is not Todo todo) return;
        core.Send("tick_todo", new JsonObject { ["name"] = todo.Key });
        if (tick.IsChecked != true) { Motion.Unstrike(todo.Words); return; }
        Motion.Strike(todo.Words);
        // A few seconds to change one's mind; then the row folds away.
        var stays = DispatcherQueue.CreateTimer();
        stays.Interval = TimeSpan.FromSeconds(4); stays.IsRepeating = false;
        stays.Tick += (_, _) =>
        {
            if (tick.IsChecked != true) return;
            foldedTodo.Add(todo.Key);
            if (!todo.Row.IsLoaded || todo.Row.Parent is not StackPanel page) return;
            // The line that says how many are done takes the place the row gives up.
            StackPanel? foot = null;
            if (!page.Children.OfType<StackPanel>().Any(x => x.Tag is "done"))
            {
                foot = new StackPanel { Children = { new HyperlinkButton { Content = "1 done", Padding = new Thickness(0) } } };
                page.Children.Insert(page.Children.IndexOf(page.Children.OfType<Grid>().Last(x => x.Tag is "todo")) + 1, foot);
            }
            Motion.Fold(page, todo.Row, foot, () => { if (shownScreen == "home") { shownScreen = ""; renderKey = ""; Render(); } });
        };
        stays.Start();
    }

    // Settings: how meetings are transcribed and begin, where the notes go and who writes them, and what Elg remembers.
    private void Settings()
    {
        core.Send("settings", null, reply => _ = ShowSettings(reply["result"]));
    }
    private async Task ShowSettings(JsonNode? got)
    {
        if (Root.XamlRoot is null) return;
        var t = got?["transcriber"];
        string Str(string key) => t?[key]?.GetValue<string>() ?? "";
        bool Flag(string key, bool otherwise) => t?[key]?.GetValue<bool>() ?? otherwise;
        var panel = new StackPanel { Spacing = 10, Width = 440 };
        TextBlock Head(string text) => new() { Text = text, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 8, 0, 0) };
        TextBlock Small(string text) => new() { Text = text, FontSize = 14, Opacity = 0.7, TextWrapping = TextWrapping.Wrap };
        // A name on the left and what is done about it on the right, as in Windows' own Settings.
        Grid Row(string name, FrameworkElement does)
        {
            var row = new Grid { ColumnSpacing = 12 };
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.Children.Add(new TextBlock { Text = name, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center });
            Grid.SetColumn(does, 1); row.Children.Add(does);
            panel.Children.Add(row);
            return row;
        }
        ToggleSwitch Switch(string title, bool on)
        {
            var sw = new ToggleSwitch { IsOn = on, OnContent = "", OffContent = "", MinWidth = 0, Margin = new Thickness(0, 0, -12, 0) };   // without the room for a word after it
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(sw, title);
            Row(title, sw);
            return sw;
        }

        panel.Children.Add(Head("Transcription"));
        // Only a meeting that runs is not changed by what is chosen here.
        if (core.Phase == "recording") panel.Children.Add(Small("Used from the next time you press Start."));
        var languages = new TextBox { Header = "Languages spoken", PlaceholderText = "e.g. English, Norwegian",
            Text = string.Join(", ", (t?["languages"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>())) };
        panel.Children.Add(languages);
        var names = new List<string> { "System default" };
        names.AddRange((got?["inputs"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>()));
        var mic = Str("microphone");
        if (mic.Length > 0 && !names.Contains(mic)) names.Add(mic);
        var microphone = new ComboBox { Header = "Microphone", ItemsSource = names, SelectedIndex = mic.Length == 0 ? 0 : names.IndexOf(mic), HorizontalAlignment = HorizontalAlignment.Stretch };
        panel.Children.Add(microphone);
        var listen = Switch("Transcribe the other people", Str("system_audio") != "off");
        var apart = Switch("Tell the other people apart by voice", Flag("tell_speakers_apart", true));

        // Who turns speech into text: this computer unless the user says otherwise.
        var byService = new ComboBox { Header = "Meetings are transcribed by", HorizontalAlignment = HorizontalAlignment.Stretch,
            ItemsSource = new List<string> { "This computer", "OpenAI or similar" }, SelectedIndex = Str("service") == "openai" ? 1 : 0 };
        var serviceKey = new PasswordBox { Header = "API key", PlaceholderText = got?["has_speech_key"]?.GetValue<bool>() == true ? "saved" : "" };
        var serviceModel = new TextBox { Header = "Model", PlaceholderText = "e.g. gpt-4o-transcribe", Text = Str("service_model") };
        var serviceAddress = new TextBox { Header = "Address", PlaceholderText = "if not OpenAI itself", Text = Str("service_address") };
        foreach (var c in new FrameworkElement[] { byService, serviceKey, serviceModel, serviceAddress }) panel.Children.Add(c);
        void ShowService()
        {
            var on = byService.SelectedIndex == 1 ? Visibility.Visible : Visibility.Collapsed;
            serviceKey.Visibility = serviceModel.Visibility = serviceAddress.Visibility = on;
        }
        byService.SelectionChanged += (_, _) => ShowService();
        ShowService();

        panel.Children.Add(Head("Starting a meeting"));
        var atOnce = Switch("Listen as soon as a meeting opens", Flag("auto_start", false));
        var calendar = new TextBox { Header = "Calendar", PlaceholderText = "its private address, or an .ics file", Text = Str("calendar") };
        panel.Children.Add(calendar);
        var offerOn = Switch("Offer to take notes when a call starts", Flag("offer_on_call", true));

        panel.Children.Add(Head("Your notes"));
        var change = false;
        var changeBtn = new Button { Content = "Change…" };
        Row(core.Text("vault"), changeBtn);
        // Who writes the notes: this computer unless the user says otherwise.
        var w = got?["writer"];
        var kinds = new[] { "", "anthropic", "openai", "command" };
        var hasKey = got?["has_key"]?.GetValue<bool>() == true;
        var who = new ComboBox { Header = "Notes are written by", HorizontalAlignment = HorizontalAlignment.Stretch,
            ItemsSource = new List<string> { "This computer", "Claude (Anthropic API)", "OpenAI or similar", "A command of my own" },
            SelectedIndex = Math.Max(0, Array.IndexOf(kinds, w?["by"]?.GetValue<string>() ?? "")) };
        var apiKey = new PasswordBox { Header = "API key", PlaceholderText = hasKey ? "saved" : "" };
        var model = new TextBox { Header = "Model", Text = w?["model"]?.GetValue<string>() ?? "" };
        var address = new TextBox { Header = "Address", PlaceholderText = "if not OpenAI itself, e.g. http://localhost:11434/v1", Text = w?["address"]?.GetValue<string>() ?? "" };
        var command = new TextBox { Header = "Command", PlaceholderText = "e.g. claude -p", Text = w?["command"]?.GetValue<string>() ?? "" };
        foreach (var c in new FrameworkElement[] { who, apiKey, model, address, command }) panel.Children.Add(c);
        void ShowWriter()
        {
            var kind = kinds[Math.Max(0, who.SelectedIndex)];
            Visibility On(bool yes) => yes ? Visibility.Visible : Visibility.Collapsed;
            apiKey.Visibility = model.Visibility = On(kind is "anthropic" or "openai");
            address.Visibility = On(kind == "openai");
            command.Visibility = On(kind == "command");
            model.PlaceholderText = kind == "anthropic" ? "claude-opus-5-5 if left empty" : "";
        }
        who.SelectionChanged += (_, _) => ShowWriter();
        ShowWriter();

        var known = (core.State["known_voices"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>()).ToList();
        var words = (core.State["words"]?.AsArray() ?? new JsonArray()).Select(x => (heard: x!["heard"]!.GetValue<string>(), right: x["right"]!.GetValue<string>())).ToList();
        // There once there is something in it, and gone with the last of it.
        var left = known.Count + words.Count;
        var remembers = Head("What Elg remembers");
        if (left > 0) panel.Children.Add(remembers);
        void Remembered(string title, string command, string name)
        {
            var forget = new Button { Content = "Forget" };
            var row = Row(title, forget);
            forget.Click += (_, _) => { core.Send(command, new JsonObject { ["name"] = name }); panel.Children.Remove(row); if (--left == 0) panel.Children.Remove(remembers); };
        }
        foreach (var name in known) Remembered(name, "forget_voice", name);
        foreach (var word in words) Remembered($"{word.right} (heard as {word.heard})", "forget_word", word.heard);

        // What few people change comes last.
        panel.Children.Add(Head("More"));
        var updatesOn = Switch("Check for updates", Flag("ask_for_updates", true));
        var colours = new ComboBox { Header = "Colours", HorizontalAlignment = HorizontalAlignment.Stretch,
            ItemsSource = new List<string> { "Elg", "This computer" }, SelectedIndex = Str("colours") == "computer" ? 1 : 0 };
        panel.Children.Add(colours);
        // Once others are chosen, and not before.
        var worn = colours.SelectedIndex;
        var soon = Small("Shown the next time Elg starts.");
        soon.Visibility = Visibility.Collapsed;
        colours.SelectionChanged += (_, _) => soon.Visibility = colours.SelectedIndex == worn ? Visibility.Collapsed : Visibility.Visible;
        panel.Children.Add(soon);
        var editors = new[] { "", "vscode", "vim", "emacs" };
        var editor = new ComboBox { Header = "Keyboard shortcuts in the notes", HorizontalAlignment = HorizontalAlignment.Stretch,
            ItemsSource = new List<string> { "Standard", "VS Code", "Vim", "Emacs" }, SelectedIndex = Math.Max(0, Array.IndexOf(editors, Str("editor"))) };
        panel.Children.Add(editor);
        var questions = new TextBox { Header = "Folder for questions and answers", PlaceholderText = "Q&A if left empty", Text = Str("questions_folder") };
        panel.Children.Add(questions);

        void Keep()
        {
            var langs = new JsonArray();
            foreach (var l in languages.Text.Split(new[] { ',', ' ', ';' }, StringSplitOptions.RemoveEmptyEntries)) langs.Add(l.Trim().ToLowerInvariant());
            var keptSystem = Str("system_audio") == "off" ? "" : Str("system_audio");
            var settings = new JsonObject
            {
                ["languages"] = langs, ["model"] = Str("model"),
                ["microphone"] = microphone.SelectedIndex <= 0 ? "" : names[microphone.SelectedIndex],
                ["system_audio"] = listen.IsOn ? keptSystem : "off",
                ["tell_speakers_apart"] = apart.IsOn, ["echo_cancelling"] = Flag("echo_cancelling", true), ["noise_removal"] = Flag("noise_removal", false),
                ["calendar"] = calendar.Text.Trim(), ["offer_on_call"] = offerOn.IsOn, ["ask_for_updates"] = updatesOn.IsOn, ["auto_start"] = atOnce.IsOn, ["questions_folder"] = questions.Text.Trim(),
                ["colours"] = colours.SelectedIndex == 1 ? "computer" : "", ["editor"] = editors[Math.Max(0, editor.SelectedIndex)],
                ["service"] = byService.SelectedIndex == 1 ? "openai" : "", ["service_model"] = serviceModel.Text.Trim(), ["service_address"] = serviceAddress.Text.Trim(),
            };
            var keep = new JsonObject { ["text"] = settings.ToJsonString() };
            // A key goes to the core only when one was typed; the kept one is never read back.
            if (serviceKey.Password.Length > 0) keep["key"] = serviceKey.Password;
            var writer = new JsonObject { ["by"] = kinds[Math.Max(0, who.SelectedIndex)], ["model"] = model.Text.Trim(), ["address"] = address.Text.Trim(), ["command"] = command.Text.Trim() };
            var set = new JsonObject { ["text"] = writer.ToJsonString() };
            // A key goes to the core only when one was typed; the kept one is never read back.
            if (apiKey.Password.Length > 0) set["key"] = apiKey.Password;
            core.Send("set_settings", keep);
            core.Send("set_writer", set);
        }
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Settings", Content = new ScrollViewer { Content = panel, MaxHeight = 520, Padding = new Thickness(0, 0, 16, 0) },
            PrimaryButtonText = "Done", DefaultButton = ContentDialogButton.Primary };
        changeBtn.Click += (_, _) => { change = true; dialog.Hide(); };
        try { await dialog.Raised().ShowAsync(); } catch (Exception) { return; }
        Keep();
        if (change) ChooseVault();
    }

    private async Task Tell(string message)
    {
        if (Root.XamlRoot is null) return;
        // A line in the meeting page while a meeting is on screen; a dialog anywhere else.
        if (IsOpen && shownScreen is "meeting")
        {
            trouble.Message = message + (core.Stopped ? $" What you type is kept in {Rescue}." : "");
            trouble.IsOpen = true;
            return;
        }
        try { await new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Elg", Content = message, CloseButtonText = "OK" }.Raised().ShowAsync(); }
        catch (Exception) { /* another dialog is already open */ }
    }

    /// What an empty list says, where its first line would stand.
    private static TextBlock NothingFound() => new() { Text = "Nothing found.", Opacity = 0.7, Margin = new Thickness(16, 10, 0, 0), IsHitTestVisible = false, Visibility = Visibility.Collapsed };

    /// The vault window: answers from the local index as you type.
    private async Task Lookup(bool load, string typed = "")
    {
        if (core.Phase == "none" || Root.XamlRoot is null) return;
        if (load && !IsOpen) { await Tell("Start a meeting first"); return; }
        // Only while the meeting's notes are on screen is there somewhere to put a line.
        var typing = IsOpen && screen == "meeting";
        var box = new TextBox { PlaceholderText = load ? "Find a note to start from" : "Search your notes", Text = typed };
        var list = new ListView { Height = 300, SelectionMode = ListViewSelectionMode.Single };
        var nothing = NothingFound();
        var hits = new List<JsonNode>();
        void Search() => core.Send(load ? "notes" : "search", new JsonObject { ["query"] = box.Text }, reply =>
        {
            hits = (reply["result"]?["hits"]?.AsArray() ?? new JsonArray()).Select(h => h!).ToList();
            list.Items.Clear();
            foreach (var h in hits)
            {
                var row = new StackPanel { Padding = new Thickness(0, 6, 0, 6), Spacing = 2 };
                var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10 };
                head.Children.Add(new TextBlock { Text = h["title"]!.GetValue<string>(), FontWeight = FontWeights.SemiBold });
                head.Children.Add(new TextBlock { Text = h["beside"]!.GetValue<string>(), FontSize = 14, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center });
                row.Children.Add(head);
                var line = new TextBlock { TextWrapping = TextWrapping.Wrap, MaxLines = 3 };
                foreach (var run in h["shown"]!.AsArray())
                    line.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = run!["text"]!.GetValue<string>(), FontWeight = run["bold"]!.GetValue<bool>() ? FontWeights.SemiBold : FontWeights.Normal });
                // A task shows its box; it is ticked in the note, not here.
                row.Children.Add(h["done"] is { } done
                    ? new CheckBox { IsChecked = done.GetValue<bool>(), Content = line, IsHitTestVisible = false, IsTabStop = false }
                    : line);
                list.Items.Add(row);
            }
            if (hits.Count > 0) list.SelectedIndex = 0;
            // Before a word of two letters is typed nothing is looked for.
            nothing.Visibility = hits.Count == 0 && box.Text.Trim().Length > 1 ? Visibility.Visible : Visibility.Collapsed;
        });
        box.TextChanged += (_, _) => Search();
        // Opened by typing: the field holds what was typed, with the cursor after it.  Until it has the keyboard it is
        // given here what is typed next, and that is looked for at once: a field not yet on the screen tells of no change.
        void ToEnd() { try { box.Select(box.Text.Length, 0); } catch (Exception) { } }
        void Reached(object from, RoutedEventArgs got) { box.GotFocus -= Reached; typedMore = null; ToEnd(); DispatcherQueue.TryEnqueue(ToEnd); }
        if (typed.Length > 0) { typedMore = next => { box.Text += next; ToEnd(); Search(); }; box.GotFocus += Reached; }
        var panel = new StackPanel { Spacing = 8, Width = 560 };
        panel.Children.Add(box); panel.Children.Add(new Grid { Children = { list, nothing } });
        var dialog = new ContentDialog
        {
            XamlRoot = Root.XamlRoot, Content = panel,
            PrimaryButtonText = load ? "Use this note" : typing ? "Insert" : "Open", SecondaryButtonText = typing && !load ? "Open" : "", CloseButtonText = "Close", DefaultButton = ContentDialogButton.Primary,
        };
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(dialog, box.PlaceholderText);
        box.KeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Down && list.SelectedIndex < hits.Count - 1) { list.SelectedIndex++; e.Handled = true; }
            if (e.Key == VirtualKey.Up && list.SelectedIndex > 0) { list.SelectedIndex--; e.Handled = true; }
        };
        Search();
        ContentDialogResult result;
        try { result = await dialog.Raised().ShowAsync(); } catch (Exception) { return; } finally { typedMore = null; }
        var i = list.SelectedIndex;
        if (i < 0 || i >= hits.Count) return;
        var hit = hits[i];
        if (result == ContentDialogResult.Secondary) { _ = OpenNote(hit["path"]!.GetValue<string>()); return; }
        if (result != ContentDialogResult.Primary) return;
        if (load) { PushNotes(); core.Send("load_note", new JsonObject { ["path"] = hit["path"]!.GetValue<string>() }); return; }
        if (!typing)
        {
            // A meeting opens here; any other note where notes are edited.
            var path = hit["path"]!.GetValue<string>();
            if (hit["folder"]!.GetValue<string>() == "Meetings") OpenSaved(path); else _ = OpenNote(path);
            return;
        }
        InsertInNotes($"{hit["words"]!.GetValue<string>()} ([[{hit["link"]!.GetValue<string>()}]])");
    }

    /// Put `words` where the cursor is in the notes.
    private void InsertInNotes(string words)
    {
        var at = notes.SelectionStart;
        notes.Text = notes.Text.Insert(at, words);
        notes.SelectionStart = at + words.Length;
        notes.Focus(FocusState.Programmatic);
        PushNotes();
    }

    /// The questions from a meeting, when it is over.  Nothing is added to
    /// the folder of questions and answers without a click.
    private async Task Questions(string path)
    {
        var list = new StackPanel { Spacing = 24, Width = 520, Padding = new Thickness(0, 0, 16, 0) };
        foreach (var q in savedAsked) list.Children.Add(AskedRow(path, q!));

        var own = new StackPanel { Spacing = 8 };
        own.Children.Add(new TextBlock { Text = "Add a question of your own", FontWeight = FontWeights.SemiBold });
        var question = new TextBox { PlaceholderText = "Question" };
        var answer = AnswerBox("");
        var add = new Button { Content = "Add", IsEnabled = false };
        question.TextChanged += (_, _) => add.IsEnabled = !string.IsNullOrWhiteSpace(question.Text);
        add.Click += (_, _) => core.Send("add_question", new JsonObject { ["path"] = path, ["name"] = question.Text, ["text"] = answer.Text }, r =>
        {
            if (r["ok"]?.GetValue<bool>() == true) { question.Text = ""; answer.Text = ""; }
        });
        own.Children.Add(question); own.Children.Add(answer); own.Children.Add(add);
        list.Children.Add(own);

        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Questions from this meeting", CloseButtonText = "Done",
            Content = new ScrollViewer { Content = list, MaxHeight = 480 } };
        try { await dialog.Raised().ShowAsync(); } catch (Exception) { return; }
        // What was added shows as such the next time.
        core.Send("questions", new JsonObject { ["path"] = path }, r => savedAsked = r["result"]?["questions"]?.AsArray() ?? savedAsked);
    }

    private static TextBox AnswerBox(string text) => new() { Text = text, PlaceholderText = "Answer", AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MinHeight = 60, MaxHeight = 180 };

    private FrameworkElement AskedRow(string path, JsonNode asked)
    {
        string Str(string key) => asked[key]?.GetValue<string>() ?? "";
        string have = Str("have"), said = Str("said"), by = Str("by") == "Me" ? $"You asked at {Clock(Str("at"))}." : $"{Str("by")} asked at {Clock(Str("at"))}.";
        var row = new StackPanel { Spacing = 8 };
        row.Children.Add(new TextBlock { Text = Str("question"), FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap });
        string about;
        if (have == "answer") about = $"{by} Already in your questions and answers.";
        else if (said.Length > 0) about = $"{by} {Str("said_by")} answered:";
        else if (have == "open") about = $"{by} Nobody answered, so it's in your folder, waiting for an answer.";
        else about = $"{by} Nobody answered.";
        row.Children.Add(new TextBlock { Text = about, FontSize = 14, Opacity = 0.7, TextWrapping = TextWrapping.Wrap });
        if (have == "answer") { row.Children.Add(new Button { Content = "Open" }.OnClick(() => _ = OpenNote(Str("entry")))); return row; }

        var answer = AnswerBox(said);
        var add = new Button();
        // Without an answer it can still be added, once, to be answered later.
        void Name()
        {
            var empty = string.IsNullOrWhiteSpace(answer.Text);
            add.Content = empty && have == "nothing" ? "Add without an answer" : "Add";
            add.IsEnabled = !(empty && have == "open");
        }
        Name();
        answer.TextChanged += (_, _) => Name();
        add.Click += (_, _) => core.Send("add_question", new JsonObject { ["path"] = path, ["name"] = Str("question"), ["text"] = answer.Text }, r =>
        {
            if (r["ok"]?.GetValue<bool>() != true) return;
            answer.IsReadOnly = true; add.Content = "Added"; add.IsEnabled = false;
        });
        row.Children.Add(answer); row.Children.Add(add);
        return row;
    }

    private async Task RenameSpeaker(string path)
    {
        var names = savedSpeakers;
        if (names.Count == 0) { await Tell("This meeting has no transcript"); return; }
        var who = new ComboBox { ItemsSource = names, SelectedIndex = 0, HorizontalAlignment = HorizontalAlignment.Stretch };
        // Something the chosen voice said, to know whose it is, where it has no name yet: as the question in the title bar shows it.
        var spoke = new TextBlock { FontSize = 14, FontStyle = FontStyle.Italic, Opacity = 0.7, TextWrapping = TextWrapping.Wrap };
        void Spoke()
        {
            var words = who.SelectedIndex < 0 ? null : savedUnnamed.FirstOrDefault(voice => voice?["label"]?.GetValue<string>() == names[who.SelectedIndex])?["said"]?.GetValue<string>();
            spoke.Text = words is null ? "" : $"“{words}”";
            spoke.Visibility = words is null ? Visibility.Collapsed : Visibility.Visible;
        }
        who.SelectionChanged += (_, _) => Spoke();
        Spoke();
        var name = new TextBox { PlaceholderText = "Their name" };
        var panel = new StackPanel { Spacing = 8, Width = 320 };
        panel.Children.Add(who); panel.Children.Add(spoke); panel.Children.Add(name);
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Rename a speaker", Content = panel, PrimaryButtonText = "Rename", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary };
        ContentDialogResult result;
        try { result = await dialog.Raised().ShowAsync(); } catch (Exception) { return; }
        if (result != ContentDialogResult.Primary || string.IsNullOrWhiteSpace(name.Text)) return;
        NameSpeaker(path, names[who.SelectedIndex], name.Text.Trim());
    }

    /// Give a voice in a saved meeting a name.  Where somebody else in the meeting has that name already the core changes
    /// nothing and says what to ask; after a yes the same is sent again, as sure.  What was done is said in passing.
    /// An error, as while the notes are being written, has been told already, like any other.
    private void NameSpeaker(string path, string old, string name, bool sure = false)
    {
        var asked = new JsonObject { ["path"] = path, ["old"] = old, ["name"] = name };
        if (sure) asked["sure"] = true;
        core.Send("rename_speaker", asked, reply =>
        {
            if (reply["ok"]?.GetValue<bool>() == false) return;
            if (reply["result"]?["ask"] is { } ask) { _ = AskName(path, old, name, ask); return; }
            if (reply["result"]?["tell"]?.GetValue<string>() is { Length: > 0 } told) Pass(told);
            OpenSaved(path);
        });
    }

    /// The question before two voices become one person, in the core's words: it cannot be undone, so Cancel is what Enter chooses.
    private async Task AskName(string path, string old, string name, JsonNode ask)
    {
        if (Root.XamlRoot is null) return;
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = ask["title"]?.GetValue<string>() ?? "",
            Content = new TextBlock { Text = ask["text"]?.GetValue<string>() ?? "", TextWrapping = TextWrapping.Wrap, MaxWidth = 360, HorizontalAlignment = HorizontalAlignment.Left },
            PrimaryButtonText = ask["yes"]?.GetValue<string>() ?? "Yes", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Close };
        ContentDialogResult chosen;
        try { chosen = await dialog.Raised().ShowAsync(); } catch (Exception) { return; }
        if (chosen == ContentDialogResult.Primary) NameSpeaker(path, old, name, sure: true);
    }

    /// Put a name or a word that was heard wrongly right, in this meeting and in later ones.
    private async Task PutWordRight(string path, string old = "", string better = "")
    {
        var heard = new TextBox { PlaceholderText = "What Elg heard" };
        var right = new TextBox { PlaceholderText = "What it should be" };
        var said = new TextBlock { FontSize = 14, Opacity = 0.7, TextWrapping = TextWrapping.Wrap };
        var later = new CheckBox { Content = "Do this in later meetings too", IsChecked = true };
        var panel = new StackPanel { Spacing = 8, Width = 320 };
        foreach (var c in new FrameworkElement[] { heard, right, said, later }) panel.Children.Add(c);
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Correct a word", Content = panel, PrimaryButtonText = "Correct it", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary, IsPrimaryButtonEnabled = false };
        void Count()
        {
            var (was, now) = (heard.Text, right.Text);
            dialog.IsPrimaryButtonEnabled = false;
            if (string.IsNullOrWhiteSpace(was)) { said.Text = ""; return; }
            core.Send("word_times", new JsonObject { ["path"] = path, ["old"] = was, ["name"] = now }, r =>
            {
                // An answer to what was typed before is no answer to what is typed now.
                if (was != heard.Text || now != right.Text) return;
                var n = r["result"]?["times"]?.GetValue<int>() ?? 0;
                said.Text = n == 0 ? "Elg didn't hear or write that in this meeting." : n == 1 ? "In one place in this meeting." : $"In {n} places in this meeting.";
                dialog.IsPrimaryButtonEnabled = n > 0 && !string.IsNullOrWhiteSpace(now);
            });
        }
        heard.TextChanged += (_, _) => Count();
        right.TextChanged += (_, _) => Count();
        // Filled in once it is open, as when somebody types.
        dialog.Opened += (_, _) => (heard.Text, right.Text) = (old, better);
        ContentDialogResult result;
        try { result = await dialog.Raised().ShowAsync(); } catch (Exception) { return; }
        if (result != ContentDialogResult.Primary) return;
        core.Send("put_right", new JsonObject { ["path"] = path, ["old"] = heard.Text, ["name"] = right.Text, ["all"] = later.IsChecked == true }, _ => OpenSaved(path));
    }

    private async Task Download(string path)
    {
        var picker = new Windows.Storage.Pickers.FileSavePicker { SuggestedFileName = Path.GetFileNameWithoutExtension(path) };
        picker.FileTypeChoices.Add("Markdown", new List<string> { ".md" });
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        var file = await picker.PickSaveFileAsync();
        if (file is null) return;
        try { File.Copy(path, file.Path, overwrite: true); } catch (IOException e) { await Tell("The copy wasn't saved. (" + e.Message + ")"); }
    }

    // ---------- the lookup key, from any app ----------
    // Ctrl+Shift+Space brings Elg forward with the vault window open.
    private delegate IntPtr SubclassProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam, UIntPtr id, UIntPtr data);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool RegisterHotKey(IntPtr hWnd, int id, uint modifiers, uint key);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hWnd);
    [System.Runtime.InteropServices.DllImport("kernel32.dll")] private static extern uint SetThreadExecutionState(uint flags);
    private bool awake;
    /// The PC is asked not to go to sleep by itself while Elg listens, and after Stop until the transcript has
    /// caught up.  Always asked from the window's own thread: Windows keeps the wish by thread.
    private void StayAwake(bool wanted)
    {
        if (wanted == awake) return;
        awake = wanted;
        SetThreadExecutionState(wanted ? 0x80000001u : 0x80000000u);   // ES_CONTINUOUS, and ES_SYSTEM_REQUIRED while it is wanted
    }
    [System.Runtime.InteropServices.DllImport("comctl32.dll")] private static extern bool SetWindowSubclass(IntPtr hWnd, SubclassProc proc, UIntPtr id, UIntPtr data);
    [System.Runtime.InteropServices.DllImport("comctl32.dll")] private static extern IntPtr DefSubclassProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    private SubclassProc? keyHook;   // kept so it is not collected while Windows still calls it

    private void RegisterGlobalKey()
    {
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        keyHook = (h, msg, w, l, _, _) =>
        {
            if (msg == 0x0312 /* WM_HOTKEY */) { SetForegroundWindow(h); Activate(); _ = Lookup(load: false); return IntPtr.Zero; }
            return DefSubclassProc(h, msg, w, l);
        };
        SetWindowSubclass(hwnd, keyHook, UIntPtr.Zero, UIntPtr.Zero);
        RegisterHotKey(hwnd, 1, 0x0002 | 0x0004 | 0x4000 /* Ctrl + Shift, no repeat */, 0x20 /* Space */);
    }

    // ---------- settings ----------
    private static string? ReadConfig(string key)
    {
        try { return JsonNode.Parse(File.ReadAllText(ConfigPath))?[key]?.GetValue<string>(); } catch (Exception) { return null; }
    }
    private static void WriteConfig(string key, string value)
    {
        JsonObject o;
        try { o = JsonNode.Parse(File.ReadAllText(ConfigPath))?.AsObject() ?? new JsonObject(); } catch (Exception) { o = new JsonObject(); }
        o[key] = value;
        Directory.CreateDirectory(Path.GetDirectoryName(ConfigPath)!);
        File.WriteAllText(ConfigPath, o.ToJsonString());
    }
}

internal static class ButtonExtensions
{
    /// What a screen reader calls it, where it would not say what is seen.
    public static T Named<T>(this T control, string name) where T : DependencyObject
    {
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(control, name);
        return control;
    }
    public static T OnClick<T>(this T button, Action run) where T : Microsoft.UI.Xaml.Controls.Primitives.ButtonBase
    {
        button.Click += (_, _) => run();
        return button;
    }
}
