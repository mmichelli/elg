// The Mac app draws what the shared Rust core tells it.  The core runs as a
// helper process inside the app bundle and is spoken to over its standard
// input and output, one JSON object per line.  No network is involved.
import Combine
import Foundation
import SwiftUI

struct Seg: Decodable, Identifiable, Equatable {
    let index: Int; let at: String; let speaker: String; let text: String; let kind: String; let keep: Bool
    var id: Int { index }
}
struct SummaryState: Decodable {
    let upto: Int; let until: String; let more: Bool
    let points: [Seg]?; let decisions: [Seg]; let actions: [Seg]; let questions: [Seg]
}
struct SavedMeeting: Decodable, Identifiable, Hashable {
    let path: String; let title: String; let date: String; var day: String?; var people: [String]?
    var id: String { path }
}
/// The notes of a saved meeting while the model on this Mac is writing them, and about how long is left, as "About 3 minutes left."
struct Writing: Decodable { let path: String; let text: String; var left: String? }
/// A saved meeting whose notes could not be written, and why.
struct Unwritten: Decodable { let path: String; let why: String }
/// The saved meeting read last.  `notes` is what is said above it of its written notes ("" for nothing);
/// with `write_now` they can be had for the asking, and with `can_resume` its stop can still be undone.
struct SavedNow: Decodable { let path: String; let notes: String; var write_now: Bool?; var can_resume: Bool? }
/// Saved meetings whose notes are written when the model for it has arrived, and what to say of them.
struct Waiting: Decodable { let paths: [String]; let said: String }
/// A meeting from the calendar, and what the calendar says is on now and next.
struct CalendarEvent: Decodable, Equatable { let title: String; let time: String; let people: [String] }
struct CalendarState: Decodable { var now: CalendarEvent?; var next: CalendarEvent? }
/// Which side is heard: "now", "before" or "not_yet"; no call when it is not listened to.  `sides` is each side
/// as it is drawn while Elg listens: its name, its ring ("filled", "whole" or "dotted") and what is said of it
/// on hover and to VoiceOver, so that the app decides neither the ring nor the words.
struct Hearing: Decodable, Equatable {
    let you: String; let call: String?; let room: Bool
    var sides: [Side]?
    struct Side: Decodable, Equatable { let name: String; let ring: String; let says: String }
}
/// An action item nobody has ticked, from the newest note that has it.
struct ToDo: Decodable, Identifiable { let key: String; let who: String; let what: String; let mine: Bool; let done: Bool; let path: String; let title: String; let day: String; var id: String { key } }
/// A voice in a saved meeting without a name, and something it said.
struct Unnamed: Decodable, Identifiable { let label: String; let said: String; var id: String { label } }
struct Speaking: Decodable { let name: String; let now: Bool; let since: Double? }
/// What somebody is in the middle of saying: shown under the transcript until their turn is finished.
struct Saying: Decodable { let speaker: String; let text: String }
struct Person: Decodable, Identifiable { let name: String; let meetings: Int; var id: String { name } }
struct AppState: Decodable {
    var phase: String = "none"
    var title: String?
    /// The meeting's mode, chosen before Start: everyone in the room, or a call.
    var in_room: Bool?
    var notes: String?
    var notes_from: Int?
    var notes_rev: Int?
    var ticks_made: Int?
    var elapsed: String?
    var has_engine: Bool?
    var models: String?
    var can_get_models: Bool?
    var missing_models: Bool?
    /// What the button that fetches them says.
    var to_fetch: String?
    var calendar: CalendarState?
    var offer_on_call: Bool?
    /// A newer version of Elg, as "0.4.0", and the page to get it from.
    var newer: String?
    var download: String?
    /// "Update now" can install it, what it waits for while something is in the way, or it is downloading.
    var can_update: Bool?
    var update_waits: String?
    var updating: Bool?
    var can_write: Bool?
    /// What the home screen says where something of the meetings leaves this Mac; nothing where all of it stays.
    var leaves: String?
    /// What Settings says of it before anything else, a line for each.
    var what_leaves: [String]?
    /// While the download runs, what the button that started it says; and why it stopped, for as long as it stands still.
    var downloading: String?
    var download_stopped: String?
    /// The saved meeting read last, with what is said of its written notes.
    var saved: SavedNow?
    var writing: Writing?
    /// Once stopped: the minutes still to be transcribed, 0 for the last seconds.
    var left: Int?
    var unwritten: Unwritten?
    var waiting: Waiting?
    var people: [String]?
    var everyone: [Person]?
    var speaking: Speaking?
    var known_voices: [String]?
    /// The words the user has put right: as each was heard, and as it should be.
    var words: [HeardWord]?
    /// Which side the engine hears, while recording.
    var hears: Hearing?
    /// What is still to do from the last month's meetings, yours first.
    var todo: [ToDo]?
    var segments: [Seg]?
    var saying: [Saying]?
    var summary: SummaryState?
    var library: [SavedMeeting]?
    var vault: String?
    /// The questions in the vault that nobody has answered yet.
    var open_questions: [OpenQuestion]?
    /// The keys the notepad asks the core about.
    var editor: EditorKeys?
    /// The answer to a question that was just asked, while it is up.
    var answer: Answer?
    /// The answers the user asked for with a key, or that Elg is listening for the question.
    var answers: Answers?
    /// What the key that adds what was said has up.
    var said: Said?
    /// Whether to offer a folder for questions and answers.
    /// Whose colours to wear: "" is Elg's, "computer" the Mac's.
    var colours: String?
    /// The meeting came back stopped: Elg ended while it was recording.
    var cut_off: Bool?
    /// How much of the models is here while they download, as "350 MB".
    var downloaded: String?
}
/// A question from the vault that was just asked, the first line of its answer, and where that is.
struct Answer: Decodable { let question: String; let text: String; let path: String; let link: String }
/// The list the user asked for: the answers that fit what was just said, the best first, and
/// which is chosen.  While `listening`, somebody is still asking or it is not written out yet.
struct Answers: Decodable {
    struct Found: Decodable { let question: String; let text: String }
    let listening: Bool
    let chosen: Int
    let found: [Found]
}
/// A piece of a note's line as it is shown: without the Markdown marks.
struct Run: Decodable { let text: String; let bold: Bool }
struct Hit: Decodable, Identifiable {
    let path: String; let title: String; let link: String; let folder: String; let words: String; let shown: [Run]; let done: Bool?; let modified: Double
    /// When the line was only said: the note of that meeting.  `path` is then its transcript.
    let note: String?
    /// One file may answer several questions, each with a link of its own.
    var id: String { path + link }
}
struct HeardWord: Decodable, Identifiable { let heard: String; let right: String; var id: String { heard } }
/// What Elg asks before it does something that cannot be undone, and the answer that does it.
struct Asking: Decodable { let title: String; let text: String; let yes: String }
struct ReplyResult: Decodable { var ask: Asking?; var tell: String?; var times: Int?; var keeps: Bool?; var unnamed: [Unnamed]?; var names: [String]?; var welcome: Bool?; var reread: Bool?; var gone: Bool?; var hits: [Hit]?; var questions: [AskedQuestion]?; var text: String?; var saved: String?; var renamed: Int?; var writer: WrittenBy?; var has_key: Bool?; var has_speech_key: Bool?; var speakers: [String]?; var transcript: String?; var transcriber: Transcriber?; var inputs: [String]?; var keys: [KeyBinding]?; var shown: [String: String]?; var wrong: [String]?; var commands: [Command]?; var path: String?; var edit: KeyEdit?; var said: SaidEdit?; var open: [Int]?; var html: String?; var plain: String? }
struct Reply: Decodable {
    var id: Int?; var ok: Bool?; var error: String?; var event: String?; var state: AppState?; var result: ReplyResult?
    /// With the event "welcome": the welcome page as it is now, or nothing once it has been left.
    var welcome: Welcome?
    /// With the event "said": something to tell the user once.  With "tip": an offer to show lightly.
    var text: String?
    /// With the event "said": which remark it is, such as "unheard" for a side that is not heard at all.
    var about: String?
}

final class Core: ObservableObject {
    @Published var state = AppState() { willSet { Theme.elg = newValue.colours != "computer" } }
    @Published var message: String?
    /// An offer, shown lightly in the corner of the meeting; it goes away by itself.
    @Published var tip: String?
    private var tipTurn = 0
    /// For the page of a saved meeting: the key that adds what was said, the list's own, and what the list of commands asks of that page.
    let saidKey = PassthroughSubject<String, Never>()
    /// The welcome page, while it is the one to show; `welcoming` before it is first told.
    @Published var welcome: Welcome?
    @Published var welcoming = false
    /// True once the core has stopped by itself: from then on the notes typed are kept in `rescue`.
    @Published var stopped = false
    static let rescue = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Elg/unsaved-notes.md")
    /// Earlier meetings ticked on the home screen, for the next one to follow.
    @Published var picked: [String] = []
    let keys = Keys()
    private var quitting = false
    /// The one Core, for the app's delegate, which is asked about quitting.
    static weak var shared: Core?
    private var cutOffSaid = false
    /// Quit was asked for while notes were being written: the app ends once they are.
    var quitWhenWritten = false

    private var process: Process?
    private var input: FileHandle?
    private var buffer = Data()
    private var nextId = 1
    private var waiting: [Int: (Reply) -> Void] = [:]

    init() {
        keys.editing.core = self
        Core.shared = self
        // Writing to a core that has stopped must fail quietly, not end the app.
        signal(SIGPIPE, SIG_IGN)
        let p = Process()
        let env = ProcessInfo.processInfo.environment
        p.executableURL = env["ELG_SERVICE"].map { URL(fileURLWithPath: $0) }
            ?? Bundle.main.url(forAuxiliaryExecutable: "elg-service")
            ?? Bundle.main.bundleURL.appendingPathComponent("elg-service")
        let stdin = Pipe(), stdout = Pipe()
        p.standardInput = stdin
        p.standardOutput = stdout
        stdout.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            if data.isEmpty { handle.readabilityHandler = nil; return }   // the core has closed its end
            DispatchQueue.main.async { self?.receive(data) }
        }
        p.terminationHandler = { [weak self] _ in
            DispatchQueue.main.async {
                guard let self, !self.quitting else { return }
                self.stopped = true
                self.stayAwake(false)
                self.message = "Part of Elg has stopped, so it isn't listening any more. What you type is kept in \(Core.rescue.path). Restart Elg to carry on with this meeting."
            }
        }
        do {
            try p.run()
            process = p
            input = stdin.fileHandleForWriting
        } catch {
            message = "Elg couldn't start. Installing it again may help. (\(error.localizedDescription))"
        }
        let vault = UserDefaults.standard.string(forKey: "vault")
        // Asked first: whether the welcome page is the one to show.
        send("welcome", ["data_dir": Core.data.path, "path": Core.documents.path, "engine": Core.engine, "all": vault != nil, "paths": Locale.preferredLanguages + [Locale.current.identifier]]) { [weak self] reply in self?.welcoming = reply.result?.welcome == true }
        if let vault { open(vault: vault) } else { loadKeys() }
    }

    deinit { quitting = true; process?.terminate() }

    /// Keep the notes somewhere safe when the core is no longer there to keep them.
    /// Notes kept while the core was gone, handed back once: the file is removed.
    func takeKept() -> String? {
        guard let text = try? String(contentsOf: Core.rescue, encoding: .utf8) else { return nil }
        try? FileManager.default.removeItem(at: Core.rescue)
        return text
    }

    func keep(_ notes: String) {
        guard stopped else { return }
        try? FileManager.default.createDirectory(at: Core.rescue.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? notes.write(to: Core.rescue, atomically: true, encoding: .utf8)
    }

    private func receive(_ data: Data) {
        buffer.append(data)
        while let nl = buffer.firstIndex(of: 0x0A) {
            let line = buffer.subdata(in: buffer.startIndex..<nl)
            buffer.removeSubrange(buffer.startIndex...nl)
            guard let reply = try? JSONDecoder().decode(Reply.self, from: line) else { continue }
            if var s = reply.state {
                // The large parts come only when they are others than before.
                s.library = s.library ?? state.library; s.everyone = s.everyone ?? state.everyone; s.todo = s.todo ?? state.todo
                s.segments = s.segments ?? state.segments; s.summary = s.summary ?? state.summary; s.words = s.words ?? state.words
                state = s
                stayAwake(s.phase == "recording" || (s.phase == "stopped" && s.left != nil))
            }
            if reply.ok == false, let e = reply.error { message = e }
            if reply.event == "welcome" { welcome = reply.welcome; welcoming = reply.welcome != nil }
            if reply.event == "said", let text = reply.text {
                message = text
                // The two remarks a person must not miss are a notification as well when Elg is not in front:
                // that one side is not heard at all, and that Elg no longer hears the meeting.
                if reply.about == "unheard" || reply.about == "not_listening", !NSApp.isActive { Calls.say(text) }
            }
            if reply.event == "tip", let text = reply.text {
                tip = text
                tipTurn += 1
                let turn = tipTurn
                DispatchQueue.main.asyncAfter(deadline: .now() + 9) { [weak self] in if self?.tipTurn == turn { self?.tip = nil } }
            }
            // The update is downloaded and checked; it installs once this app has quit.
            if reply.event == "update_installing" { NSApplication.shared.terminate(nil) }
            if state.cut_off == true && !cutOffSaid {
                cutOffSaid = true
                message = "Elg closed while listening, so the meeting stopped there. Press Resume to carry on."
            }
            if quitWhenWritten && state.writing == nil { quitWhenWritten = false; NSApplication.shared.reply(toApplicationShouldTerminate: true) }
            if let id = reply.id, let done = waiting.removeValue(forKey: id) { done(reply) }
        }
    }

    /// Held while Elg listens and until the transcript has caught up: the Mac does not go to sleep on a meeting.
    private var awake: NSObjectProtocol?
    private func stayAwake(_ on: Bool) {
        if on, awake == nil { awake = ProcessInfo.processInfo.beginActivity(options: .userInitiated, reason: "Elg is taking notes of a meeting") }
        if !on, let held = awake { ProcessInfo.processInfo.endActivity(held); awake = nil }
    }

    /// Tell the core what the notes are; returns the number of that request.
    /// `line` is the notepad line the cursor is on (nothing is noted there); `seen` is how
    /// many of the moments beside items the editor had shown (`ticks_made`) when it was typed.
    func sendNotes(_ text: String, line: Int?, seen: Int) -> Int {
        let id = nextId
        send("set_notes", ["text": text, "line": line.map { $0 as Any } ?? NSNull(), "seen_ticks": seen])
        return id
    }

    func send(_ cmd: String, _ args: [String: Any] = [:], then: ((Reply) -> Void)? = nil) {
        var body = args
        body["cmd"] = cmd
        // The tip is about this key: once it is pressed, the tip has done its work.
        if cmd == "add_said", tip != nil { tip = nil }
        body["id"] = nextId
        if let then { waiting[nextId] = then }
        nextId += 1
        guard !stopped, let input, var data = try? JSONSerialization.data(withJSONObject: body) else { return }
        data.append(0x0A)
        try? input.write(contentsOf: data)
    }

    /// Quit once the notes being written are done; at once when none are.
    func quitOnceWritten() {
        if state.writing == nil { NSApplication.shared.reply(toApplicationShouldTerminate: true); return }
        quitWhenWritten = true
        NSApplication.shared.hide(nil)
    }

    /// The app's own folder, and an engine the user chose in place of the app's own.
    private static let data = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Elg")
    private static var engine: String { ProcessInfo.processInfo.environment["ELG_ENGINE"] ?? UserDefaults.standard.string(forKey: "engine") ?? "" }
    /// Where notes go for somebody who has no folder in mind.
    private static let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("Elg")

    /// The folder the welcome page offers, made now.
    func useDocuments() {
        do {
            try FileManager.default.createDirectory(at: Core.documents, withIntermediateDirectories: true)
            open(vault: Core.documents.path)
        } catch { message = "I can't use that folder. Choose another one. (\(error.localizedDescription))" }
    }

    func open(vault: String) {
        send("open", ["data_dir": Core.data.path, "vault": vault, "engine": Core.engine]) { reply in
            if reply.ok == true { UserDefaults.standard.set(vault, forKey: "vault") }
        }
        loadKeys()
    }

    /// The keys from the user's keymap file; also read when the app comes forward, as it may have been changed.
    func loadKeys() {
        send("keymap") { [weak self] reply in
            guard let self, let result = reply.result else { return }
            self.keys.take(result)
            if let first = result.wrong?.first, first != self.wrongKey { self.message = "A line in your shortcuts file was skipped (\(first)). The rest is used." }
            self.wrongKey = result.wrong?.first
        }
    }
    private var wrongKey: String?

    func chooseVault() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Use this folder"
        panel.message = "Choose the folder your notes go in"
        if panel.runModal() == .OK, let url = panel.url { open(vault: url.path) }
    }
}

/// The lookup key works from any app: ⌘⇧Space brings Elg forward
/// with the vault window open.
import Carbon.HIToolbox

enum GlobalHotKey {
    static var action: (() -> Void)?
    private static var registered = false

    static func register() {
        if registered { return }
        registered = true
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
            DispatchQueue.main.async { GlobalHotKey.action?() }
            return noErr
        }, 1, &spec, nil, nil)
        var ref: EventHotKeyRef?
        let id = EventHotKeyID(signature: OSType(0x4E_54_4B_52), id: 1)
        RegisterEventHotKey(UInt32(kVK_Space), UInt32(cmdKey | shiftKey), id, GetApplicationEventTarget(), 0, &ref)
    }
}
