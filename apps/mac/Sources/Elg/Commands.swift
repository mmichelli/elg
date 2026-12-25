// The keys and the command palette.  Which key does what is the core's to
// say: it reads the keymap file the user can change.
import AppKit
import SwiftUI

/// One or two keys after each other, and the command they run.
struct KeyBinding: Decodable { let keys: [String]; let command: String }
/// A command that can be used now, with its key as a button shows it; `note` where it is done to the saved meeting on screen.
struct Command: Decodable, Identifiable { let id: String; let title: String; let key: String; var note: Bool? }

/// Turns key presses into commands, before any field or button sees them.
final class Keys: ObservableObject {
    @Published private(set) var shown: [String: String] = [:]
    private var bindings: [KeyBinding] = []
    private var first: String?
    private var monitor: Any?
    /// The keys of the editor the user chose, in the notes.
    let editing = Editing()
    /// Asked when a letter or figure is typed where nothing is written: true where Search opens with it, as on the home screen.
    var opensSearch: () -> Bool = { false }
    /// What was typed to open Search, until its field has taken it, so that the letters that follow all arrive.
    static var typed = ""

    func take(_ result: ReplyResult) {
        bindings = result.keys ?? []
        shown = result.shown ?? [:]
        first = nil
    }

    func listen(_ run: @escaping (String) -> Void) {
        guard monitor == nil else { return }
        editing.run = run
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            return self.take(event, run)
        }
    }

    /// Nil when the key was taken: by the chosen editor's keys in the notes, or by a command.
    private func take(_ event: NSEvent, _ run: @escaping (String) -> Void) -> NSEvent? {
        // Where Return answers Cancel, as before two voices become one person, so does Escape: a button has one key.
        if event.keyCode == 53, let ask = event.window, ask.sheetParent != nil, let cancel = ask.defaultButtonCell, cancel.title == "Cancel" {
            cancel.performClick(nil)
            return nil
        }
        // A sheet or a panel over the window has keys of its own.
        guard let window = event.window, window.attachedSheet == nil, window.sheetParent == nil, !(window is NSPanel),
              let key = Keys.name(event) else { return event }
        // A key that waited for the core's answer is looked at again, then goes where it was going.
        let again: (NSEvent) -> Void = { [weak self] waited in if let self, let passed = self.take(waited, run) { passed.window?.sendEvent(passed) } }
        // The list that is up has its numbers; Escape is for Vim first.
        if first == nil, key != "escape", onList(key, run) { return nil }
        if first == nil, editing.press(event, named: key, again: again) { return nil }
        if first == nil, onList(key, run) { return nil }
        if press(key, run) { return nil }
        // A letter or figure typed where nothing is written, as on the home screen: Search opens with it.
        if !(window.firstResponder is NSText), event.modifierFlags.intersection([.command, .control, .option]).isEmpty,
           let sign = event.characters, sign.count == 1, let letter = sign.first, letter.isLetter || letter.isNumber, opensSearch() {
            Keys.typed += sign
            return nil
        }
        return event
    }

    /// The keys of the list of what was said, while it is up: a number picks, Escape puts it away.
    private func onList(_ key: String, _ run: (String) -> Void) -> Bool {
        guard let said = editing.core?.state.said else { return false }
        if key == "escape" { run("said-away"); return true }
        guard let row = said.rows.indices.first(where: { key == "cmd+\($0 + 1)" }) else { return false }
        run("said-\(row + 1)")
        return true
    }

    /// True if the key was a command's, or on its way to one.
    private func press(_ key: String, _ run: (String) -> Void) -> Bool {
        let keys = (first.map { [$0] } ?? []) + [key]
        let wasWaiting = first != nil
        first = nil
        if let whole = bindings.first(where: { $0.keys == keys }) { run(whole.command); return true }
        if !wasWaiting, bindings.contains(where: { $0.keys.count > 1 && $0.keys[0] == key }) { first = key; return true }
        return wasWaiting
    }

    private static let named: [UInt16: String] = [
        36: "enter", 76: "enter", 49: "space", 48: "tab", 53: "escape", 51: "backspace", 117: "delete",
        126: "up", 125: "down", 123: "left", 124: "right", 115: "home", 119: "end", 116: "pageup", 121: "pagedown",
        122: "f1", 120: "f2", 99: "f3", 118: "f4", 96: "f5", 97: "f6", 98: "f7", 100: "f8", 101: "f9", 109: "f10", 103: "f11", 111: "f12",
    ]

    /// The key as the keymap file has it: "ctrl+alt+shift+cmd+p", in that order.
    private static func name(_ event: NSEvent) -> String? {
        guard let key = named[event.keyCode] ?? event.characters(byApplyingModifiers: [])?.lowercased(), !key.isEmpty else { return nil }
        let held: [(NSEvent.ModifierFlags, String)] = [(.control, "ctrl+"), (.option, "alt+"), (.shift, "shift+"), (.command, "cmd+")]
        return held.filter { event.modifierFlags.contains($0.0) }.map(\.1).joined() + key
    }
}

/// Everything that can be done now, found by typing.
struct PaletteView: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) var dismiss
    /// A saved meeting is on screen: the key that adds what was said works there too.
    let saved: Bool
    let pick: (String) -> Void
    @State private var query = ""
    @State private var found: [Command] = []
    /// Nothing fits what was typed.
    @State private var nothing = false
    @State private var selected = 0
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Image(systemName: "magnifyingglass").foregroundStyle(Theme.muted)
                TextField("What do you want to do?", text: $query).textFieldStyle(.plain).font(.reading).focused($focused).onSubmit(run)
                Button("Esc") { dismiss() }.keyboardShortcut(.cancelAction)
            }.padding(14)
            Divider()
            ScrollViewReader { proxy in
                List(Array(found.enumerated()), id: \.element.id) { i, c in
                    HStack {
                        Text(c.title)
                        Spacer()
                        Text(c.key).font(.small).foregroundStyle(Theme.muted)
                    }
                    .padding(.vertical, 4)
                    // A line under the last of what is done to the saved meeting on screen: after it come the other commands.
                    .overlay(alignment: .bottom) { if ends(i) { Divider().offset(y: 4) } }
                    .contentShape(Rectangle())
                    .listRowBackground(i == selected ? Theme.accent.opacity(0.18) : Color.clear)
                    .onTapGesture { selected = i; run() }
                    .id(i)
                }
                .listStyle(.plain)
                .overlay(alignment: .topLeading) { if nothing { NothingFound() } }
                .onChange(of: selected) { _, new in proxy.scrollTo(new) }
            }
        }
        .font(.small)
        .frame(width: 520, height: 420)
        .onAppear { focused = true; search() }
        .onChange(of: query) { _, _ in search() }
        .onKeyPress(.downArrow) { selected = min(selected + 1, max(found.count - 1, 0)); return .handled }
        .onKeyPress(.upArrow) { selected = max(selected - 1, 0); return .handled }
    }

    /// Whether row `i` is the last of what is done to the saved meeting on screen, with other commands after it.
    private func ends(_ i: Int) -> Bool {
        found.indices.contains(i + 1) && found[i].note == true && found[i + 1].note != true
    }

    private func search() {
        core.send("commands", ["query": query, "on": saved]) { reply in
            found = reply.result?.commands ?? []
            nothing = found.isEmpty
            selected = 0
        }
    }

    private func run() {
        guard found.indices.contains(selected) else { return }
        pick(found[selected].id)
        dismiss()
    }
}
