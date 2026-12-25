import SwiftUI

enum Screen: Hashable { case meeting, summary, saved(String, said: String = "") }

/// Asked before the app quits: a recording would end with it, and notes being written would be lost.
final class Quitting: NSObject, NSApplicationDelegate {
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        // A core that has stopped can save nothing and would never answer; the meeting is on disk.
        guard let core = Core.shared, !core.stopped else { return .terminateNow }
        if core.state.phase == "recording" {
            let alert = NSAlert()
            alert.messageText = "Elg is listening"
            alert.informativeText = "Quit now and the meeting is stopped and saved first."
            alert.addButton(withTitle: "Keep listening")
            alert.addButton(withTitle: "Stop, save, and quit")
            guard alert.runModal() == .alertSecondButtonReturn else { return .terminateCancel }
            // The core saves once the last words are in, then the notes are written.
            core.send("stop")
            core.send("save") { _ in core.quitOnceWritten() }
            return .terminateLater
        }
        // The end of the meeting is still being transcribed, and would be lost.
        if core.state.phase == "stopped", let left = core.state.left {
            if left > 0 {
                let alert = NSAlert()
                alert.messageText = "Elg is still transcribing"
                alert.informativeText = "The last \(left) min aren't written down yet. Elg saves the meeting and quits when they are."
                alert.addButton(withTitle: "Quit when done")
                alert.addButton(withTitle: "Stay open")
                guard alert.runModal() == .alertFirstButtonReturn else { return .terminateCancel }
            }
            core.send("save") { _ in core.quitOnceWritten() }
            return .terminateLater
        }
        if core.state.writing != nil { core.quitOnceWritten(); return .terminateLater }
        return .terminateNow
    }
}

@main
struct ElgApp: App {
    @NSApplicationDelegateAdaptor(Quitting.self) private var quitting
    @StateObject private var core = Core()
    init() { ElgApp.moveFromOldName(); Theme.wearFonts() }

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
            ContentView().environmentObject(core).environmentObject(core.keys).frame(minWidth: 560, minHeight: 420)
        }
        .defaultSize(width: 1100, height: 760)
        .commands { CommandGroup(replacing: .newItem) {} }
    }
}

struct ContentView: View {
    @EnvironmentObject var core: Core
    @EnvironmentObject var keys: Keys
    @ObservedObject private var calls = CallWatch.shared
    @State private var palette = false
    @State private var chosen: String?   // in the palette, run once it has closed
    @State private var screen: Screen = .meeting
    @State private var columns: NavigationSplitViewVisibility = .detailOnly   // sidebar closed until asked for
    @State private var notes = ""
    // What the core was last told the notes are, and in which request.
    @State private var sentNotes = ""
    @State private var sentId = 0
    @State private var seenRev = 0
    // How many of the moments beside items the editor has shown, and the line the cursor is on.
    @State private var seenTicks = 0
    @State private var cursorLine: Int?
    @State private var place = NotesPlace()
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
    /// The home screen is up: the list of meetings, once there is a folder for them.
    var atHome: Bool {
        if case .saved = screen { return false }
        return !open && phase != "none" && !(core.welcome != nil && screen == .meeting)
    }

    /// The window with its sheets.  Apart from `body`, so that each is quick to type-check.
    var framed: some View {
        NavigationSplitView(columnVisibility: $columns) {
            Sidebar(screen: $screen).navigationSplitViewColumnWidth(min: 200, ideal: 240)
        } detail: {
            detail
                .font(.small)
                .frame(maxWidth: .infinity, maxHeight: .infinity).background(Theme.ground.ignoresSafeArea())
                .toolbarBackground(Theme.ground, for: .windowToolbar).toolbarBackground(Theme.elg ? .visible : .automatic, for: .windowToolbar)
                .toolbar {
                    ToolbarItem(placement: .principal) { titleView }
                    ToolbarItem(placement: .primaryAction) {
                        // Vim's mode, when its keys are the chosen ones.
                        if let mode = core.state.editor?.mode, !mode.isEmpty { Text(mode).font(.small).foregroundStyle(Theme.muted) }
                    }
                    ToolbarItem(placement: .primaryAction) { status }
                    ToolbarItem(placement: .primaryAction) {
                        if open, screen == .meeting {
                            Button { lookup = .load } label: { Image(systemName: "doc.badge.plus").accessibilityLabel("Start from one of your notes") }
                                .help("Start from one of your notes \(keys.shown["load"] ?? "")")
                        }
                    }
                }
        }
        .sheet(item: $lookup) { mode in
            LookupView(mode: mode, typing: open && screen == .meeting, show: { screen = .saved($0, said: $1) }) { text in notes += (notes.isEmpty || notes.hasSuffix("\n") ? "" : "\n") + text }.raisedSheet()
        }
        .sheet(isPresented: $settings) { SettingsView().raisedSheet() }
        .sheet(isPresented: $palette, onDismiss: { if let id = chosen { chosen = nil; run(id) } }) { PaletteView(saved: onSaved) { chosen = $0 }.raisedSheet() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in core.loadKeys() }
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
            // The answers that a notification's own button gives.
            Calls.takeNotes = { NSApp.activate(ignoringOtherApps: true); listen() }
            Calls.stopAndSave = { NSApp.activate(ignoringOtherApps: true); if phase == "recording" { stop() } }
            keys.listen(run)
            keys.opensSearch = { if atHome && lookup == nil { lookup = .lookup }; return atHome }
            GlobalHotKey.action = {
                NSApp.activate(ignoringOtherApps: true)
                if core.state.phase != "none" && lookup == nil { lookup = .lookup }
            }
            GlobalHotKey.register()
        }
        .onReceive(clock) { _ in
            // For screenshots in CI: ELG_SHOW=home|ready|meeting|transcript|summary|saved|word|questions|motion walks to one screen.
            if phase != "none", let want = ProcessInfo.processInfo.environment["ELG_SHOW"] {
                demo += 1
                if demo == 1 {
                    if ["saved", "word"].contains(want), let m = core.state.library?.first { screen = .saved(m.path) }
                    if want == "questions", let m = core.state.library?.last { screen = .saved(m.path) }
                    if want == "settings" { settings = true }
                    if want == "welcome" { core.send("welcome_listen") }
                    if want == "ready" { start() }
                    if ["meeting", "transcript", "summary"].contains(want) { newMeeting(now: true) }
                }
                if demo == 2, ["meeting", "transcript", "summary"].contains(want) { core.send("add_people", ["name": "Anna, Tomas"]) }
                if demo == 5 {
                    if want == "summary" { core.send("summarize"); screen = .summary }
                    if want == "transcript" { showTranscript = true }
                }
                // For a film of what moves: something is ticked, an item comes up, the notes are written.
                if want == "motion" {
                    if demo == 3 { NotificationCenter.default.post(name: .init("ElgTickFirst"), object: nil) }
                    if demo == 10 { newMeeting(now: true) }
                    if demo == 11 { notes = "What we need to get through:\n- [ ] annual discount\n- [ ] migration email" }
                    if demo == 28 { stop() }
                }
            }
            if phase == "recording" { core.send("state") }
            if phase == "stopped" && countdown > 0 {
                countdown -= 1
                if countdown == 0 { save() }
            }
        }
    }

    private var onSaved: Bool { if case .saved = screen { true } else { false } }

    /// Do what a key or the palette asks for, if it can be done now.
    func run(_ command: String) {
        switch command {
        case "palette": palette = true
        case "new": if !open && phase != "none" { newFromHome() }
        // All meetings: back to the list as it was left; asked for there, it is everyone's again.
        case "home": if case .saved = screen { screen = .meeting } else if atHome { person = nil }
        case "start-stop": if phase == "ready" { begin() } else if phase == "recording" { stop() }
        // After the save the stop can still be undone, from the saved meeting's page; the app then follows the meeting.
        case "resume": if phase == "stopped" { resume() } else if onSaved, core.state.saved?.can_resume == true { core.send("resume") }
        case "save": if phase == "stopped" { save() }
        case "close-meeting": if phase == "ready" { close() }
        case "lookup": if phase != "none" { lookup = .lookup }
        case "answer-open": if let answer = core.state.answer { openNote(answer.path); core.send("put_away") }
        case "answer-link": if let answer = core.state.answer { insert("[[\(answer.link)]]"); core.send("put_away") }
        case "answer-find": if phase == "recording" { core.send("find_answer") }
        // A saved meeting's page does this itself.
        case "said", "said-1", "said-2", "said-3":
            if onSaved { core.saidKey.send(command) }
            else if command != "said" { putSaid(Int(command.suffix(1)).map { $0 - 1 }) }
            else if open { screen = .meeting; place.ask(core) }
        case "said-away": core.send("put_away")
        case "load": if open { screen = .meeting; lookup = .load }
        case "summary": if open { summarize() }
        case "transcript": if open { screen = .meeting; showTranscript.toggle() }
        case "write": if case .saved(let path, _) = screen, core.state.can_write == true { core.send("write_notes", ["path": path]) }
        // What else is done to the saved meeting on screen, its page does itself.
        case "note-transcript", "note-rename", "note-word", "note-copy", "note-open", "note-download", "note-questions", "note-follow-up":
            if onSaved { core.saidKey.send(command) }
        case "settings": settings = true
        case "keymap": core.send("keymap_file") { reply in if let path = reply.result?.path { NSWorkspace.shared.open(URL(fileURLWithPath: path)) } }
        case "sidebar": columns = columns == .detailOnly ? .all : .detailOnly
        case "quit": NSApplication.shared.terminate(nil)
        case "vault": core.chooseVault()
        case "models": if core.state.missing_models == true { core.send("get_models") }
        default: break
        }
    }

    /// Put `words` where the cursor is in the notes, or at their end when it is elsewhere.
    func insert(_ words: String) {
        if let view = NSApp.keyWindow?.firstResponder as? NSTextView, view.isEditable, view.delegate is MarkdownEditor.Coordinator {
            view.insertText(words, replacementRange: view.selectedRange())
        } else {
            notes += (notes.isEmpty || notes.hasSuffix("\n") ? "" : "\n") + words
        }
    }
    func putSaid(_ row: Int? = nil) { place.put(core, row: row) }
    func begin() { push(); core.send("begin") }
    func stop() { push(); core.send("stop") }
    func resume() { countdown = 0; core.send("resume") }
    func summarize() { core.send("summarize"); screen = .summary }
    /// A new meeting, following the earlier ones ticked on the home screen.
    func newFromHome(now: Bool = false) {
        if core.picked.isEmpty { newMeeting(now: now) } else { follow(core.picked, now: now); core.picked = [] }
    }
    /// The answer to an offer: the meeting opens listening, and a page that waits starts to listen.
    func listen() {
        if phase == "ready" { screen = .meeting; begin() } else if phase == "idle" { newFromHome(now: true) } else { newMeeting(now: true) }
    }

    @ViewBuilder var detail: some View {
        if let page = core.welcome, !open, screen == .meeting {
            WelcomePage(page: page, start: start, listen: listen)
        } else if core.welcoming, phase == "none" {
            Color.clear   // the page is on its way
        } else if phase == "none" {
            Home(person: $person, newMeeting: { newFromHome() }, listen: listen, settings: { settings = true }, lookUp: { lookup = .lookup }) { screen = .saved($0) }
        } else if case .saved(let path, let said) = screen {
            SavedView(path: path, opensOn: said,
                      followUp: { core.send("follow_up", ["path": path]) { r in if r.ok == true { screen = .meeting } } },
                      // Somebody's meetings, or the list as it was left: whoever was chosen at home still is.
                      showPerson: { if let name = $0 { person = name }; screen = .meeting }).id([path, said])
        } else if !open {
            Home(person: $person, newMeeting: { newFromHome() }, listen: listen, settings: { settings = true }, lookUp: { lookup = .lookup }) { screen = .saved($0) }
        } else if screen == .summary {
            SummaryView(back: { screen = .meeting })
        } else {
            meeting
        }
    }

    var titleView: some View {
        // On the meeting screen the title is in the page itself.
        Text(open && screen != .meeting ? (core.state.title ?? "") : "").font(.small.weight(.semibold))
    }

    /// Said where Elg cannot listen at all: there is nothing to listen with until the download is done.
    static let cannotListen = "Elg can't listen yet. Finish setting up on the home screen."

    var status: some View {
        Group {
            let canListen = core.state.has_engine == true
            if phase == "ready" && screen == .meeting {
                if canListen { Text("Not listening yet").font(.small).foregroundStyle(Theme.muted).padding(6) }
                else { Text("Can't listen yet").font(.small).foregroundStyle(Theme.muted).padding(6).help(ContentView.cannotListen) }
            }
            // While it listens: which side is heard, then the red dot and the word; the time is there on hover.
            // At its own width: where the title bar offers a hair less, no name is cut short.
            if phase == "recording" {
                if canListen {
                    let listening = "Listening · \(core.state.elapsed ?? "")"
                    HStack(spacing: 10) {
                        if let hears = core.state.hears { HearingView(hears: hears) }
                        HStack(spacing: 4) {
                            Image(systemName: "circle.fill").font(.system(size: 8)).foregroundStyle(Theme.stop)
                            Text("Listening").font(.small).foregroundStyle(Theme.muted)
                        }.accessibilityElement(children: .ignore).accessibilityLabel(listening)
                    }.fixedSize().padding(6).contentShape(Rectangle()).help(listening)
                } else {
                    Text("Only what you type is saved").font(.small).foregroundStyle(Theme.muted).padding(6).help(ContentView.cannotListen)
                }
            }
        }
    }

    /// What an empty page says.  One that waits says so first, in words: Elg is not listening yet, and Start
    /// begins it.  Where Elg cannot listen at all, that comes before everything.
    var emptyPage: String {
        let keys = "Type your notes, or what you want to find out.\n⌘Return turns a line into a checkbox. When it comes up, Elg adds who and when.\n⇧⌘Return adds what was just said."
        if core.state.has_engine != true { return "\(ContentView.cannotListen)\n\(keys)" }
        return phase == "ready" ? "Elg isn't listening yet. Press Start when the meeting begins.\n\(keys)" : keys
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
        // Only while the transcript is open does the engine report words as they are said.
        .onChange(of: showTranscript) { _, open in core.send("watching", ["on": open]) }
    }

    var notesSide: some View {
        VStack(alignment: .leading, spacing: 10) {
            TextField("Meeting title", text: $title)
                .textFieldStyle(.plain).font(.heading(Scale.title))
                .focused($titleFocused)
                .onSubmit { core.send("set_title", ["title": title]) }
            PeopleRow()
            MarkdownEditor(text: $notes, place: place, onLine: { line in
                if line != cursorLine { cursorLine = line; core.send("set_line", ["line": line.map { $0 as Any } ?? NSNull()]) }
            })
                .overlay(alignment: .topLeading) {
                    if notes.isEmpty {
                        Text(emptyPage)
                            .font(.reading).lineSpacing(NoteMark.air).foregroundStyle(Theme.muted).padding(.top, 6).allowsHitTesting(false)
                    }
                }
                .onChange(of: notes) { _, new in if new != sentNotes { push() } }
                .onAppear { place.said = { place.ask(core) } }
                .onChange(of: core.state.said?.due) { _, due in if due == true { putSaid() } }
        }
        .frame(maxWidth: Scale.column).padding(.horizontal, 24).padding(.top, 28)
        .frame(maxWidth: .infinity)
        .overlay(alignment: .topTrailing) {
            if let tip = core.tip { Tip(text: tip).padding(.top, 10).padding(.trailing, 14).transition(.opacity) }
        }
        .animation(.easeOut(duration: 0.35), value: core.tip)
        // Anything the app has to say during a meeting floats over the lower edge:
        // the notes do not move and keep the keyboard.
        .overlay(alignment: .bottom) {
            // One card at a time: what was asked for with a key, then what Elg has to say, then what it asks.
            VStack(spacing: 8) {
                if let said = core.state.said, !said.due, said.path == nil { SaidList(said: said, pick: { putSaid($0) }) }
                else if phase == "recording", let list = core.state.answers { AnswerList(list: list, run: run) }
                else if let message = core.message {
                    HStack(spacing: 10) {
                        Text(message).frame(maxWidth: .infinity, alignment: .leading)
                        Button("OK") { core.message = nil }
                    }
                    .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
                    .floats(in: RoundedRectangle(cornerRadius: 12))
                }
                else if phase == "recording", calls.ended != nil { CallEndedBanner { push(); core.send("stop") } }
                else if phase == "recording", let answer = core.state.answer { AnswerLine(answer: answer, run: run) }
            }
            .over(place)
        }
        .floatBar {
            if phase == "stopped" {
                // As wide whatever the count says, so that Resume and Save now stay where they are.
                ZStack(alignment: .leading) {
                    Text("Stopped · saving in 00 s").hidden()
                    Text((core.state.left ?? 0) > 0 ? "Stopped · still writing down the last \(core.state.left ?? 0) min" : countdown > 0 ? "Stopped · saving in \(countdown) s" : "Stopped · not saved yet")
                }
                .fontWeight(.regular).monospacedDigit().padding(.horizontal, 10)
                Button(action: resume) { WithKey("Resume", "⌘Z") }.keyboardShortcut("z").help("Carry on listening")
                Button("Save now", action: save).mainButton()
            } else if phase == "ready" {
                Button { lookup = .lookup } label: { WithKey("Look up", keys.shown["lookup"]) }.help("Find something in your notes")
                Button("Close", action: close).help("Close without listening. What you wrote is kept as a note.")
                Button(action: begin) { WithKey("Start", keys.shown["start-stop"], loud: true) }
                    .mainButton().help("Start listening")
            } else {
                Button { lookup = .lookup } label: { WithKey("Look up", keys.shown["lookup"]) }.help("Find something in your notes")
                Button { showTranscript.toggle() } label: { WithKey("Transcript", keys.shown["transcript"]) }.help("Show or hide the transcript")
                Button(action: summarize) { WithKey("Summary", keys.shown["summary"]) }.help("Summary so far")
                Button(action: stop) { WithKey("Stop", keys.shown["start-stop"], loud: true) }
                    .foregroundStyle(Theme.stop)
            }
        }
    }

    /// Start a meeting that follows the earlier ones ticked on the home screen.
    func follow(_ earlier: [String], now: Bool = false) {
        if open { screen = .meeting; return }
        core.send("follow_up", ["paths": earlier, "now": now]) { r in if r.ok == true { screen = .meeting } }
    }
    func start() { newMeeting(now: false) }
    /// A new meeting waits for Start, unless `now` or the user's setting says otherwise.
    func newMeeting(now: Bool) {
        if open { screen = .meeting; return }
        notes = ""; sentNotes = ""; title = "Untitled meeting"
        core.send("start", ["title": title, "now": now]) { reply in
            // The title is the first thing to type, unless the calendar gave one.  Once the page is there to type on.
            if reply.ok == true, reply.state?.title == "Untitled meeting" { DispatchQueue.main.async { titleFocused = true } }
        }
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
    // Naming a voice: the name goes to the one it was asked about, whoever is talking once it is typed.
    @State private var naming = false
    @State private var voice = ""
    @State private var since: Double?

    var body: some View {
        let people = core.state.people ?? []
        let speaking = core.state.speaking
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(Array(people.enumerated()), id: \.element) { i, name in
                    let lit = speaking?.name == name
                    let talking = lit && speaking?.now == true
                    Button { core.send("name_speaking", ["name": name]) } label: {
                        Text(name).fontWeight(.medium).padding(.horizontal, 12).padding(.vertical, 5)
                            .foregroundStyle(talking ? Theme.onFill : Color.primary)
                            .background(talking ? Theme.fill : Color.primary.opacity(0.07), in: Capsule())
                            .overlay(Capsule().strokeBorder(Theme.accent, lineWidth: lit && !talking ? 1.5 : 0))
                    }
                    .buttonStyle(.plain)
                    .help("Click while they talk. Right-click to remove.")
                    .contextMenu { Button("Remove \(name)") { core.send("remove_person", ["name": name]) } }
                }
                Button { adding = true } label: {
                    Text(people.isEmpty ? "+ Add people" : "+").fontWeight(.medium).padding(.horizontal, 12).padding(.vertical, 5).background(Color.primary.opacity(0.07), in: Capsule())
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
                // After the +, and as wide whichever it asks, so that nothing beside it moves when the question changes.
                if naming || speaking?.name.isEmpty == true {
                    Button { since = speaking?.since; voice = ""; naming = true } label: {
                        ZStack {
                            Text("Who was that?").hidden()
                            Text(speaking?.now == true ? "Who's this?" : "Who was that?")
                        }
                        .fontWeight(.medium).foregroundStyle(Theme.accent)
                        .padding(.horizontal, 12).padding(.vertical, 5).background(Theme.accent.opacity(0.12), in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .popover(isPresented: $naming, arrowEdge: .bottom) {
                        TextField("Name", text: $voice).textFieldStyle(.roundedBorder).frame(width: 220).padding(12)
                            .onSubmit {
                                let name = voice.trimmingCharacters(in: .whitespaces)
                                if !name.isEmpty { core.send("name_speaking", ["name": name, "since": since.map { $0 as Any } ?? NSNull()]) }
                                naming = false
                            }
                    }
                }
                // Where they are: a call, or one room.  Chosen before the meeting listens.
                if core.state.phase == "ready" {
                    let here = core.state.in_room ?? false
                    Button { core.send("set_in_room", ["on": !here]) } label: {
                        Text("Everyone is in the room").fontWeight(.medium).padding(.horizontal, 12).padding(.vertical, 5).background(Color.primary.opacity(0.07), in: Capsule())
                            .overlay(Capsule().strokeBorder(Theme.accent, lineWidth: here ? 1.5 : 0))
                    }
                    .buttonStyle(.plain).accessibilityAddTraits(here ? .isSelected : []).help("Tells apart the voices around this Mac, not only those on the call. Name your own voice once.")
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
                .buttonStyle(.borderless).buttonBorderShape(.capsule).controlSize(.large).tint(Color.primary)
                .font(.small.weight(.medium))
                .padding(.horizontal, 14).padding(.vertical, 8)
                .floats(in: Capsule())
                .padding(.bottom, 20)
        }
    }
    /// What lies over the page: a sheet of its own, a little above it.
    func floats<Outline: InsettableShape>(in shape: Outline) -> some View {
        background(Theme.raised, in: shape)
            .overlay(shape.strokeBorder(.primary.opacity(0.12)))
            .shadow(color: .black.opacity(0.16), radius: 12, y: 5)
    }
}

/// A tip is not a message: small and light, in the corner, out of the way of the notes, and it
/// takes no clicks.
struct Tip: View {
    let text: String
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: "star.fill").font(.system(size: 10)).foregroundStyle(Theme.accent).accessibilityHidden(true)
            Text(text).font(.small).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.leading, 10).padding(.trailing, 13).padding(.vertical, 8)
        .frame(maxWidth: 290, alignment: .leading)
        .floats(in: RoundedRectangle(cornerRadius: 12))
        .allowsHitTesting(false)
        .onAppear { sayAloud(text) }
    }
}

/// A button's name with its shortcut beside it.
struct WithKey: View {
    let name: String, key: String, loud: Bool
    /// `loud` on the filled button and on Stop, where the key takes the button's own colour; elsewhere it is quiet.
    init(_ name: String, _ key: String?, loud: Bool = false) { self.name = name; self.key = key ?? ""; self.loud = loud }
    var body: some View {
        HStack(spacing: 6) {
            Text(name)
            if loud { Text(key).font(.small).opacity(0.9).accessibilityHidden(true) }
            else { Text(key).font(.small).foregroundStyle(Theme.muted).accessibilityHidden(true) }
        }
    }
}

/// A finished turn: who, when, what.  Made again only when it changed: words come
/// several times a second, and two hours are over a thousand turns.
struct Turn: View, Equatable {
    let said: Seg
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            ByLine(who: said.speaker, at: said.at)
            Text(said.text).strikethrough(!said.keep).foregroundStyle(said.keep ? Color.primary : Theme.muted).textSelection(.enabled)
        }
    }
}

/// Who said it and when, the one way wherever the app writes it itself: the name as what is pressed,
/// a space as the notes have it, and the time in the grey with figures of one width.
struct ByLine: View {
    /// What the core puts before a name, such as that it was just now.
    var lead = ""
    let who: String, at: String
    var body: some View {
        (Text(lead).foregroundColor(Theme.muted) + Text(who).fontWeight(.medium).foregroundColor(.primary)
            + Text((who.isEmpty ? "" : " ") + at).foregroundColor(Theme.muted))
            .font(.small.monospacedDigit())
    }
}

extension ByLine {
    /// A by-line as the core writes it: "Kari 04:00", or "Just now · Kari 04:00".
    init(_ line: String) {
        var lead = "", rest = Substring(line)
        if let dot = line.range(of: " \u{b7} ", options: .backwards) { lead = String(line[..<dot.upperBound]); rest = line[dot.upperBound...] }
        let clock = "^\\d+:\\d\\d(:\\d\\d)?$"
        if let space = rest.lastIndex(of: " "), rest[rest.index(after: space)...].range(of: clock, options: .regularExpression) != nil {
            self.init(lead: lead, who: String(rest[..<space]), at: String(rest[rest.index(after: space)...]))
        } else if rest.range(of: clock, options: .regularExpression) != nil {
            self.init(lead: lead, who: "", at: String(rest))
        } else {
            self.init(lead: lead, who: String(rest), at: "")
        }
    }
}

/// The live transcript.  The newest line stays in view.
struct TranscriptPanel: View {
    @EnvironmentObject var core: Core
    var body: some View {
        let segments = core.state.segments ?? []
        let saying = core.state.saying ?? []
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if segments.isEmpty && saying.isEmpty { Text("Nothing has been said yet.").foregroundStyle(Theme.muted) }
                    ForEach(segments) { s in
                        Turn(said: s).equatable().id(s.index)
                    }
                    // Words on their way: not the transcript yet, and shown as such.
                    VStack(alignment: .leading, spacing: 14) {
                        ForEach(Array(saying.enumerated()), id: \.offset) { _, s in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.speaker).fontWeight(.medium)
                                Text(s.text + " …").italic().foregroundStyle(Theme.muted)
                            }
                        }
                    }.id("saying")
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(18)
            }
            .onChange(of: segments.count) { _, n in if n > 0 { proxy.scrollTo(n - 1, anchor: .bottom) } }
            .onChange(of: saying.map(\.text)) { _, now in if !now.isEmpty { proxy.scrollTo("saying", anchor: .bottom) } }
        }
    }
}

/// The meetings, newest first.
struct Home: View {
    @EnvironmentObject var core: Core
    @EnvironmentObject var keys: Keys
    @Binding var person: String?
    let newMeeting: () -> Void
    /// The answer to an offer: the meeting opens listening.
    let listen: () -> Void
    let settings: () -> Void
    let lookUp: () -> Void
    let open: (String) -> Void
    /// Earlier meetings ticked for the next one to follow.
    var body: some View {
        let hasVault = core.state.phase != "none"
        VStack(alignment: .leading, spacing: 10) {
            Text("Meetings").font(.heading(Scale.title))
            // That everything stays here is said until there are meetings; that something leaves, always.
            if (core.state.library ?? []).isEmpty || core.state.leaves != nil {
                Text(hasVault ? core.state.leaves ?? "Notes and transcripts stay on this Mac, as plain files in your folder."
                              : "Choose the folder your notes go in: your Obsidian vault, or any other. Notes and transcripts stay on this Mac.").foregroundStyle(Theme.muted)
            }
            // A download that stopped says why for as long as it stands still; Elg tries again by itself.
            if let why = core.state.download_stopped { Text(why).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true) }
            if let v = core.state.newer, let page = URL(string: core.state.download ?? "") {
                if core.state.can_update == true {
                    HStack(spacing: 10) {
                        Text("Elg \(v) is out.")
                        Button(core.state.updating == true ? "Updating…" : "Update now") { core.send("update_now") }
                            .disabled(core.state.updating == true || core.state.update_waits != nil)
                            .help(core.state.update_waits ?? "Elg restarts. Your notes and settings stay as they are.")
                        Link("What's new", destination: page)
                    }
                } else {
                    Link("Elg \(v) is out. Get it from the website.", destination: page)
                }
            }
            OfferBanner(start: newMeeting, listen: listen)
            // Questions nobody could answer, until somebody has.
            if let open = core.state.open_questions, !open.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Part("Questions without an answer")
                    ForEach(open.prefix(3)) { q in
                        Button(q.question) { openNote(q.path) }.buttonStyle(.plain).font(.reading).lineLimit(1).padding(.vertical, 3).help("Open it and write the answer")
                    }
                    if open.count > 3 { Text("and \(open.count - 3) more").font(.small).foregroundStyle(Theme.muted) }
                }
            }
            TodoList(person: person, open: open)
            // The people narrow the list of meetings, so they stand beside its heading.
            if !(core.state.library ?? []).isEmpty {
                HStack(spacing: 14) {
                    Part("Earlier meetings")
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(core.state.everyone ?? []) { p in
                                Button { person = person == p.name ? nil : p.name } label: {
                                    Text(p.name).fontWeight(.medium).padding(.horizontal, 12).padding(.vertical, 5)
                                        .foregroundStyle(person == p.name ? Theme.onFill : Color.primary)
                                        .background(person == p.name ? Theme.fill : Color.primary.opacity(0.07), in: Capsule())
                                }.buttonStyle(.plain).help("\(p.meetings) meeting\(p.meetings == 1 ? "" : "s")")
                            }
                        }
                    }.padding(.top, 14)
                }
            }
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach((core.state.library ?? []).filter { m in person == nil || (m.people ?? []).contains(person!) }) { m in
                        MeetingRow(meeting: m) { open(m.path) }
                    }
                }.padding(.bottom, 90)
            }
        }
        .frame(maxWidth: Scale.column, maxHeight: .infinity, alignment: .topLeading).padding(.horizontal, 24).padding(.top, 28)
        .frame(maxWidth: .infinity)
        .floatBar {
            if !hasVault { Button("Choose your folder…") { core.chooseVault() }.help("Your Obsidian vault, or any folder") }
            Button(action: settings) { WithKey("Settings", keys.shown["settings"]) }.help("Folder, languages, microphone, and remembered voices")
            if hasVault { Button(action: lookUp) { WithKey("Search", keys.shown["lookup"]) }.help("Find something in your notes") }
            if hasVault && (core.state.missing_models == true || core.state.models == "downloading") {
                let busy = core.state.models == "downloading"
                Button(busy ? core.state.downloading ?? "Downloading…" : core.state.to_fetch ?? "Finish setting up") { core.send("get_models") }.disabled(busy)
            }
            if hasVault {
                Button(action: newMeeting) {
                    WithKey(core.picked.isEmpty ? "New meeting" : "Follow up \(core.picked.count) meeting\(core.picked.count == 1 ? "" : "s")", keys.shown["new"], loud: true)
                }.mainButton()
            }
        }
    }
}

/// The heading over a part of a page.
struct Part: View {
    let words: String
    init(_ words: String) { self.words = words }
    var body: some View { Text(words).font(.small.weight(.semibold)).foregroundStyle(Theme.muted).padding(.top, 14) }
}

/// A meeting in the list: what it was and who was there on the left, when on the right.
struct MeetingRow: View {
    @EnvironmentObject var core: Core
    let meeting: SavedMeeting
    let open: () -> Void
    @State private var over = false
    @FocusState private var reached: Bool
    var body: some View {
        // Tick earlier meetings for the next one to follow.
        let on = core.picked.contains(meeting.path)
        HStack(spacing: 12) {
            Button(action: open) {
                HStack(spacing: 12) {
                    Text(meeting.title).fontWeight(.medium).foregroundStyle(over ? Theme.accent : Color.primary).lineLimit(1)
                    Text((meeting.people ?? []).joined(separator: ", ")).foregroundStyle(Theme.muted).lineLimit(1)
                    Spacer()
                }.font(.reading).frame(minHeight: 36).contentShape(Rectangle())
            }.buttonStyle(.plain)
            Button { if on { core.picked.removeAll { $0 == meeting.path } } else { core.picked.append(meeting.path) } } label: {
                Text(on ? "✓" : "+").frame(width: 26, height: 22)
                    .foregroundStyle(on ? Theme.onFill : Color.primary)
                    .background(on ? Theme.fill : Color.primary.opacity(0.07), in: Capsule())
            }.buttonStyle(.plain).focused($reached).opacity(over || reached || !core.picked.isEmpty ? 1 : 0)
             .help(on ? "Your next meeting will follow this one up. Click to undo." : "Follow this up in your next meeting")
            Text(meeting.day ?? meeting.date).font(.small).foregroundStyle(Theme.muted)
        }.onHover { over = $0 }
    }
}

struct Sidebar: View {
    @EnvironmentObject var core: Core
    @Binding var screen: Screen
    var body: some View {
        List {
            Section("Meetings") {
                if let state = ["ready": "Not started yet", "recording": "Listening now", "stopped": "Stopped, not saved yet"][core.state.phase] {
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
                            Text(m.day ?? m.date).font(.caption).foregroundStyle(.secondary)
                        }
                    }.buttonStyle(.plain)
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Folder: \(core.state.vault ?? "not chosen")").font(.caption).foregroundStyle(.secondary).lineLimit(2)
                Button("Change folder…") { core.chooseVault() }.buttonStyle(.link)
            }.frame(maxWidth: .infinity, alignment: .leading).padding(12)
        }
    }
}
