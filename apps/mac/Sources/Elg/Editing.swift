// The notepads answering to the keys the user chose: VS Code's, Vim's or
// Emacs'.  What a key does is the core's to say; this asks it about the keys
// it wants, and puts the answer in.  Every other key is the editor's own.
import AppKit

/// The keys the core wants to be asked about; with `typing`, also every letter, Return and Backspace.
struct EditorKeys: Decodable { let wants: [String]; let typing: Bool; let mode: String }

/// What a key did: the text from `from` to `to` is now `with`, and the selection runs from `anchor` to the cursor `at`.
struct KeyEdit: Decodable { let from: Int?; let to: Int?; let with: String?; let anchor: Int; let at: Int; let then: String? }

final class Editing {
    weak var core: Core?
    /// Run a command of the app's own: Vim's `:` and Emacs' Alt+X ask for all of them.
    var run: (String) -> Void = { _ in }
    /// The core is being asked about a key: those pressed meanwhile wait their turn.
    private var asking = false
    private var held: [NSEvent] = []
    /// The selection as it was left, when its cursor is at the start.
    private var backward: NSRange?

    /// Take a key press in a notepad.  False when it is not for the core.
    func press(_ event: NSEvent, named key: String, again: @escaping (NSEvent) -> Void) -> Bool {
        guard let core, !core.stopped, let editor = core.state.editor,
              let view = event.window?.firstResponder as? NSTextView, view.isEditable, view.delegate is MarkdownEditor.Coordinator, !view.hasMarkedText() else { return false }
        if asking { held.append(event); return true }
        guard let name = Editing.wanted(event, key, editor) else { return false }
        let range = view.selectedRange()
        let (anchor, at) = backward == range ? (NSMaxRange(range), range.location) : (range.location, NSMaxRange(range))
        asking = true
        core.send("edit_key", ["text": view.string, "anchor": anchor, "at": at, "key": name]) { [weak self, weak view] reply in
            guard let self else { return }
            self.asking = false
            if let view, let edit = reply.result?.edit { self.put(edit, in: view) }
            // Vim had nothing to leave: it is for the list that is up.  The Mac itself would offer to finish the word.
            else if key == "escape" { if core.state.said != nil { self.run("said-away") } }
            else { event.window?.sendEvent(event) }
            // The keys that waited, in the order they were pressed.
            while !self.asking, !self.held.isEmpty { again(self.held.removeFirst()) }
        }
        return true
    }

    /// The name the core knows the key by, if it wants it.
    private static func wanted(_ event: NSEvent, _ key: String, _ editor: EditorKeys) -> String? {
        if editor.wants.contains(key) { return key }
        let flags = event.modifierFlags
        let held: [(NSEvent.ModifierFlags, String)] = [(.control, "ctrl+"), (.option, "alt+"), (.command, "cmd+")]
        let chord = held.filter { flags.contains($0.0) }.map(\.1).joined()
        if !chord.isEmpty {
            // Alt+< is Alt+Shift+, on some keyboards: the sign the key types with Shift counts too.
            if let sign = event.charactersIgnoringModifiers, sign.count == 1, sign.rangeOfCharacter(from: .alphanumerics) == nil, editor.wants.contains(chord + sign) { return chord + sign }
            // Option alone only chooses the sign, as for [ and { on many keyboards: that is typing.
            guard chord == "alt+" else { return nil }
        }
        guard editor.typing else { return nil }
        if key == "enter" || key == "backspace" { return key }
        // Arrows and function keys come as private signs: they are not typing.
        guard let typed = event.characters, typed.count == 1, let sign = typed.unicodeScalars.first,
              sign.value >= 0x20, sign.value != 0x7F, !(0xF700...0xF8FF).contains(sign.value) else { return nil }
        return typed
    }

    private func put(_ edit: KeyEdit, in view: NSTextView) {
        if let from = edit.from, let to = edit.to, let with = edit.with {
            let length = (view.string as NSString).length
            let range = NSRange(location: min(from, length), length: max(0, min(to, length) - min(from, length)))
            view.breakUndoCoalescing()
            if view.shouldChangeText(in: range, replacementString: with) {
                view.textStorage?.replaceCharacters(in: range, with: with)
                view.didChangeText()
            }
        }
        switch edit.then {
        case "undo": view.undoManager?.undo()
        case "redo": view.undoManager?.redo()
        case "palette": run("palette")
        default:
            let length = (view.string as NSString).length
            let (anchor, at) = (min(edit.anchor, length), min(edit.at, length))
            let range = NSRange(location: min(anchor, at), length: abs(at - anchor))
            view.setSelectedRange(range)
            backward = at < anchor ? range : nil
            view.scrollRangeToVisible(NSRange(location: at, length: 0))
        }
    }
}
