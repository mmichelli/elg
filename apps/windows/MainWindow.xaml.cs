using System.Text.Json.Nodes;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using Windows.UI.Text;

namespace NoteTaker;

/// One window: a list of meetings that stays closed until asked for, and
/// the notepad, summary or saved meeting beside it.
public sealed partial class MainWindow : Window
{
    private readonly Core core;
    private readonly SplitView split = new() { DisplayMode = SplitViewDisplayMode.Inline, IsPaneOpen = false, OpenPaneLength = 260 };
    private readonly StackPanel meetings = new() { Spacing = 2 };
    private readonly TextBlock vaultLabel = new() { TextWrapping = TextWrapping.Wrap, Opacity = 0.7, FontSize = 12 };
    private readonly StackPanel people = new() { Orientation = Orientation.Horizontal, Spacing = 6 };
    private readonly ScrollViewer peopleScroll = new() { HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled, HorizontalScrollMode = ScrollMode.Auto };
    private string peopleKey = "\u0000";
    private readonly TextBox title = new() { BorderThickness = new Thickness(0), FontWeight = FontWeights.SemiBold, FontSize = 16, MinWidth = 240, PlaceholderText = "Meeting title" };
    private readonly TextBlock status = new() { VerticalAlignment = VerticalAlignment.Center };
    private readonly ContentPresenter body = new() { HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch };
    private readonly ContentPresenter footer = new() { HorizontalContentAlignment = HorizontalAlignment.Stretch };
    private readonly TextBox notes = Editor();
    private readonly TextBox savedText = Editor();
    private readonly TextBlock loadedFrom = new() { FontSize = 12, TextWrapping = TextWrapping.Wrap };
    private readonly DispatcherTimer clock = new() { Interval = TimeSpan.FromSeconds(1) };

    private string screen = "meeting";      // meeting | summary | saved
    private string? savedPath;
    private string shownScreen = "";
    private int countdown;
    private bool loading;
    private static string ConfigPath => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NoteTaker", "config.json");

    private static TextBox Editor() => new()
    {
        AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, FontSize = 15, BorderThickness = new Thickness(0),
        VerticalAlignment = VerticalAlignment.Stretch, IsSpellCheckEnabled = false,
    };

    public MainWindow()
    {
        InitializeComponent();
        SystemBackdrop = new MicaBackdrop();
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1200, 820));
        core = new Core(DispatcherQueue);
        core.Changed += Render;
        core.Failed += message => _ = Tell(message);
        Closed += (_, _) => { if (core.Phase != "none" && core.Phase != "idle") core.Send("set_notes", new JsonObject { ["text"] = notes.Text }); core.Close(); };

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
        paneFoot.Children.Add(new HyperlinkButton { Content = "Change vault…", Padding = new Thickness(0) }.OnClick(ChooseVault));
        Grid.SetRow(paneFoot, 2); pane.Children.Add(paneFoot);
        split.Pane = pane;

        // --- header ---
        var header = new Grid { Padding = new Thickness(16, 10, 16, 10), ColumnSpacing = 12 };
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        header.ColumnDefinitions.Add(new ColumnDefinition());
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var toggle = new Button { Content = new SymbolIcon(Symbol.GlobalNavigationButton) }.OnClick(() => split.IsPaneOpen = !split.IsPaneOpen);
        ToolTipService.SetToolTip(toggle, "Show or hide meetings");
        header.Children.Add(toggle);
        Grid.SetColumn(title, 1); title.HorizontalAlignment = HorizontalAlignment.Left; header.Children.Add(title);
        Grid.SetColumn(status, 2); header.Children.Add(status);
        title.LostFocus += (_, _) => { if (IsOpen && title.Text != core.Text("title")) core.Send("set_title", new JsonObject { ["title"] = title.Text }); };
        title.KeyDown += (_, e) => { if (e.Key == VirtualKey.Enter) notes.Focus(FocusState.Programmatic); };

        var main = new Grid();
        main.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        main.RowDefinitions.Add(new RowDefinition());
        main.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        main.Children.Add(header);
        Grid.SetRow(body, 1); main.Children.Add(body);
        Grid.SetRow(footer, 2); main.Children.Add(footer);
        split.Content = main;
        Root.Children.Add(split);

        notes.TextChanged += (_, _) => { if (!loading && IsOpen) core.Send("set_notes", new JsonObject { ["text"] = notes.Text }); };
        savedText.TextChanged += (_, _) => { if (!loading && savedPath is not null) core.Send("write_saved", new JsonObject { ["path"] = savedPath, ["text"] = savedText.Text }); };

        // Shortcuts work wherever the focus is.
        Accelerator(VirtualKey.N, VirtualKeyModifiers.Control, NewMeeting);
        Accelerator(VirtualKey.M, VirtualKeyModifiers.Control, ShowSummary);
        Accelerator(VirtualKey.L, VirtualKeyModifiers.Control, () => _ = Lookup(load: true));
        Accelerator(VirtualKey.Space, VirtualKeyModifiers.Control | VirtualKeyModifiers.Shift, () => _ = Lookup(load: false));
        Accelerator(VirtualKey.S, VirtualKeyModifiers.Control | VirtualKeyModifiers.Shift, Stop);
        // Ctrl+1..9: the person at that place in the row is the one talking.
        for (var n = 0; n < 9; n++)
        {
            var at = n;
            Accelerator(VirtualKey.Number1 + n, VirtualKeyModifiers.Control, () =>
            {
                var list = core.State["people"]?.AsArray();
                if (screen == "meeting" && list is not null && at < list.Count) core.Send("name_speaking", new JsonObject { ["name"] = list[at]!.GetValue<string>() });
            });
        }
        Accelerator(VirtualKey.Escape, VirtualKeyModifiers.None, () => { if (screen == "summary") { screen = "meeting"; Render(); } });
        Root.KeyDown += (_, e) =>
        {
            var ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
            if (e.Key == VirtualKey.Z && ctrl && core.Phase == "stopped") { Resume(); e.Handled = true; }
        };

        clock.Tick += (_, _) =>
        {
            if (core.Phase == "recording") core.Send("state");
            if (core.Phase == "stopped" && countdown > 0)
            {
                countdown--; if (countdown == 0) Save(); else Render();
            }
        };
        clock.Start();
        RegisterGlobalKey();

        if (!core.Running) { _ = Tell("The app's core (notetaker-service.exe) could not be started."); }
        var vault = Environment.GetEnvironmentVariable("NOTETAKER_VAULT") ?? ReadConfig("vault");
        if (!string.IsNullOrEmpty(vault) && Directory.Exists(vault)) OpenVault(vault);
        Render();
    }

    private bool IsOpen => core.Phase is "recording" or "stopped";

    private void Accelerator(VirtualKey key, VirtualKeyModifiers mods, Action run)
    {
        var a = new KeyboardAccelerator { Key = key, Modifiers = mods };
        a.Invoked += (_, e) => { run(); e.Handled = true; };
        Root.KeyboardAccelerators.Add(a);
    }

    // ---------- actions ----------
    private void OpenVault(string vault)
    {
        var data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NoteTaker", "data");
        var engine = Environment.GetEnvironmentVariable("NOTETAKER_ENGINE") ?? ReadConfig("engine") ?? "";
        core.Send("open", new JsonObject { ["data_dir"] = data, ["vault"] = vault, ["engine"] = engine }, reply =>
        {
            if (reply["ok"]?.GetValue<bool>() != true) return;
            WriteConfig("vault", vault);
            if (core.Phase == "stopped") countdown = 5;   // a meeting cut off by a crash is saved like any other
        });
    }

    private async void ChooseVault()
    {
        var picker = new Windows.Storage.Pickers.FolderPicker();
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        var folder = await picker.PickSingleFolderAsync();
        if (folder is not null) OpenVault(folder.Path);
    }

    private void NewMeeting()
    {
        if (core.Phase == "none") { ChooseVault(); return; }
        screen = "meeting"; savedPath = null;
        if (IsOpen) { Render(); return; }
        core.Send("start", new JsonObject { ["title"] = "Untitled meeting" }, _ => { title.Focus(FocusState.Programmatic); title.SelectAll(); });
    }
    private void Stop()
    {
        if (core.Phase != "recording") return;
        core.Send("set_notes", new JsonObject { ["text"] = notes.Text });
        core.Send("stop", null, _ => { countdown = 5; Render(); });
    }
    private void Resume() { countdown = 0; core.Send("resume"); }
    private void Save()
    {
        if (core.Phase != "stopped") return;
        countdown = 0;
        core.Send("set_notes", new JsonObject { ["text"] = notes.Text });
        core.Send("save", null, reply => { if (reply["result"]?["saved"]?.GetValue<string>() is { } p) OpenSaved(p); });
    }
    private void ShowSummary()
    {
        if (!IsOpen) return;
        screen = "summary";
        core.Send("summarize");
    }
    private void OpenSaved(string path)
    {
        core.Send("read_saved", new JsonObject { ["path"] = path }, reply =>
        {
            loading = true; savedText.Text = reply["result"]?["text"]?.GetValue<string>() ?? ""; loading = false;
            savedPath = path; screen = "saved"; shownScreen = ""; Render();
        });
    }

    // ---------- drawing ----------
    private static TextBlock Heading(string text) => new() { Text = text, FontWeight = FontWeights.SemiBold, Opacity = 0.7, FontSize = 13 };

    /// A button that shows its shortcut, so the keys can be learned by looking.
    private static Button KeyButton(string label, string keys, Action run, bool accent = false)
    {
        // The shortcut shows when the pointer rests on the button.
        var b = new Button { Content = label, MinHeight = 36, CornerRadius = new CornerRadius(18), Padding = new Thickness(16, 6, 16, 7) }.OnClick(run);
        if (keys.Length > 0) ToolTipService.SetToolTip(b, keys);
        if (accent) b.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
        return b;
    }

    private static FrameworkElement Column(FrameworkElement child, double width) =>
        new Grid { MaxWidth = width, Padding = new Thickness(20, 20, 20, 0), Children = { child } };

    private void Render()
    {
        var phase = core.Phase;
        var view = phase == "none" ? "novault" : screen == "saved" && savedPath is not null ? "saved" : !IsOpen ? "home" : screen;

        // header
        title.Visibility = view is "meeting" or "summary" or "saved" ? Visibility.Visible : Visibility.Collapsed;
        title.IsReadOnly = view != "meeting";
        var wanted = view == "saved" ? Path.GetFileNameWithoutExtension(savedPath) ?? "" : core.Text("title");
        if (title.FocusState == FocusState.Unfocused && title.Text != wanted) title.Text = wanted;
        status.Foreground = (Brush)Application.Current.Resources[phase == "recording" ? "SystemFillColorCriticalBrush" : "TextFillColorSecondaryBrush"];
        status.Text = view is not ("meeting" or "summary") ? "" : phase == "recording"
            ? $"● Recording {core.Text("elapsed")}" + (core.State["has_engine"]?.GetValue<bool>() == true ? "" : " · notes only (speech models not installed)")
            : $"Stopped at {core.Text("elapsed")}";

        // pane
        meetings.Children.Clear();
        if (IsOpen) meetings.Children.Add(MeetingRow(core.Text("title"), phase == "recording" ? "Recording now" : "Stopped, not saved yet", () => { screen = "meeting"; savedPath = null; Render(); }));
        foreach (var m in core.State["library"]?.AsArray() ?? new JsonArray())
        {
            var path = m!["path"]!.GetValue<string>();
            meetings.Children.Add(MeetingRow(m["title"]!.GetValue<string>(), m["date"]!.GetValue<string>(), () => OpenSaved(path)));
        }
        vaultLabel.Text = "Vault: " + (core.State["vault"]?.GetValue<string>() ?? "not chosen");

        // notes arriving from the core (a loaded note, or a restart)
        var coreNotes = core.Text("notes").Replace("\n", "\r");
        if (IsOpen && notes.Text.Replace("\r\n", "\r") != coreNotes && notes.FocusState == FocusState.Unfocused) { loading = true; notes.Text = coreNotes; loading = false; }
        var from = string.Join(", ", (core.State["loaded_from"]?.AsArray() ?? new JsonArray()).Select(x => x!.GetValue<string>()));
        loadedFrom.Text = from.Length == 0 ? "" : $"Started from {from} (a copy; the original is not changed)";
        loadedFrom.Visibility = from.Length == 0 ? Visibility.Collapsed : Visibility.Visible;

        if (view == "summary") { body.Content = SummaryPage(); }
        else if (view != shownScreen)
        {
            body.Content = view switch
            {
                "novault" => Welcome("Choose your Obsidian vault folder to begin.", new Button { Content = "Choose vault folder…", Style = (Style)Application.Current.Resources["AccentButtonStyle"] }.OnClick(ChooseVault)),
                "home" => Welcome("Notes and transcript stay on this PC and are saved to your vault as Markdown.", KeyButton("New meeting", "Ctrl N", NewMeeting, accent: true)),
                "saved" => SavedPage(),
                _ => MeetingPage(),
            };
        }
        shownScreen = view;

        if (view != "meeting") footer.Content = null;
        else
        {
            FillPeople();
            footer.Content = phase == "stopped" ? StoppedBar() : RecordingBar();
        }
    }

    private static FrameworkElement Welcome(string text, Button action)
    {
        var p = new StackPanel { Spacing = 14, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        p.Children.Add(new TextBlock { Text = "No meeting open", FontSize = 24, FontWeight = FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Center });
        p.Children.Add(new TextBlock { Text = text, Opacity = 0.75, TextWrapping = TextWrapping.Wrap, HorizontalAlignment = HorizontalAlignment.Center });
        action.HorizontalAlignment = HorizontalAlignment.Center;
        p.Children.Add(action);
        return p;
    }

    private static Button MeetingRow(string name, string sub, Action open)
    {
        var p = new StackPanel();
        p.Children.Add(new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis });
        p.Children.Add(new TextBlock { Text = sub, FontSize = 12, Opacity = 0.7 });
        return new Button { Content = p, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left,
            Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), BorderThickness = new Thickness(0) }.OnClick(open);
    }

    private FrameworkElement MeetingPage()
    {
        var g = new Grid { RowSpacing = 8 };
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition());
        var top = new Grid();
        top.ColumnDefinitions.Add(new ColumnDefinition());
        top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Detach(peopleScroll); top.Children.Add(peopleScroll);
        var load = Pill("Start from a note", () => _ = Lookup(load: true));
        ToolTipService.SetToolTip(load, "Copy a note from your vault into these notes (Ctrl L)");
        Grid.SetColumn(load, 1); top.Children.Add(load);
        g.Children.Add(top);
        Detach(loadedFrom); Grid.SetRow(loadedFrom, 1); g.Children.Add(loadedFrom);
        Detach(notes); Grid.SetRow(notes, 2); g.Children.Add(notes);
        return Column(g, 760);
    }

    private static void Detach(FrameworkElement e) { if (e.Parent is Panel p) p.Children.Remove(e); }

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
        var key = string.Join("\n", names) + "|" + speaking?.ToJsonString();
        if (key == peopleKey) return;
        peopleKey = key;
        peopleScroll.Content ??= people;
        people.Children.Clear();
        var lit = speaking?["name"]?.GetValue<string>() ?? "";
        var now = speaking?["now"]?.GetValue<bool>() ?? false;
        var accent = (Brush)Application.Current.Resources["AccentFillColorDefaultBrush"];
        for (var i = 0; i < names.Count; i++)
        {
            var name = names[i];
            var b = Pill(name, () => core.Send("name_speaking", new JsonObject { ["name"] = name }));
            ToolTipService.SetToolTip(b, i < 9 ? $"Click while they talk (Ctrl {i + 1}). Right-click to remove." : "Click while they talk. Right-click to remove.");
            if (name == lit && now) { b.Background = accent; b.Foreground = (Brush)Application.Current.Resources["TextOnAccentFillColorPrimaryBrush"]; }
            else if (name == lit) { b.BorderBrush = accent; b.BorderThickness = new Thickness(1.5); }
            var remove = new MenuFlyoutItem { Text = $"Remove {name}" };
            remove.Click += (_, _) => core.Send("remove_person", new JsonObject { ["name"] = name });
            b.ContextFlyout = new MenuFlyout { Items = { remove } };
            people.Children.Add(b);
        }
        if (speaking is not null && lit.Length == 0)
            people.Children.Add(new TextBlock { Text = now ? "New voice talking – who?" : "New voice – who was it?", FontWeight = FontWeights.SemiBold, Foreground = accent, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(6, 0, 6, 0) });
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
        ToolTipService.SetToolTip(add, "Add the people in this meeting");
        people.Children.Add(add);
    }

    private static Button Pill(string text, Action run) =>
        new Button { Content = text, CornerRadius = new CornerRadius(16), Padding = new Thickness(12, 4, 12, 5), BorderThickness = new Thickness(0) }.OnClick(run);

    // The controls: one small rounded bar, centred under the notes.
    private FrameworkElement FloatBar(params UIElement[] items)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
        foreach (var item in items) row.Children.Add(item);
        return new Border
        {
            Child = row, CornerRadius = new CornerRadius(24), Padding = new Thickness(6), Margin = new Thickness(0, 6, 0, 18), HorizontalAlignment = HorizontalAlignment.Center,
            Background = (Brush)Application.Current.Resources["CardBackgroundFillColorDefaultBrush"],
            BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"], BorderThickness = new Thickness(1),
        };
    }

    private static Button Plain(string text, string tip, Action run, bool accent = false)
    {
        var b = new Button { Content = text, CornerRadius = new CornerRadius(18), Padding = new Thickness(16, 6, 16, 7), BorderThickness = new Thickness(0) }.OnClick(run);
        if (accent) b.Style = (Style)Application.Current.Resources["AccentButtonStyle"]; else b.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        if (tip.Length > 0) ToolTipService.SetToolTip(b, tip);
        return b;
    }

    private FrameworkElement RecordingBar()
    {
        var stop = Plain("Stop", "Stop recording (Ctrl Shift S)", Stop);
        stop.Foreground = (Brush)Application.Current.Resources["SystemFillColorCriticalBrush"];
        return FloatBar(
            Plain("Look up", "Find something in your vault (Ctrl Shift Space)", () => _ = Lookup(load: false)),
            Plain("Summary", "Summary so far (Ctrl M)", ShowSummary),
            stop);
    }

    private FrameworkElement StoppedBar() => FloatBar(
        new TextBlock { Text = countdown > 0 ? $"Stopped · saving in {countdown} s" : "Stopped · not saved yet", VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(14, 0, 8, 0) },
        Plain("Resume", "Keep recording (Ctrl Z)", Resume),
        Plain("Save now", "", Save, accent: true));

    private FrameworkElement SummaryPage()
    {
        var s = core.State["summary"];
        var p = new StackPanel { Spacing = 8 };
        var upto = s?["upto"]?.GetValue<int>() ?? 0;
        var until = s?["until"]?.GetValue<string>() ?? "";
        p.Children.Add(new TextBlock { TextWrapping = TextWrapping.Wrap, Text = upto == 0 ? "Nothing has been transcribed yet."
            : $"Covers what was said up to {until}. Every line is kept unless you drop it; dropped lines are left out of the saved note." });
        var markdown = new System.Text.StringBuilder();
        foreach (var (key, name) in new[] { ("decisions", "Decisions"), ("actions", "Action items"), ("questions", "Open questions") })
        {
            var lines = s?[key]?.AsArray() ?? new JsonArray();
            if (lines.Count == 0) continue;
            var kept = lines.Where(l => l!["keep"]!.GetValue<bool>()).ToList();
            var h = Heading($"{name} ({kept.Count})"); h.Margin = new Thickness(0, 14, 0, 0);
            p.Children.Add(h);
            if (kept.Count > 0) markdown.Append($"## {name}\n\n");
            foreach (var l in lines)
            {
                var keep = l!["keep"]!.GetValue<bool>();
                var index = l["index"]!.GetValue<int>();
                var text = l["text"]!.GetValue<string>();
                if (keep) markdown.Append($"- {text} ({l["speaker"]!.GetValue<string>()}, {l["at"]!.GetValue<string>()})\n");
                var row = new Grid { ColumnSpacing = 14, Padding = new Thickness(0, 8, 0, 0), BorderThickness = new Thickness(0, 1, 0, 0),
                    BorderBrush = (Brush)Application.Current.Resources["DividerStrokeColorDefaultBrush"] };
                row.ColumnDefinitions.Add(new ColumnDefinition());
                for (var i = 0; i < 3; i++) row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                var t = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center, Opacity = keep ? 1 : 0.6,
                    TextDecorations = keep ? TextDecorations.None : TextDecorations.Strikethrough };
                var who = new TextBlock { Text = l["speaker"]!.GetValue<string>(), FontWeight = FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center };
                var at = new TextBlock { Text = l["at"]!.GetValue<string>(), FontSize = 12, VerticalAlignment = VerticalAlignment.Center };
                var drop = new Button { Content = keep ? "Drop" : "Restore", MinWidth = 84 }.OnClick(() => core.Send("toggle_keep", new JsonObject { ["index"] = index }));
                Grid.SetColumn(who, 1); Grid.SetColumn(at, 2); Grid.SetColumn(drop, 3);
                row.Children.Add(t); row.Children.Add(who); row.Children.Add(at); row.Children.Add(drop);
                p.Children.Add(row);
            }
            if (kept.Count > 0) markdown.Append('\n');
        }
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Margin = new Thickness(0, 16, 0, 24) };
        buttons.Children.Add(new Button { Content = "Back to notes" }.OnClick(() => { screen = "meeting"; Render(); }));
        var md = markdown.ToString();
        buttons.Children.Add(new Button { Content = "Copy as Markdown" }.OnClick(() =>
        {
            var data = new Windows.ApplicationModel.DataTransfer.DataPackage(); data.SetText(md);
            Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(data);
        }));
        buttons.Children.Add(new Button { Content = $"Add what was said since {until}", IsEnabled = s?["more"]?.GetValue<bool>() == true }.OnClick(() => core.Send("summarize")));
        p.Children.Add(buttons);
        return new ScrollViewer { Content = Column(p, 900) };
    }

    private FrameworkElement SavedPage()
    {
        var g = new Grid { RowSpacing = 8 };
        g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        g.RowDefinitions.Add(new RowDefinition());
        var top = new Grid { ColumnSpacing = 10 };
        top.ColumnDefinitions.Add(new ColumnDefinition());
        for (var i = 0; i < 4; i++) top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var path = savedPath!;
        top.Children.Add(new TextBlock { Text = "Saved to " + Path.GetFileName(path), FontSize = 12, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
        var buttons = new Button[]
        {
            new Button { Content = "Rename a speaker…" }.OnClick(() => _ = RenameSpeaker(path)),
            new Button { Content = "Open in Obsidian" }.OnClick(() => _ = Launcher.LaunchUriAsync(new Uri("obsidian://open?path=" + Uri.EscapeDataString(path)))),
            new Button { Content = "Download .md" }.OnClick(() => _ = Download(path)),
            KeyButton("New meeting", "Ctrl N", NewMeeting, accent: true),
        };
        for (var i = 0; i < buttons.Length; i++) { Grid.SetColumn(buttons[i], i + 1); top.Children.Add(buttons[i]); }
        g.Children.Add(top);
        Detach(savedText); Grid.SetRow(savedText, 1); g.Children.Add(savedText);
        return Column(g, 900);
    }

    // ---------- dialogs ----------
    private async Task Tell(string message)
    {
        if (Root.XamlRoot is null) return;
        try { await new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Note Taker", Content = message, CloseButtonText = "OK" }.ShowAsync(); }
        catch (Exception) { /* another dialog is already open */ }
    }

    /// The vault window: answers from the local index as you type.
    private async Task Lookup(bool load)
    {
        if (core.Phase == "none" || Root.XamlRoot is null) return;
        if (load && !IsOpen) { await Tell("Start a meeting first."); return; }
        var box = new TextBox { PlaceholderText = load ? "Find a note to load" : "Search your vault" };
        var list = new ListView { Height = 300, SelectionMode = ListViewSelectionMode.Single };
        var count = new TextBlock { FontSize = 12, Opacity = 0.7 };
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
                head.Children.Add(new TextBlock { Text = h["folder"]!.GetValue<string>(), FontSize = 12, Opacity = 0.7, VerticalAlignment = VerticalAlignment.Center });
                row.Children.Add(head);
                row.Children.Add(new TextBlock { Text = h["excerpt"]!.GetValue<string>(), TextWrapping = TextWrapping.Wrap, MaxLines = 3 });
                list.Items.Add(row);
            }
            if (hits.Count > 0) list.SelectedIndex = 0;
            count.Text = $"{hits.Count} note{(hits.Count == 1 ? "" : "s")} · answered from the local index";
        });
        box.TextChanged += (_, _) => Search();
        var panel = new StackPanel { Spacing = 8, Width = 560 };
        panel.Children.Add(box); panel.Children.Add(count); panel.Children.Add(list);
        panel.Children.Add(new TextBlock { FontSize = 12, Text = load ? "↑ ↓ move    Enter copy the note into your notes    Esc close"
            : "↑ ↓ move    Enter insert the line at your cursor    Esc close" });
        var dialog = new ContentDialog
        {
            XamlRoot = Root.XamlRoot, Title = load ? "Load a note from your vault" : "Look up in vault", Content = panel,
            PrimaryButtonText = load ? "Load" : "Insert", SecondaryButtonText = load ? "" : "Open in Obsidian", CloseButtonText = "Close", DefaultButton = ContentDialogButton.Primary,
        };
        box.KeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Down && list.SelectedIndex < hits.Count - 1) { list.SelectedIndex++; e.Handled = true; }
            if (e.Key == VirtualKey.Up && list.SelectedIndex > 0) { list.SelectedIndex--; e.Handled = true; }
        };
        Search();
        ContentDialogResult result;
        try { result = await dialog.ShowAsync(); } catch (Exception) { return; }
        var i = list.SelectedIndex;
        if (i < 0 || i >= hits.Count) return;
        var hit = hits[i];
        if (result == ContentDialogResult.Secondary) { _ = Launcher.LaunchUriAsync(new Uri("obsidian://open?path=" + Uri.EscapeDataString(hit["path"]!.GetValue<string>()))); return; }
        if (result != ContentDialogResult.Primary) return;
        if (load) { core.Send("set_notes", new JsonObject { ["text"] = notes.Text }); core.Send("load_note", new JsonObject { ["path"] = hit["path"]!.GetValue<string>() }); return; }
        var line = $"{hit["excerpt"]!.GetValue<string>()} ([[{hit["title"]!.GetValue<string>()}]])";
        if (IsOpen && screen == "meeting") { var at = notes.SelectionStart; notes.Text = notes.Text.Insert(at, line); notes.SelectionStart = at + line.Length; notes.Focus(FocusState.Programmatic); }
    }

    private async Task RenameSpeaker(string path)
    {
        var names = new List<string>();
        foreach (var raw in savedText.Text.Split('\r', '\n'))
        {
            if (!raw.StartsWith("**")) continue;
            var end = raw.IndexOf("**", 2, StringComparison.Ordinal);
            if (end > 2 && raw[(end + 2)..].StartsWith(" (") && !names.Contains(raw[2..end])) names.Add(raw[2..end]);
        }
        if (names.Count == 0) { await Tell("This meeting has no transcript."); return; }
        var who = new ComboBox { ItemsSource = names, SelectedIndex = 0, HorizontalAlignment = HorizontalAlignment.Stretch };
        var name = new TextBox { PlaceholderText = "Their name" };
        var panel = new StackPanel { Spacing = 8, Width = 320 };
        panel.Children.Add(new TextBlock { Text = "Every line by this speaker in this meeting is renamed.", TextWrapping = TextWrapping.Wrap, FontSize = 12 });
        panel.Children.Add(who); panel.Children.Add(name);
        var dialog = new ContentDialog { XamlRoot = Root.XamlRoot, Title = "Rename a speaker", Content = panel, PrimaryButtonText = "Rename", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary };
        ContentDialogResult result;
        try { result = await dialog.ShowAsync(); } catch (Exception) { return; }
        if (result != ContentDialogResult.Primary || string.IsNullOrWhiteSpace(name.Text)) return;
        core.Send("rename_speaker", new JsonObject { ["path"] = path, ["old"] = names[who.SelectedIndex], ["name"] = name.Text.Trim() }, _ => OpenSaved(path));
    }

    private async Task Download(string path)
    {
        var picker = new Windows.Storage.Pickers.FileSavePicker { SuggestedFileName = Path.GetFileNameWithoutExtension(path) };
        picker.FileTypeChoices.Add("Markdown", new List<string> { ".md" });
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        var file = await picker.PickSaveFileAsync();
        if (file is null) return;
        try { File.Copy(path, file.Path, overwrite: true); } catch (IOException e) { await Tell("Could not save the copy: " + e.Message); }
    }

    // ---------- the lookup key, from any app ----------
    // Ctrl+Shift+Space brings Note Taker forward with the vault window open.
    private delegate IntPtr SubclassProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam, UIntPtr id, UIntPtr data);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool RegisterHotKey(IntPtr hWnd, int id, uint modifiers, uint key);
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hWnd);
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
    public static T OnClick<T>(this T button, Action run) where T : Microsoft.UI.Xaml.Controls.Primitives.ButtonBase
    {
        button.Click += (_, _) => run();
        return button;
    }
}
