import SwiftUI
import AppKit

enum LookupMode: String, Identifiable { case lookup, load; var id: String { rawValue } }

/// What an empty list says, where its first line would stand.
struct NothingFound: View {
    var body: some View { Text("Nothing found.").foregroundStyle(Theme.muted).padding(14) }
}

/// The vault window: answers from the local index as you type.
struct LookupView: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) var dismiss
    let mode: LookupMode
    /// The meeting's notes are on screen: only then is there somewhere to put a line.
    let typing: Bool
    /// A meeting to open, and its transcript when it is to open on that.
    let show: (String, String) -> Void
    let insert: (String) -> Void
    @State private var query = ""
    @State private var hits: [Hit] = []
    /// Something was asked for, and there is none of it.
    @State private var nothing = false
    @State private var selected = 0
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Image(systemName: "magnifyingglass").foregroundStyle(Theme.muted)
                TextField(mode == .lookup ? "Search your notes" : "Find a note to start from", text: $query)
                    .textFieldStyle(.plain).font(.reading).focused($focused)
                    .onSubmit(pick)
                Button("Esc") { dismiss() }.keyboardShortcut(.cancelAction)
            }.padding(14)
            Divider()
            ScrollViewReader { proxy in
                List(Array(hits.enumerated()), id: \.element.id) { i, h in
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(alignment: .firstTextBaseline) {
                            Text(h.title).font(.small.weight(.semibold))
                            Text(h.beside).font(.small).foregroundStyle(Theme.muted)
                        }
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            if let done = h.done {
                                Image(systemName: done ? "checkmark.square.fill" : "square").foregroundStyle(done ? Theme.accent : Theme.muted)
                                    .accessibilityLabel(done ? "Done" : "Not done")
                            }
                            h.shown.reduce(Text("")) { $0 + Text($1.text).fontWeight($1.bold ? .semibold : .regular) }.lineLimit(3)
                        }
                    }
                    .padding(.vertical, 4).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                    .listRowBackground(i == selected ? Theme.accent.opacity(0.18) : Color.clear)
                    .onTapGesture { selected = i; pick() }
                    .id(i)
                }
                .listStyle(.plain)
                .overlay(alignment: .topLeading) { if nothing { NothingFound() } }
                .onChange(of: selected) { _, new in proxy.scrollTo(new) }
            }
            // Return opens what is chosen, as anywhere: only where it does something else is that said, once there is something to choose.
            if mode == .lookup && typing && !hits.isEmpty {
                Divider()
                HStack(spacing: 18) {
                    Text("Return inserts it into your notes")
                    Button("⌘O opens the note") { if hits.indices.contains(selected) { openNote(hits[selected].path) } }.keyboardShortcut("o").buttonStyle(.link)
                }.font(.small).padding(.horizontal, 14).padding(.vertical, 8)
            }
        }
        .font(.small)
        .frame(width: 680, height: 440)
        .onAppear { focused = true; search(); takeTyped() }
        .onChange(of: query) { _, _ in search() }
        .onKeyPress(.downArrow) { selected = min(selected + 1, max(hits.count - 1, 0)); return .handled }
        .onKeyPress(.upArrow) { selected = max(selected - 1, 0); return .handled }
    }

    /// Whether anything has been asked for.  Search looks for words of two letters or figures and more: until
    /// there is one it has found nothing, which is not the same as no notes.
    private var asked: Bool { mode == .load || query.split(whereSeparator: { !($0.isLetter || $0.isNumber) }).contains { $0.count > 1 } }

    /// Opened by typing on the home screen: what was typed stands in the field as if it had been typed there, before
    /// anything typed since, as soon as the field is the one that takes the keys.
    private func takeTyped(_ tries: Int = 20) {
        guard !Keys.typed.isEmpty else { return }
        if let sheet = NSApp.keyWindow, sheet.sheetParent != nil, let field = sheet.firstResponder as? NSTextView, field.isFieldEditor {
            field.insertText(Keys.typed, replacementRange: NSRange(location: 0, length: 0))
            field.setSelectedRange(NSRange(location: (field.string as NSString).length, length: 0))
            Keys.typed = ""
        } else if tries > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { takeTyped(tries - 1) }
        } else {
            Keys.typed = ""
        }
    }

    func search() {
        core.send(mode == .lookup ? "search" : "notes", ["query": query]) { reply in
            hits = reply.result?.hits ?? []
            nothing = asked && hits.isEmpty
            selected = 0
        }
    }
    func pick() {
        guard hits.indices.contains(selected) else { return }
        let h = hits[selected]
        if mode == .load { core.send("load_note", ["path": h.path]) }
        else if typing { insert("\(h.words) ([[\(h.link)]])") }
        // A meeting opens here; any other note where notes are edited.
        else if h.folder == "Meetings" {
            // What was only said is found in the transcript, so the meeting opens on that.
            show(h.note ?? h.path, h.note == nil ? "" : h.path)
        } else { openNote(h.path) }
        dismiss()
    }
}

/// Open a note in the app this Mac opens Markdown files with: Obsidian, if that is the one.
func openNote(_ path: String) { NSWorkspace.shared.open(URL(fileURLWithPath: path)) }

/// A view of the transcript: what was said up to the moment of asking.
struct SummaryView: View {
    @EnvironmentObject var core: Core
    let back: () -> Void
    var body: some View {
        let s = core.state.summary
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                Text("Summary").font(.heading(Scale.title))
                Text((s?.upto ?? 0) == 0 ? "Nothing has been said yet."
                     : markdown(all: true).isEmpty ? "No decisions, action items, or questions up to \(s?.until ?? "")."
                     : "What was said up to \(s?.until ?? "").").foregroundStyle(Theme.muted)
                group("Key points", s?.points ?? [])
                group("Decisions", s?.decisions ?? [])
                group("Action items", s?.actions ?? [])
                group("Open questions", s?.questions ?? [])
            }.frame(maxWidth: Scale.column, alignment: .leading).padding(.horizontal, 24).padding(.top, 28).padding(.bottom, 100).frame(maxWidth: .infinity)
        }
        .floatBar {
            Button(action: back) { WithKey("Back to notes", "esc") }.keyboardShortcut(.cancelAction)
            if !markdown().isEmpty { Button("Copy") { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(markdown(), forType: .string) } }
            if s?.more == true { Button("Add what was said since \(s?.until ?? "")") { core.send("summarize") } }
        }
    }

    @ViewBuilder func group(_ name: String, _ lines: [Seg]) -> some View {
        if !lines.isEmpty {
            Text(name).font(.heading(Scale.h3)).padding(.top, 14)
            ForEach(lines) { l in
                HStack(spacing: 14) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(l.text).font(.reading).strikethrough(!l.keep).foregroundStyle(l.keep ? Color.primary : Theme.muted)
                        ByLine(who: l.speaker, at: l.at)
                    }.frame(maxWidth: .infinity, alignment: .leading)
                    Button(l.keep ? "×" : "Undo") { core.send("toggle_keep", ["index": l.index]) }.buttonStyle(.borderless).foregroundStyle(Theme.muted)
                        .help(l.keep ? "Leave this line out of the saved note" : "Put this line back")
                }.padding(.top, 4)
            }
        }
    }

    /// The summary as text, without the lines left out unless `all` are wanted.
    func markdown(all: Bool = false) -> String {
        guard let s = core.state.summary else { return "" }
        var out = ""
        for (name, lines) in [("Key points", s.points ?? []), ("Decisions", s.decisions), ("Action items", s.actions), ("Open questions", s.questions)] {
            let kept = lines.filter { all || $0.keep }
            if kept.isEmpty { continue }
            out += "## \(name)\n\n" + kept.map { "- \($0.text) (\($0.speaker), \($0.at))" }.joined(separator: "\n") + "\n\n"
        }
        return out
    }
}

/// A saved meeting is its Markdown file: edits are written straight back to it.
struct SavedView: View {
    @EnvironmentObject var core: Core
    let path: String
    /// The transcript the meeting opens on; empty when it opens on its note.
    let opensOn: String
    let followUp: () -> Void
    let showPerson: (String?) -> Void
    @State private var text = ""
    @State private var loaded = false
    @State private var renaming = false
    @State private var oldName = ""
    @State private var newName = ""

    /// Who spoke, from the transcript, and where the transcript is (empty when there is none).
    @State private var speakers: [String] = []
    /// The voices nobody has named, and names they may have.
    @State private var unnamed: [Unnamed] = []
    @State private var names: [String] = []
    @State private var justWritten = false
    @State private var transcript = ""
    /// The questions that were asked, and whether the list of them is open.
    @State private var asked: [AskedQuestion] = []
    /// Whether there is a folder of questions and answers: only then is it said how many were asked.
    @State private var keeps = false
    @State private var correcting = PutRight.shown
    @State private var questions = ProcessInfo.processInfo.environment["ELG_SHOW"] == "questions"
    /// True while the transcript is shown in place of the notes.
    @State private var said = false
    /// The note's own view, the lines with a question of the user's that is still open, and the one looked at last.
    @State private var place = NotesPlace()
    @State private var unanswered: [Int] = []
    @State private var looked: Int?
    /// Why there are no written notes has been read and put away.
    @State private var toldWhy = false
    /// What was done a moment ago, said at the lower edge; it goes away by itself.
    @State private var passing: String?
    /// A name that would make two voices one person, while Elg asks about it.
    @State private var joining: Joining?
    private struct Joining { let old: String; let name: String; let ask: Asking }
    /// The file on screen: the note, or its transcript.
    var shown: String { said && !transcript.isEmpty ? transcript : path }

    /// How many words the model has written for this meeting so far; nil when it is not writing.
    var writingWords: Int? {
        guard let w = core.state.writing, w.path == path else { return nil }
        return w.text.split(whereSeparator: { $0.isWhitespace }).count
    }

    /// What the service says of the file on screen: the line above it about the written notes, and what goes with that.
    private var above: SavedNow? {
        guard let saved = core.state.saved, saved.path == shown else { return nil }
        return saved
    }

    /// Why this meeting has no written notes, or when it will have them, in the service's words; nothing once
    /// it has them, or while they are written.
    private var why: String? {
        guard writingWords == nil, !said, let line = above?.notes, !line.isEmpty else { return nil }
        return line
    }

    /// While the notes are written: how far they are and about how long is left.  The service's line; with the
    /// transcript up it has none, and the same words are put together here.
    private var writingLine: String? {
        guard let words = writingWords else { return nil }
        if let line = above?.notes, !line.isEmpty { return line }
        let own = words == 0 ? "Writing the notes: reading the meeting…" : words == 1 ? "Writing the notes: 1 word so far…" : "Writing the notes: \(words) words so far…"
        return core.state.writing?.left.map { "\(own) \($0)" } ?? own
    }

    /// What Elg is doing with this meeting and what it asks about it stand beside the status at the
    /// top right, so that nothing is above the title and nothing moves it.
    @ViewBuilder private var asks: some View {
        if let line = writingLine {
            Text(line).monospacedDigit().foregroundStyle(Theme.muted)
        } else {
            // Notes on their way were asked for with the old labels, and would bring them back.
            ForEach(unnamed) { voice in
                WhoIs(voice: voice, names: names) { who in rename(voice.label, who) }
            }
            // One place for the questions: while one of the user's own is open the chip says so and goes to it.
            if !said, !unanswered.isEmpty {
                HStack(spacing: 8) {
                    Button(action: next) { Text(unanswered.count == 1 ? "One question still open" : "\(unanswered.count) questions still open").fontWeight(.medium).foregroundStyle(Theme.accent) }
                        .buttonStyle(.plain).help((looked != nil && unanswered.contains(where: { $0 != looked })) ? "Next question" : "Look for answers")
                    Button { core.send("leave_questions", ["path": path]) { _ in unanswered = [] } } label: { Image(systemName: "xmark").imageScale(.small).foregroundStyle(Theme.muted) }
                        .buttonStyle(.plain).help("Close").accessibilityLabel("Close")
                }
                .padding(.horizontal, 12).padding(.vertical, 5).background(Theme.accent.opacity(0.12), in: Capsule())
            } else if !said, keeps, !asked.isEmpty {
                Button { loadQuestions { questions = true } } label: {
                    Text(asked.count == 1 ? "One question from the meeting" : "\(asked.count) questions from the meeting").fontWeight(.medium).padding(.horizontal, 12).padding(.vertical, 5).background(Color.primary.opacity(0.07), in: Capsule())
                }.buttonStyle(.plain)
            }
        }
    }

    var body: some View {
        // A note that opens with its own title begins at the window's edge, and its page scrolls away under it.
        let titled = !loaded || text.hasPrefix("# ")
        VStack(alignment: .leading, spacing: 10) {
            // A note that opens with its own title is not given the file's name above it as well.
            if !titled { Text(((path as NSString).lastPathComponent as NSString).deletingPathExtension).font(.heading(Scale.title)).lineLimit(1) }
            // While the notes are being written the file is the model's to finish.
            MarkdownEditor(text: $text, editable: writingWords == nil, justWritten: justWritten, place: place, above: titled ? 22 : 0, titled: true)
                .onChange(of: text) { _, new in if loaded && writingWords == nil { write(new) } }
        }
        .frame(maxWidth: Scale.column).padding(.horizontal, 24).padding(.top, titled ? 0 : 28).frame(maxWidth: .infinity)
        .toolbar { ToolbarItem(placement: .primaryAction) { HStack(spacing: 6) { asks }.font(.small) } }
        .navigationTitle((shown as NSString).lastPathComponent)
        .floatBar {
            Button("All meetings") { showPerson(nil) }
            // What was said has a file of its own; the same button goes there and back.
            if !transcript.isEmpty {
                Button(said ? "Notes" : "Transcript") { said.toggle(); load() }
            }
            // What is done to the note is in one menu, so that the bar holds only where to go from it.
            Menu {
                // For as long as the note is still only what the meeting was, its stop can be undone.
                if above?.can_resume == true {
                    Button("Resume the meeting") { core.send("resume") }
                    Divider()
                }
                // Where nothing was said there is nothing to write them from.
                if core.state.can_write == true, !speakers.isEmpty {
                    Button("Write the notes again") { if said { said = false; load() }; core.send("write_notes", ["path": path]) }.disabled(writingWords != nil)
                }
                Button("Correct a word") { correcting = true }.disabled(writingWords != nil)
                Button("Rename a speaker", action: rename).disabled(speakers.isEmpty)
                Button("Questions from this meeting") { loadQuestions { questions = true } }.disabled(asked.isEmpty)
                Divider()
                Button("Copy the notes", action: copyNotes)
                Button("Open the note") { openNote(shown) }
                Button("Save a copy…", action: download)
                let people = core.state.library?.first { $0.path == path }?.people ?? []
                if !people.isEmpty { Menu("Other meetings with") { ForEach(people, id: \.self) { name in Button(name) { showPerson(name) } } } }
            } label: { Text("Actions").font(.small.weight(.medium)) }
                // The plain style writes the label as it is given; the borderless one, in the Mac's own small letters.
                .menuStyle(.button).buttonStyle(.plain).fixedSize()
            Button("Follow-up", action: followUp).mainButton()
        }
        .overlay(alignment: .bottom) {
            VStack(spacing: 8) {
                // One card at a time: what was asked for with a key, else what Elg has to say of this meeting.
                if let up = core.state.said, up.path == path, !said { SaidList(said: up, pick: { pick($0) }) }
                else if let passing {
                    Text(passing).padding(.horizontal, 14).padding(.vertical, 10).floats(in: RoundedRectangle(cornerRadius: 12))
                        .onAppear { sayAloud(passing) }.id(passing)
                }
                else if let why, !toldWhy {
                    HStack(spacing: 10) {
                        Text(why).frame(maxWidth: .infinity, alignment: .leading)
                        // Where the notes can be had for the asking.
                        if above?.write_now == true { Button("Write them now") { core.send("write_notes", ["path": path]) } }
                        Button("OK") { toldWhy = true }
                    }
                    .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 10)
                    .floats(in: RoundedRectangle(cornerRadius: 12))
                }
            }
            .over(place)
        }
        .onReceive(core.saidKey) { key in
            // What the list of commands asks of this meeting comes the same way.
            if key.hasPrefix("note-") { does(key); return }
            guard !said, writingWords == nil else { return }
            if key == "said" { look() } else if let row = Int(key.suffix(1)) { pick(row - 1) }
        }
        // Another page: what was looked for is no longer wanted.
        .onDisappear { if core.state.said?.path == path { core.send("put_away") } }
        .onAppear {
            place.said = { if !said { look() } }
            transcript = opensOn; said = !opensOn.isEmpty
            load()
        }
        // When the notes are written, show the file as it now is.
        .onChange(of: writingWords == nil) { _, done in
            guard done else { return }
            justWritten = true
            load()
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { justWritten = false }
        }
        .alert(joining?.ask.title ?? "", isPresented: Binding(get: { joining != nil }, set: { if !$0 { joining = nil } }), presenting: joining) { two in
            Button(two.ask.yes) { rename(two.old, two.name, sure: true) }
            // Return, pressed twice after a name, joins nobody.
            Button("Cancel", role: .cancel) {}.keyboardShortcut(.defaultAction)
        } message: { two in Text(two.ask.text) }
        .sheet(isPresented: $correcting) { PutRight(path: path, done: { load() }).environmentObject(core).raisedSheet() }
        .sheet(isPresented: $questions) { QuestionsView(path: path, asked: asked).environmentObject(core).raisedSheet() }
        .sheet(isPresented: $renaming) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Rename a speaker").font(.heading(Scale.h3))
                Picker("Speaker", selection: $oldName) { ForEach(speakers, id: \.self) { Text($0).tag($0) } }
                // Something the chosen voice said, to know whose it is: as the question on the page shows it.
                SaidBy(label: $oldName, unnamed: $unnamed)
                TextField("Their name", text: $newName)
                HStack {
                    Spacer()
                    Button("Cancel") { renaming = false }.keyboardShortcut(.cancelAction)
                    Button("Rename") {
                        renaming = false
                        rename(oldName, newName)
                    }.keyboardShortcut(.defaultAction).mainButton().disabled(newName.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }.font(.small).padding(20).frame(width: 340).raisedSheet()
        }
    }

    /// Look for the answer to the question the cursor is on.
    func look() {
        if let view = place.view { looked = MarkdownEditor.Coordinator.lineAndColumn(view.string, view.selectedRange().location).0 }
        place.ask(core, path: path)
    }
    /// Go to the next question that is still open, and look for its answer.
    func next() {
        guard let line = unanswered.first(where: { $0 > looked ?? -1 }) ?? unanswered.first else { return }
        place.go(to: line)
        look()
    }
    func pick(_ row: Int) {
        place.put(core, row: row, path: path) { load { place.put(core, row: row, path: path) } }
    }

    /// What the list of commands or a key asks of this meeting: what the bar and the menu do.
    func does(_ command: String) {
        switch command {
        case "note-transcript": if !transcript.isEmpty { said.toggle(); load() }
        case "note-rename": if !speakers.isEmpty { rename() }
        case "note-word": if writingWords == nil { correcting = true }
        case "note-copy": copyNotes()
        case "note-open": openNote(shown)
        case "note-download": download()
        case "note-questions": if !asked.isEmpty { loadQuestions { questions = true } }
        case "note-follow-up": followUp()
        default: break
        }
    }
    /// Rename a speaker: the one most likely to want a name is the first who has none yet.
    func rename() {
        oldName = unnamed.first(where: { speakers.contains($0.label) })?.label ?? speakers.first ?? ""
        newName = ""
        renaming = true
    }
    /// The notes go on the clipboard, to send to the others: formatted for whatever shows that, a mail or a
    /// chat, and plain for everything else.
    func copyNotes() {
        core.send("copy_notes", ["path": path]) { reply in
            guard let html = reply.result?.html, let plain = reply.result?.plain else { return }
            let board = NSPasteboard.general
            board.clearContents()
            // Said to be UTF-8: a program handed the bare text reads æ, ø and å as something else.
            board.setString("<meta http-equiv=\"content-type\" content=\"text/html; charset=utf-8\">" + html, forType: .html)
            board.setString(plain, forType: .string)
            pass("Notes copied")
        }
    }
    /// Say what was done, for as long as it takes to read.
    private func pass(_ text: String) {
        passing = text
        DispatchQueue.main.asyncAfter(deadline: .now() + max(3, Double(text.count) / 12)) { if passing == text { passing = nil } }
    }
    /// Give a voice a name.  Where somebody else has that name the two become one person, and Elg asks first.
    private func rename(_ old: String, _ name: String, sure: Bool = false) {
        core.send("rename_speaker", ["path": path, "old": old, "name": name, "sure": sure]) { reply in
            if let ask = reply.result?.ask { joining = Joining(old: old, name: name, ask: ask); return }
            if let done = reply.result?.tell { pass(done) }
            load()
        }
    }

    /// The page goes into its file, unless another program changed that: then theirs is read
    /// in, and a note that was moved or deleted is not put back.
    func write(_ new: String) {
        let file = shown
        core.send("write_saved", ["path": file, "text": new]) { reply in
            guard file == shown else { return }
            if let left = reply.result?.open { unanswered = left }
            if reply.result?.reread == true {
                load()
                core.message = "This note was changed in another program, so I read it in again. Your last edit here isn't in it."
            } else if reply.result?.gone == true {
                loaded = false
                showPerson(nil)
                core.message = "That note was moved or deleted in another program. I haven't put it back."
            }
        }
    }
    func load(then: @escaping () -> Void = {}) {
        loaded = false
        core.send("read_saved", ["path": shown]) { reply in
            text = reply.result?.text ?? ""
            speakers = reply.result?.speakers ?? []
            unnamed = reply.result?.unnamed ?? []
            names = reply.result?.names ?? []
            transcript = reply.result?.transcript ?? ""
            unanswered = reply.result?.open ?? []
            DispatchQueue.main.async { loaded = true; then() }
        }
        loadQuestions()
    }
    func loadQuestions(then: @escaping () -> Void = {}) {
        core.send("questions", ["path": path]) { reply in asked = reply.result?.questions ?? []; keeps = reply.result?.keeps ?? false; then() }
    }
    func download() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = (shown as NSString).lastPathComponent
        if panel.runModal() == .OK, let to = panel.url { try? text.write(to: to, atomically: true, encoding: .utf8) }
    }
}

/// Something the voice chosen in Rename a speaker said.  A view of its own, handed the choice as it is now:
/// the sheet opens the moment the choice is made, and the page's own copy of it is not there yet.
private struct SaidBy: View {
    @Binding var label: String
    @Binding var unnamed: [Unnamed]
    var body: some View {
        if let voice = unnamed.first(where: { $0.label == label }) {
            Text("“\(voice.said)”").italic().foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// Put a name or a word that was heard wrongly right, in this meeting and in later ones.
struct PutRight: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) private var dismiss
    let path: String
    let done: () -> Void
    /// For screenshots in CI: the box is open and filled in.
    static let shown = ProcessInfo.processInfo.environment["ELG_SHOW"] == "word"
    @State private var heard = PutRight.shown ? "tiers" : ""
    @State private var right = PutRight.shown ? "plans" : ""
    @State private var later = true
    /// In how many places the word stands in this meeting.
    @State private var times = 0

    private func blank(_ text: String) -> Bool { text.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Correct a word").font(.heading(Scale.h3))
            TextField("What Elg heard", text: $heard)
            TextField("What it should be", text: $right)
            Text(blank(heard) ? " " : times == 0 ? "Elg didn't hear or write that in this meeting." : times == 1 ? "In one place in this meeting." : "In \(times) places in this meeting.")
                .font(.small).foregroundStyle(Theme.muted)
            Toggle("Do this in later meetings too", isOn: $later)
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Correct it") {
                    core.send("put_right", ["path": path, "old": heard, "name": right, "all": later]) { _ in done() }
                    dismiss()
                }.keyboardShortcut(.defaultAction).mainButton().disabled(times == 0 || blank(right))
            }
        }
        .font(.small).padding(20).frame(width: 340)
        .onAppear(perform: count)
        .onChange(of: heard) { _, _ in count() }
        .onChange(of: right) { _, _ in count() }
    }

    private func count() {
        let (asked, with) = (heard, right)
        guard !blank(asked) else { times = 0; return }
        core.send("word_times", ["path": path, "old": asked, "name": with]) { reply in
            // An answer to what was typed before is no answer to what is typed now.
            if asked == heard && with == right { times = reply.result?.times ?? 0 }
        }
    }
}
