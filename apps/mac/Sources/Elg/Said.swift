// What was said, put on the page with a key: a few things to pick from over
// the lower edge, and the change in the notes.  The core says what changes;
// it is made as if the user had typed it, so ⌘Z takes it back.
import AppKit
import SwiftUI

/// What is up: a word on the wait, or things people said.  When `due`, the last thing said is ready to go in.
struct Said: Decodable {
    struct Row: Decodable { let text: String; let from: String }
    let title: String
    let due: Bool
    let rows: [Row]
    /// The saved meeting it is for; nil for the one that is open.
    let path: String?
}

/// The change in the notes: the text from `from` to `to` becomes `with`.
struct SaidEdit: Decodable {
    let from: Int, to: Int, with: String

    /// Where the change goes when the user typed on while the core was asked; nil when they changed that very place.
    func place(in now: NSString, asked was: NSString) -> NSRange? {
        let here = NSRange(location: from, length: to - from)
        if was == now { return here }
        let most = min(was.length, now.length)
        var head = 0, tail = 0
        while head < most, was.character(at: head) == now.character(at: head) { head += 1 }
        while tail < most - head, was.character(at: was.length - 1 - tail) == now.character(at: now.length - 1 - tail) { tail += 1 }
        if from >= was.length - tail { return NSRange(location: from + now.length - was.length, length: to - from) }
        return to <= head ? here : nil
    }

    func put(in view: NSTextView, asked was: String) {
        let now = view.string as NSString
        guard let range = place(in: now, asked: was as NSString), NSMaxRange(range) <= now.length else { return }
        let cursor = view.selectedRange()
        // On an empty line the cursor follows the words; anywhere else it stays by the same ones.
        let empty = range.location == 0 || now.character(at: range.location - 1) == 10
        let follows = cursor.location > range.location || (cursor.location == range.location && empty)
        view.breakUndoCoalescing()
        guard view.shouldChangeText(in: range, replacementString: with) else { return }
        view.textStorage?.replaceCharacters(in: range, with: with)
        view.didChangeText()
        view.breakUndoCoalescing()
        let added = (with as NSString).length
        view.setSelectedRange(follows ? NSRange(location: max(range.location, cursor.location + added - range.length), length: cursor.length) : cursor)
        Motion.added(view, NSRange(location: range.location, length: added))
        sayAloud("Added")
    }
}

/// For somebody who does not see it: the keyboard stays in the notes, so a screen reader would not come upon it.
func sayAloud(_ words: String) {
    guard let window = NSApp.mainWindow else { return }
    NSAccessibility.post(element: window, notification: .announcementRequested, userInfo: [.announcement: words, .priority: NSAccessibilityPriorityLevel.high.rawValue])
}

/// The notes' own view, for a change that is made in them from outside.
final class NotesPlace {
    weak var view: NSTextView?
    /// "Add what was said", chosen in the menu of a right click.
    var said: (() -> Void)?

    /// The key that adds what was said, on the line the cursor is on; `path` is that of a saved meeting.
    func ask(_ core: Core, path: String = "") {
        guard let view else { return }
        let line = MarkdownEditor.Coordinator.lineAndColumn(view.string, view.selectedRange().location).0
        core.send("add_said", ["text": view.string, "line": line, "path": path])
    }

    /// Make the change the core asks for: for the row that was picked, or else for the last thing said.
    /// `reread` is for a saved note that another program changed meanwhile.
    func put(_ core: Core, row: Int?, path: String = "", reread: (() -> Void)? = nil) {
        guard let view else { return }
        let was = view.string
        core.send("said_edit", ["text": was, "index": row ?? 0, "on": row != nil, "path": path]) { [weak view] reply in
            if reply.result?.reread == true { reread?() }
            if let view, let edit = reply.result?.said { edit.put(in: view, asked: was) }
        }
    }

    /// Something `tall` lies over the notes' lower edge now, or nothing any more (0): the page
    /// glides just far enough for the cursor's line to stay in sight.
    func makeRoom(_ tall: CGFloat) {
        guard let view, let scroll = view.enclosingScrollView, let layout = view.layoutManager, let container = view.textContainer else { return }
        let room = tall == 0 ? 0 : tall + Self.belowTheList
        guard scroll.contentInsets.bottom != room else { return }
        scroll.automaticallyAdjustsContentInsets = false
        scroll.contentInsets.bottom = room
        let clip = scroll.contentView
        var top = clip.bounds.origin.y
        if room > 0 {
            let text = view.string as NSString
            let at = min(view.selectedRange().location, text.length)
            let glyphs = layout.glyphRange(forCharacterRange: text.lineRange(for: NSRange(location: at, length: 0)), actualCharacterRange: nil)
            // An empty last line has no letters to measure.
            let line = glyphs.length == 0 ? layout.extraLineFragmentRect : layout.boundingRect(forGlyphRange: glyphs, in: container)
            top = max(top, line.maxY + view.textContainerOrigin.y + 8 - (clip.bounds.height - room))
        } else {
            top = max(0, min(top, view.frame.height - clip.bounds.height))
        }
        guard top != clip.bounds.origin.y else { return }
        NSAnimationContext.runAnimationGroup { how in
            how.duration = Motion.moves ? 0.22 : 0
            clip.animator().setBoundsOrigin(NSPoint(x: clip.bounds.origin.x, y: top))
        } completionHandler: { scroll.reflectScrolledClipView(clip) }
    }
    /// From the list to the window's lower edge: the bar, and the air around it.
    static let belowTheList: CGFloat = 84

    /// The cursor to the end of a line, and the line into sight.
    func go(to line: Int) {
        guard let view else { return }
        let text = view.string as NSString
        var at = 0
        for _ in 0..<line { at = NSMaxRange(text.lineRange(for: NSRange(location: at, length: 0))) }
        var end = 0
        text.getLineStart(nil, end: nil, contentsEnd: &end, for: NSRange(location: at, length: 0))
        view.setSelectedRange(NSRange(location: end, length: 0))
        view.scrollRangeToVisible(NSRange(location: end, length: 0))
        view.window?.makeFirstResponder(view)
    }
}

/// How many of the user's own questions in a saved meeting are open, and the way to their answers.
struct OpenQuestions: View {
    let count: Int, more: Bool
    let look: () -> Void, leave: () -> Void
    var body: some View {
        HStack(spacing: 10) {
            Text(count == 1 ? "One of your questions is still open." : "\(count) of your questions are still open.")
            Button(more ? "Next question" : "Look for answers", action: look).buttonStyle(.borderless)
            Button(action: leave) { Image(systemName: "xmark").foregroundStyle(.secondary) }.buttonStyle(.borderless).help("Close").accessibilityLabel("Close")
        }
        .padding(.horizontal, 14).padding(.vertical, 8)
        .floats(in: RoundedRectangle(cornerRadius: 12))
    }
}

extension View {
    /// Stands over the lower edge of these notes, above the bar; the line that is written on stays clear of it.
    func over(_ place: NotesPlace) -> some View {
        background(GeometryReader { room in
            Color.clear.onAppear { place.makeRoom(room.size.height) }.onChange(of: room.size.height) { _, tall in place.makeRoom(tall) }
        })
        .frame(maxWidth: Scale.column).padding(.horizontal, 24).padding(.bottom, NotesPlace.belowTheList)
    }
}

struct SaidList: View {
    @EnvironmentObject var core: Core
    let said: Said
    let pick: (Int) -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(said.title).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
                Button { core.send("put_away") } label: { Image(systemName: "xmark").foregroundStyle(.secondary) }.buttonStyle(.borderless).help("None of these").accessibilityLabel("None of these")
            }
            ForEach(Array(said.rows.enumerated()), id: \.offset) { n, row in
                Button { pick(n) } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
// The whole key: a bare number would be typed.
                        Text("\u{2318}\(n + 1)").font(.small).monospacedDigit().foregroundStyle(.secondary)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(row.text).lineLimit(3).multilineTextAlignment(.leading)
                            Text(row.from).font(.small).foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.vertical, 3).contentShape(Rectangle())
                }
                .buttonStyle(.plain).help("⌘\(n + 1)")
            }
        }
        .focusable(false)
        .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 8)
        .floats(in: RoundedRectangle(cornerRadius: 12))
        .onAppear { speak() }
        .onChange(of: said.title) { speak() }
    }

    private func speak() {
        sayAloud(([said.title] + said.rows.enumerated().map { "\($0 + 1): \($1.text) \($1.from)" }).joined(separator: " "))
    }
}
