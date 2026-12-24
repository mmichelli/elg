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
    }
}

/// The notes' own view, for a change that is made in them from outside.
final class NotesPlace { weak var view: NSTextView? }

struct SaidList: View {
    @EnvironmentObject var core: Core
    let said: Said
    let pick: (Int) -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(said.title).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
                Button { core.send("put_away") } label: { Image(systemName: "xmark") }.buttonStyle(.borderless).help("None of these").accessibilityLabel("None of these")
            }
            ForEach(Array(said.rows.enumerated()), id: \.offset) { n, row in
                Button { pick(n) } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        Text("\(n + 1)").font(.caption).monospacedDigit().foregroundStyle(.secondary)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(row.text).lineLimit(3).multilineTextAlignment(.leading)
                            Text(row.from).font(.caption).foregroundStyle(.secondary)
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
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))
        .onAppear { speak() }
        .onChange(of: said.title) { speak() }
    }

    /// The keyboard stays in the notes, so what came up is said aloud to somebody who does not see it.
    private func speak() {
        guard let window = NSApp.mainWindow else { return }
        let words = ([said.title] + said.rows.enumerated().map { "\($0 + 1): \($1.text) \($1.from)" }).joined(separator: " ")
        NSAccessibility.post(element: window, notification: .announcementRequested, userInfo: [.announcement: words, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }
}
