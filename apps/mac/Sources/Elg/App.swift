import SwiftUI

enum Screen: Hashable { case meeting, summary, saved(String) }

@main
struct ElgApp: App {
    @StateObject private var core = Core()
    init() { ElgApp.moveFromOldName() }

    /// The app was called Note Taker before it was Elg: its folder and its
    /// settings move over, once.  Nothing under the new name is overwritten.
    static func moveFromOldName() {
        let fm = FileManager.default
        let support = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let old = support.appendingPathComponent("NoteTaker"), new = support.appendingPathComponent("Elg")
        if !fm.fileExists(atPath: new.path) && fm.fileExists(atPath: old.path) { try? fm.moveItem(at: old, to: new) }
        let d = UserDefaults.standard
        if d.object(forKey: "vault") == nil, let was = d.persistentDomain(forName: "com.github.mmichelli.NoteTaker") {
            for (key, value) in was { d.set(value, forKey: key) }
        }
    }
    var body: some Scene {
        WindowGroup("Elg") {
            ContentView().environmentObject(core).frame(minWidth: 560, minHeight: 420)
        }
        .defaultSize(width: 1100, height: 760)
        .commands { CommandGroup(replacing: .newItem) {} }
    }
}

struct ContentView: View {
    @EnvironmentObject var core: Core
    @State private var screen: Screen = .meeting
    @State private var columns: NavigationSplitViewVisibility = .detailOnly   // sidebar closed until asked for
    @State private var notes = ""
    // What the core was last told the notes are, and in which request.
    @State private var sentNotes = ""
    @State private var sentId = 0
    @State private var seenRev = 0
    // How many of the checker's suggestions the editor has shown, and the line the cursor is on.
    @State private var seenTicks = 0
    @State private var cursorLine: Int?
    @FocusState private var titleFocused: Bool
    @State private var title = ""
    @State private var lookup: LookupMode?
    @State private var countdown = 0
    @State private var showTranscript = false
    @State private var person: String?
    @State private var demo = 0
    @State private var settings = false
    @State private var clock = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    var phase: String { core.state.phase }
    var open: Bool { ["ready", "recording", "stopped"].contains(phase) }

    /// The window with its sheets.  Apart from `body`, so that each is quick to type-check.
    var framed: some View {
        NavigationSplitView(columnVisibility: $columns) {
            Sidebar(screen: $screen).navigationSplitViewColumnWidth(min: 200, ideal: 240)
        } detail: {
            detail
                .frame(maxWidth: .infinity, maxHeight: .infinity).background(Theme.ground.ignoresSafeArea())
                .toolbar {
                    ToolbarItem(placement: .principal) { titleView }
                    ToolbarItem(placement: .primaryAction) { status }
                    ToolbarItem(placement: .primaryAction) {
                        if open, screen == .meeting {
                            Button { lookup = .load } label: { Image(systemName: "doc.badge.plus") }
                                .keyboardShortcut("l").help("Start from a note in your vault (⌘L)")
                        }
                    }
                }
        }
        .sheet(item: $lookup) { mode in
            LookupView(mode: mode, typing: open && screen == .meeting, show: { screen = .saved($0) }) { text in notes += (notes.isEmpty || notes.hasSuffix("\n") ? "" : "\n") + text }
        }
        .sheet(isPresented: $settings) { SettingsView() }
        // Never a dialog over an open meeting: it would take the keyboard from the notes.
        .alert("Elg", isPresented: Binding(get: { core.message != nil && !open }, set: { if !$0 { core.message = nil } })) {
            Button("OK") { core.message = nil }
        } message: { Text(core.message ?? "") }
    }

    /// The window kept in step with the core's notes and title.
    var synced: some View {
        framed
        .onChange(of: core.state.notes ?? "") { _, _ in adopt() }
        .onChange(of: core.state.notes_from ?? 0) { _, _ in adopt() }
        .onChange(of: core.state.notes_rev ?? 0) { _, _ in adopt() }
        .onChange(of: core.state.title ?? "") { _, new in if new != title && !titleFocused { title = new } }
        // The title is sent when the cursor leaves it, not only on Return.
        .onChange(of: titleFocused) { _, focused in if !focused && open && title != (core.state.title ?? "") { core.send("set_title", ["title": title]) } }
    }

    var body: some View {
        synced
        .tint(Theme.fill)
        .onChange(of: phase) { old, new in
            // A stop can be undone for a few seconds; then the meeting is saved.
            // A meeting found again after a restart leaves time to press Resume: the call may still be going on.
            if new == "stopped" { countdown = old == "recording" ? 5 : 30 }
            if new == "recording" || new == "stopped" { if case .saved = screen { screen = .meeting } }
        }
        .onAppear {
            CallWatch.shared.start(core)
            GlobalHotKey.action = {
                NSApp.activate(ignoringOtherApps: true)
                if core.state.phase != "none" && lookup == nil { lookup = .lookup }
            }
            GlobalHotKey.register()
        }
        .onReceive(clock) { _ in
            // For screenshots in CI: ELG_SHOW=home|ready|meeting|transcript|summary|saved|questions walks to one screen.
            if phase != "none", let want = ProcessInfo.processInfo.environment["ELG_SHOW"] {
                demo += 1
                if demo == 1 {
                    if want == "saved", let m = core.state.library?.first { screen = .saved(m.path) }
                    if want == "questions", let m = core.state.library?.last { screen = .saved(m.path) }
                    if want == "settings" { settings = true }
                    if want == "ready" { start() }
                    if ["meeting", "transcript", "summary"].contains(want) { newMeeting(now: true) }
                }
                if demo == 2, ["meeting", "transcript", "summary"].contains(want) { core.send("add_people", ["name": "Anna, Tomas"]) }
                if demo == 5 {
                    if want == "summary" { core.send("summarize"); screen = .summary }
                    if want == "transcript" { showTranscript = true }
                }
            }
            if phase == "recording" { core.send("state") }
            if phase == "stopped" && countdown > 0 {
                countdown -= 1
                if countdown == 0 { save() }
            }
        }
    }

    @ViewBuilder var detail: some View {
        if phase == "none" {
            Home(person: $person, newMeeting: start, follow: follow, settings: { settings = true }) { screen = .saved($0) }
        } else if case .saved(let path) = screen {
            SavedView(path: path,
                      followUp: { core.send("follow_up", ["path": path]) { r in if r.ok == true { screen = .meeting } } },
                      showPerson: { person = $0; screen = .meeting }).id(path)
        } else if !open {
            Home(person: $person, newMeeting: start, follow: follow, settings: { settings = true }) { screen = .saved($0) }
        } else if screen == .summary {
            SummaryView(back: { screen = .meeting })
        } else {
            meeting
        }
    }

    var titleView: some View {
        // On the meeting screen the title is in the page itself.
        Text(open && screen != .meeting ? (core.state.title ?? "") : "").font(.headline)
    }

    var status: some View {
        Group {
            // A red dot while recording; the time is there on hover.  Only trouble takes words.
            if phase == "recording" {
                let recording = "Recording · \(core.state.elapsed ?? "")"
                HStack(spacing: 6) {
                    if core.state.has_engine != true { Text("Notes only: speech models not installed").font(.caption).foregroundStyle(.secondary) }
                    Image(systemName: "circle.fill").font(.system(size: 8)).foregroundStyle(.red).accessibilityLabel(recording)
                }.padding(6).contentShape(Rectangle()).help(recording)
            }
        }
    }

    // Title, people, notepad; one small floating bar for the controls.
    var meeting: some View {
        HStack(spacing: 0) {
            notesSide
            if showTranscript {
                Divider()
                TranscriptPanel().frame(width: 340)
            }
        }
    }

    var notesSide: some View {
        VStack(alignment: .leading, spacing: 10) {
            TextField("Meeting title", text: $title)
                .textFieldStyle(.plain).font(.system(size: 28, weight: .bold))
                .focused($titleFocused)
                .onSubmit { core.send("set_title", ["title": title]) }
            PeopleRow()
            if let from = core.state.loaded_from, !from.isEmpty {
                Text("Started from \(from.joined(separator: ", ")) (a copy; the original is not changed)").font(.caption).foregroundStyle(.secondary)
            }
            MarkdownEditor(text: $notes, onLine: { line in
                if line != cursorLine { cursorLine = line; core.send("set_line", ["line": line.map { $0 as Any } ?? NSNull()]) }
            })
                .overlay(alignment: .topLeading) {
                    if notes.isEmpty {
                        Text("Type your notes, or what you want settled.\n⌘Return turns a line into a checkbox. Elg notes when it may be settled. You tick it.")
                            .font(.system(size: 15)).foregroundStyle(.secondary).padding(.horizontal, 5).padding(.top, 6).allowsHitTesting(false)
                    }
                }
                .onChange(of: notes) { _, new in if new != sentNotes { push() } }
            // ⌘Return ticks or unticks the line the cursor is on, as the user's own.
            Button("") { if let line = cursorLine { push(); core.send("toggle_line", ["index": line]) } }
                .keyboardShortcut(.return, modifiers: .command).frame(width: 0, height: 0).opacity(0)
        }
        .frame(maxWidth: 720).padding(.horizontal, 24).padding(.top, 28)
        .frame(maxWidth: .infinity)
        // Anything the app has to say during a meeting floats over the lower edge:
        // the notes do not move and keep the keyboard.
        .overlay(alignment: .bottom) {
            VStack(spacing: 8) {
                CallEndedBanner { push(); core.send("stop") }
                if let message = core.message {
                    HStack(spacing: 10) {
                        Text(message).frame(maxWidth: .infinity, alignment: .leading)
                        Button("OK") { core.message = nil }
                    }
                    .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
                    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))
                }
            }
            .frame(maxWidth: 640).padding(.horizontal, 24).padding(.bottom, 84)
        }
        .floatBar {
            if phase == "stopped" {
                Text(countdown > 0 ? "Stopped · saving in \(countdown) s" : "Stopped · not saved yet").padding(.horizontal, 10)
                Button { countdown = 0; core.send("resume") } label: { WithKey("Resume", "⌘Z") }.keyboardShortcut("z").help("Keep recording")
                Button("Save now", action: save).buttonStyle(.borderedProminent)
            } else if phase == "ready" {
                Text("Not listening yet").padding(.horizontal, 10)
                Button { lookup = .lookup } label: { WithKey("Look up", "⇧⌘Space") }.keyboardShortcut(.space, modifiers: [.command, .shift]).help("Find something in your vault")
                Button("Close", action: close).help("Close without recording. What you wrote is kept as a note.")
                Button { push(); core.send("begin") } label: { WithKey("Start", "⇧⌘S") }
                    .keyboardShortcut("s", modifiers: [.command, .shift]).buttonStyle(.borderedProminent).help("Start listening")
            } else {
                Button { lookup = .lookup } label: { WithKey("Look up", "⇧⌘Space") }.keyboardShortcut(.space, modifiers: [.command, .shift]).help("Find something in your vault")
                Button { showTranscript.toggle() } label: { WithKey("Transcript", "⌘T") }.keyboardShortcut("t").help("Show or hide what is being said")
                Button { core.send("summarize"); screen = .summary } label: { WithKey("Summary", "⌘M") }.keyboardShortcut("m").help("Summary so far")
                Button { push(); core.send("stop") } label: { WithKey("Stop", "⇧⌘S") }
                    .keyboardShortcut("s", modifiers: [.command, .shift]).foregroundStyle(.red).help("Stop recording")
            }
        }
    }

    /// Start a meeting that follows the earlier ones ticked on the home screen.
    func follow(_ earlier: [String]) {
        if open { screen = .meeting; return }
        core.send("follow_up", ["paths": earlier]) { r in if r.ok == true { screen = .meeting } }
    }
    func start() { newMeeting(now: false) }
    /// A new meeting waits for Start, unless `now` or the user's setting says otherwise.
    func newMeeting(now: Bool) {
        if open { screen = .meeting; return }
        notes = ""; sentNotes = ""; title = "Untitled meeting"
        core.send("start", ["title": title, "now": now])
        screen = .meeting
    }

    /// Tell the core what the notes are now.
    func push() {
        core.keep(notes)   // first, in case the core is gone
        sentNotes = notes
        sentId = core.sendNotes(notes, line: cursorLine, seen: seenTicks)
    }

    /// Take the notes from the core (a loaded note, a follow-up, a meeting found again
    /// after a restart), but only once it has seen everything typed here: a reply to an
    /// earlier key press must never put older text back into the notes.
    func adopt() {
        // The core says when its notes changed by something other than typing; only then is
        // the editor's text replaced, so nothing typed in the meantime is touched.
        let rev = core.state.notes_rev ?? 0
        guard rev != seenRev, (core.state.notes_from ?? 0) >= sentId else { return }
        seenRev = rev
        seenTicks = core.state.ticks_made ?? 0
        let theirs = core.state.notes ?? ""
        if theirs != notes { sentNotes = theirs; notes = theirs }
        // What was typed after the core stopped last time belongs to the meeting it left open.
        if open, let kept = core.takeKept(), kept != notes { notes = kept; push() }
    }

    /// Close a meeting that was never started; what was written in it is kept as a note.
    func close() {
        push()
        core.send("close") { reply in if let p = reply.result?.saved { screen = .saved(p) } }
    }

    func save() {
        countdown = 0
        push()
        core.send("save") { reply in if let p = reply.result?.saved { screen = .saved(p) } }
    }
}

/// The people in the meeting as pills.  The one who is talking is lit;
/// clicking a name says "this is who is talking".
struct PeopleRow: View {
    @EnvironmentObject var core: Core
    @State private var adding = false
    @State private var names = ""

    var body: some View {
        let people = core.state.people ?? []
        let speaking = core.state.speaking
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(Array(people.enumerated()), id: \.element) { i, name in
                    let lit = speaking?.name == name
                    let talking = lit && speaking?.now == true
                    Button { core.send("name_speaking", ["name": name]) } label: {
                        Text(name).padding(.horizontal, 12).padding(.vertical, 5)
                            .foregroundStyle(talking ? Color.white : Color.primary)
                            .background(talking ? Theme.fill : Color.primary.opacity(0.07), in: Capsule())
                            .overlay(Capsule().strokeBorder(Theme.accent, lineWidth: lit && !talking ? 1.5 : 0))
                    }
                    .buttonStyle(.plain)
                    .help(i < 9 ? "Click while they talk (⌘\(i + 1))" : "Click while they talk")
                    .contextMenu { Button("Remove \(name)") { core.send("remove_person", ["name": name]) } }
                    .background { if i < 9 { Button("") { core.send("name_speaking", ["name": name]) }.keyboardShortcut(KeyEquivalent(Character("\(i + 1)"))).opacity(0) } }
                }
                if let s = speaking, s.name.isEmpty {
                    Text(s.now ? "New voice talking – who?" : "New voice – who was it?").fontWeight(.semibold).foregroundStyle(Theme.accent).padding(.horizontal, 6)
                }
                Button { adding = true } label: {
                    Text(people.isEmpty ? "+ Add people" : "+").padding(.horizontal, 12).padding(.vertical, 5).background(Color.primary.opacity(0.07), in: Capsule())
                }
                .buttonStyle(.plain).help("Add the people in this meeting")
                .popover(isPresented: $adding, arrowEdge: .bottom) {
                    TextField("Names, separated by commas", text: $names)
                        .textFieldStyle(.roundedBorder).frame(width: 260).padding(12)
                        .onSubmit {
                            if !names.trimmingCharacters(in: .whitespaces).isEmpty { core.send("add_people", ["name": names]) }
                            names = ""; adding = false
                        }
                }
            }
        }
    }
}

/// One small rounded bar of controls floating over the lower edge of a page.
extension View {
    func floatBar<Controls: View>(@ViewBuilder _ controls: () -> Controls) -> some View {
        overlay(alignment: .bottom) {
            HStack(spacing: 12) { controls() }
                .buttonStyle(.borderless).buttonBorderShape(.capsule).controlSize(.large)
                .padding(.horizontal, 14).padding(.vertical, 8)
                .background(.regularMaterial, in: Capsule())
                .overlay(Capsule().strokeBorder(.primary.opacity(0.08)))
                .shadow(color: .black.opacity(0.16), radius: 12, y: 5)
                .padding(.bottom, 20)
        }
    }
}

/// A button's name with its shortcut beside it.
struct WithKey: View {
    let name: String, key: String
    init(_ name: String, _ key: String) { self.name = name; self.key = key }
    var body: some View {
        HStack(spacing: 6) { Text(name); Text(key).font(.caption).opacity(0.6).accessibilityHidden(true) }
    }
}

/// The live transcript: who, when, what.  The newest line stays in view.
struct TranscriptPanel: View {
    @EnvironmentObject var core: Core
    var body: some View {
        let segments = core.state.segments ?? []
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if segments.isEmpty { Text("Nothing has been said yet.").foregroundStyle(.secondary) }
                    ForEach(segments) { s in
                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 8) {
                                Text(s.speaker).font(.callout.weight(.bold))
                                Text(s.at).font(.caption.monospacedDigit()).foregroundStyle(.secondary)
                            }
                            Text(s.text).strikethrough(!s.keep).foregroundStyle(s.keep ? .primary : .secondary).textSelection(.enabled)
                        }.id(s.index)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(18)
            }
            .onChange(of: segments.count) { _, n in if n > 0 { proxy.scrollTo(n - 1, anchor: .bottom) } }
        }
    }
}

/// The meetings, newest first.
struct Home: View {
    @EnvironmentObject var core: Core
    @Binding var person: String?
    let newMeeting: () -> Void
    let follow: ([String]) -> Void
    let settings: () -> Void
    let open: (String) -> Void
    /// Earlier meetings ticked for the next one to follow.
    @State private var picked: [String] = []
    var body: some View {
        let hasVault = core.state.phase != "none"
        VStack(alignment: .leading, spacing: 10) {
            Text("Meetings").font(.system(size: 28, weight: .bold))
            Text(hasVault ? (core.state.speech_leaves == true ? "Saved to your vault as Markdown. What is said is sent to the transcription service you chose in Settings; no audio is kept." : core.state.notes_leave == true ? "Saved to your vault as Markdown. Audio stays on this Mac; finished notes are written by the provider you chose in Settings." : "Notes and transcripts stay on this Mac, saved to your vault as Markdown.")
                          : "Choose the folder your notes go in: your Obsidian vault, or any other. Notes and transcripts stay on this Mac.").foregroundStyle(.secondary)
            OfferBanner(start: newMeeting)
            // Everyone met so far: click a person to see only their meetings.
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(core.state.everyone ?? []) { p in
                        Button { person = person == p.name ? nil : p.name } label: {
                            Text(p.name).padding(.horizontal, 12).padding(.vertical, 5)
                                .foregroundStyle(person == p.name ? Color.white : Color.primary)
                                .background(person == p.name ? Theme.fill : Color.primary.opacity(0.07), in: Capsule())
                        }.buttonStyle(.plain).help("\(p.meetings) meeting\(p.meetings == 1 ? "" : "s")")
                    }
                }
            }
            if hasVault && core.state.offer_questions == true { QuestionsOffer() }
            // Questions nobody could answer, until somebody has.
            if let open = core.state.open_questions, !open.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Questions without an answer").font(.headline).foregroundStyle(.secondary)
                    ForEach(open.prefix(3)) { q in
                        Button(q.question) { openNote(q.path) }.buttonStyle(.plain).lineLimit(1).padding(.leading, 12).padding(.vertical, 3).help("Open it and write the answer")
                    }
                    if open.count > 3 { Text("and \(open.count - 3) more").font(.caption).foregroundStyle(.secondary).padding(.leading, 12) }
                }.padding(.top, 8)
            }
            ScrollView {
                VStack(spacing: 0) {
                    ForEach((core.state.library ?? []).filter { m in person == nil || (m.people ?? []).contains(person!) }) { m in
                        HStack(spacing: 4) {
                            Button { open(m.path) } label: {
                                HStack {
                                    Text(m.title).fontWeight(.medium).lineLimit(1)
                                    Text((m.people ?? []).joined(separator: ", ")).foregroundStyle(.secondary).lineLimit(1)
                                    Spacer()
                                    Text(m.date).foregroundStyle(.secondary).monospacedDigit()
                                }
                                .padding(.leading, 12).padding(.vertical, 10).contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            // Tick earlier meetings for the next one to follow.
                            let on = picked.contains(m.path)
                            Button { if on { picked.removeAll { $0 == m.path } } else { picked.append(m.path) } } label: {
                                Text(on ? "✓" : "+").frame(width: 26, height: 22)
                                    .foregroundStyle(on ? Color.white : Color.primary)
                                    .background(on ? Theme.fill : Color.primary.opacity(0.07), in: Capsule())
                            }.buttonStyle(.plain).padding(.trailing, 12)
                             .help(on ? "The next meeting follows this one. Click to undo." : "Have the next meeting follow this one")
                        }
                    }
                }.padding(.bottom, 90)
            }
        }
        .frame(maxWidth: 720, maxHeight: .infinity, alignment: .topLeading).padding(.horizontal, 24).padding(.top, 28)
        .frame(maxWidth: .infinity)
        .floatBar {
            if !hasVault { Button("Vault folder…") { core.chooseVault() }.help("Choose your Obsidian vault") }
            Button(action: settings) { WithKey("Settings", "⌘,") }.keyboardShortcut(",").help("Vault, languages, microphone, remembered voices")
            if hasVault && (core.state.missing_models == true || core.state.models == "downloading") {
                let busy = core.state.models == "downloading"
                Button(busy ? "Downloading the models…" : "Get the models") { core.send("get_models") }.disabled(busy)
                    .help("Download the models that write the transcript, tick the agenda and write the notes (about 3 GB, once). Without them a meeting is your typed notes only.")
            }
            if hasVault {
                Button {
                    if picked.isEmpty { newMeeting() } else { follow(picked); picked = [] }
                } label: { WithKey(picked.isEmpty ? "New meeting" : "New meeting · follows \(picked.count)", "⌘N") }
                    .buttonStyle(.borderedProminent).keyboardShortcut("n")
            }
        }
    }
}

struct KeyButton: View {
    let label: String; let keys: String; var prominent = false; let action: () -> Void
    init(_ label: String, keys: String, prominent: Bool = false, action: @escaping () -> Void) {
        self.label = label; self.keys = keys; self.prominent = prominent; self.action = action
    }
    var body: some View {
        // The shortcut shows when the pointer rests on the button.
        let content = Text(label).help(keys)
        if prominent { Button(action: action) { content }.buttonStyle(.borderedProminent) }
        else { Button(action: action) { content } }
    }
}

struct Sidebar: View {
    @EnvironmentObject var core: Core
    @Binding var screen: Screen
    var body: some View {
        List {
            Section("Meetings") {
                if let state = ["ready": "Not started yet", "recording": "Recording now", "stopped": "Stopped, not saved yet"][core.state.phase] {
                    Button { screen = .meeting } label: {
                        VStack(alignment: .leading) {
                            Text(core.state.title ?? "")
                            Text(state).font(.caption).foregroundStyle(.secondary)
                        }
                    }.buttonStyle(.plain)
                }
                ForEach(core.state.library ?? []) { m in
                    Button { screen = .saved(m.path) } label: {
                        VStack(alignment: .leading) {
                            Text(m.title).lineLimit(1)
                            Text(m.date).font(.caption).foregroundStyle(.secondary)
                        }
                    }.buttonStyle(.plain)
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Vault: \(core.state.vault ?? "not chosen")").font(.caption).foregroundStyle(.secondary).lineLimit(2)
                Button("Change vault…") { core.chooseVault() }.buttonStyle(.link)
            }.frame(maxWidth: .infinity, alignment: .leading).padding(12)
        }
    }
}
