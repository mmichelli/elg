// Markdown shown formatted while you type.  The text stays plain Markdown;
// this only changes how it looks.  Markers (##, **) are hidden except on the
// line the cursor is on.  Bullets and boxes are drawn (NoteMark.swift).
import SwiftUI
import AppKit

struct MarkdownEditor: NSViewRepresentable {
    @Binding var text: String
    var editable = true
    /// The next text put in is notes that have just been written: they come in line by line.
    var justWritten = false
    /// Told which view the text is in, for a change made from outside.
    var place: NotesPlace? = nil
    /// Told the line the cursor is on (counted from 0), or nil when the editor is not focused.
    var onLine: ((Int?) -> Void)? = nil
    /// Room above the first line that scrolls away with it, for a page that begins at the window's edge.
    var above: CGFloat = 0
    /// The first line is the title of a saved meeting.
    var titled = false

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NoteView.scrolling(context.coordinator)
        scroll.drawsBackground = false
        scroll.hasHorizontalScroller = false
        // The older style's track is a white strip on Elg's ground.
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        guard let view = scroll.documentView as? NoteView else { return scroll }
        view.delegate = context.coordinator
        place?.view = view
        view.place = place
        view.setAccessibilityLabel("Notes")
        view.drawsBackground = false
        view.isRichText = false
        view.allowsUndo = true
        view.isAutomaticQuoteSubstitutionEnabled = false
        view.isAutomaticDashSubstitutionEnabled = false
        view.above = above
        view.titled = titled
        // The words start at the same left edge as the title above them.
        view.textContainer?.lineFragmentPadding = 0
        view.string = text
        Coordinator.style(view)
        return scroll
    }

    static func dismantleNSView(_ scroll: NSScrollView, coordinator: Coordinator) {
        guard let view = scroll.documentView as? NoteView else { return }
        coordinator.parent.place?.left = Coordinator.lineAndColumn(view.string, view.selectedRange().location)
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.parent = self
        guard let view = scroll.documentView as? NoteView else { return }
        if view.isEditable != editable { view.isEditable = editable }
        if view.above != above { view.above = above }
        guard view.string != text else { return }
        // The core changed the text (a moment noted, a loaded note): the cursor keeps its line and column.
        // A note just opened has it under the title: the line the cursor is on shows its Markdown.
        let opened = view.string.isEmpty && text.hasPrefix("# ")
        let (line, column) = opened ? (1, 0) : Coordinator.lineAndColumn(view.string, view.selectedRange().location)
        context.coordinator.updating = true
        let before = view.string
        view.string = text
        view.setSelectedRange(NSRange(location: Coordinator.offset(text, line: line, column: column), length: 0))
        context.coordinator.updating = false
        Coordinator.style(view)
        if justWritten { Motion.written(view) } else { Motion.arrives(view, before: before, after: text) }
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: MarkdownEditor
        /// True while the text is being put in from outside: that is no move of the user's.
        var updating = false
        /// The view does not keep its own text.
        var storage: NSTextStorage?
        init(_ parent: MarkdownEditor) { self.parent = parent }

        func textDidChange(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            parent.text = view.string
            Coordinator.style(view)
        }

        // Enter at the end of a list line starts the next one, or ends the list if this one is empty
        // (the core's `next_line`, for an editor that has to answer at once).
        func textView(_ view: NSTextView, doCommandBy selector: Selector) -> Bool {
            if selector == #selector(NSResponder.deleteBackward(_:)) { return Coordinator.removeBox(view) }
            guard selector == #selector(NSResponder.insertNewline(_:)), view.selectedRange().length == 0 else { return false }
            let text = view.string as NSString
            let at = view.selectedRange().location
            var start = 0, end = 0, contentsEnd = 0
            text.getLineStart(&start, end: &end, contentsEnd: &contentsEnd, for: NSRange(location: at, length: 0))
            guard at == contentsEnd else { return false }
            let line = text.substring(with: NSRange(location: start, length: contentsEnd - start)) as NSString
            guard let m = Coordinator.listLine.firstMatch(in: line as String, range: NSRange(location: 0, length: line.length)) else { return false }
            if line.substring(with: m.range(at: 4)).trimmingCharacters(in: .whitespaces).isEmpty {
                view.insertText("", replacementRange: NSRange(location: start, length: contentsEnd - start))
                return true
            }
            var marker = line.substring(with: m.range(at: 2))
            if let n = Int(marker.dropLast()) { marker = "\(n + 1)." }
            let box = m.range(at: 3).location == NSNotFound ? "" : "[ ] "
            view.insertText("\n" + line.substring(with: m.range(at: 1)) + marker + " " + box, replacementRange: view.selectedRange())
            return true
        }
        static let listLine = try! NSRegularExpression(pattern: "^(\\s*)([-*+]|\\d{1,3}\\.) (\\[[ xX]\\] )?(.*)$")

        /// Backspace right after a box takes the whole box away and leaves the words.  False when the cursor is anywhere else.
        private static func removeBox(_ view: NSTextView) -> Bool {
            let text = view.string as NSString, cursor = view.selectedRange()
            guard cursor.length == 0 else { return false }
            var start = 0, end = 0
            text.getLineStart(&start, end: nil, contentsEnd: &end, for: cursor)
            let line = text.substring(with: NSRange(location: start, length: end - start))
            guard let m = listLine.firstMatch(in: line, range: NSRange(location: 0, length: end - start)), m.range(at: 3).location != NSNotFound,
                  cursor.location == start + NSMaxRange(m.range(at: 3)) else { return false }
            // An item's number stays.
            let numbered = (line as NSString).substring(with: m.range(at: 2)).hasSuffix(".")
            let from = start + m.range(at: numbered ? 3 : 2).location
            view.insertText("", replacementRange: NSRange(location: from, length: cursor.location - from))
            return true
        }

        // Leaving the editor: no line is being typed on, so what was held back for one lands.
        func textDidEndEditing(_ notification: Notification) { parent.onLine?(nil) }

        // Moving to another line shows that line's markers and hides the old line's.
        private var cursorLine = NSRange(location: NSNotFound, length: 0)
        func textViewDidChangeSelection(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            if !updating { parent.onLine?(Coordinator.lineAndColumn(view.string, view.selectedRange().location).0) }
            let line = (view.string as NSString).lineRange(for: NSRange(location: min(view.selectedRange().location, (view.string as NSString).length), length: 0))
            if line != cursorLine { cursorLine = line; Coordinator.style(view) }
        }

        /// The line (from 0) and column, in UTF-16 units as NSTextView counts, of an offset.
        static func lineAndColumn(_ s: String, _ at: Int) -> (Int, Int) {
            let ns = s as NSString
            let end = min(at, ns.length)
            var line = 0, start = 0
            for i in 0..<end where ns.character(at: i) == 10 { line += 1; start = i + 1 }
            return (line, end - start)
        }
        /// The offset of a line and column, kept inside that line and the text.
        static func offset(_ s: String, line: Int, column: Int) -> Int {
            let ns = s as NSString
            var start = 0, n = 0
            while n < line, start < ns.length {
                let r = ns.range(of: "\n", range: NSRange(location: start, length: ns.length - start))
                if r.location == NSNotFound { start = ns.length; break }
                start = r.location + 1; n += 1
            }
            let lineEnd = ns.range(of: "\n", range: NSRange(location: start, length: ns.length - start)).location
            return min(start + column, lineEnd == NSNotFound ? ns.length : lineEnd)
        }

        static let inline: [(NSRegularExpression, String, Int)] = [
            (try! NSRegularExpression(pattern: "\\*\\*([^*]+)\\*\\*"), "bold", 2),
            (try! NSRegularExpression(pattern: "`([^`]+)`"), "code", 1),
            (try! NSRegularExpression(pattern: "\\[\\[([^\\]]+)\\]\\]"), "link", 2),
            (try! NSRegularExpression(pattern: "\\*([^*\\s][^*]*)\\*"), "italic", 1),
            // Underscores inside a word, as in a file's name, are only underscores.
            (try! NSRegularExpression(pattern: "(?<!\\w)_([^_\\s][^_]*)_(?!\\w)"), "italic", 1),
        ]

        /// The lines that say when a saved meeting was and who was there: those between its title
        /// and its first heading, when they open with a date or, in a transcript, with where the notes are.  None in notes of one's own.
        static func facts(_ text: NSString) -> NSRange? {
            guard text.hasPrefix("# ") else { return nil }
            let from = NSMaxRange(text.lineRange(for: NSRange(location: 0, length: 0)))
            let heading = text.range(of: "\n#", range: NSRange(location: from - 1, length: text.length - from + 1))
            guard heading.location != NSNotFound, heading.location >= from else { return nil }
            let lines = NSRange(location: from, length: heading.location + 1 - from)
            let dated = text.substring(with: lines).trimmingCharacters(in: .whitespacesAndNewlines).range(of: "^(\\d{4}-\\d{2}-\\d{2}|\\w+: \\[\\[)", options: .regularExpression) != nil
            return dated ? lines : nil
        }

        /// Stress in the notes is the semibold: the bold is for headings, which stay as they are.
        private static func stressed(_ font: NSFont) -> NSFont {
            let traits = NSFontManager.shared.traits(of: font)
            if traits.contains(.boldFontMask) { return font }
            let heavy = NSFont.systemFont(ofSize: font.pointSize, weight: .semibold)
            return traits.contains(.italicFontMask) ? NSFontManager.shared.convert(heavy, toHaveTrait: .italicFontMask) : heavy
        }

        private static func lines(apart air: CGFloat) -> NSParagraphStyle {
            let style = NSMutableParagraphStyle()
            style.lineSpacing = air
            return style
        }

        static func style(_ view: NSTextView) {
            guard let storage = view.textStorage else { return }
            let text = storage.string as NSString
            let base = NSFont.systemFont(ofSize: Scale.text)
            let grey = Theme.nsMuted
            let titled = (view as? NoteView)?.titled == true
            let cursor = text.lineRange(for: NSRange(location: min(view.selectedRange().location, text.length), length: 0))
            // A marker: grey on the cursor's line, squeezed out of sight everywhere else.
            func marker(_ r: NSRange, in line: NSRange) {
                if NSIntersectionRange(line, cursor).length > 0 || line.location == cursor.location {
                    storage.addAttribute(.foregroundColor, value: grey, range: r)
                } else {
                    storage.addAttributes([.font: NSFont.systemFont(ofSize: 0.01), .foregroundColor: NSColor.clear], range: r)
                }
            }
            storage.beginEditing()
            storage.setAttributes([.font: base, .foregroundColor: NSColor.labelColor, .paragraphStyle: lines(apart: NoteMark.air)], range: NSRange(location: 0, length: text.length))
            if let facts = facts(text) {
                storage.addAttributes([.font: NSFont.systemFont(ofSize: Scale.small), .foregroundColor: grey, .paragraphStyle: lines(apart: 2)], range: facts)
                // The empty lines between them are a little air, so that they read as one.
                text.enumerateSubstrings(in: facts, options: [.byLines, .substringNotRequired]) { _, line, whole, _ in
                    if line.length == 0 && NSMaxRange(whole) < NSMaxRange(facts) { storage.addAttribute(.font, value: NSFont.systemFont(ofSize: 3), range: whole) }
                }
            }
            text.enumerateSubstrings(in: NSRange(location: 0, length: text.length), options: [.byLines, .substringNotRequired]) { _, line, _, _ in
                let s = text.substring(with: line)
                var hashes = 0
                for c in s { if c == "#" { hashes += 1 } else { break } }
                // Who and when at the line's end, if it has them: they keep their own colour.
                var moment: NSRange? = nil
                NoteMark.cited(storage, line, s)
                if (1...3).contains(hashes), s.dropFirst(hashes).hasPrefix(" ") {
                    // Only the first line of a saved meeting is its title: a heading of one's own stands under it.
                    let level = hashes == 1 && !(titled && line.location == 0) ? 2 : hashes
                    let size = [Scale.title, Scale.h2, Scale.h3][level - 1]
                    storage.addAttribute(.font, value: Theme.nsHeading(size), range: line)
                    marker(NSRange(location: line.location, length: hashes + 1), in: line)
                } else if case let indent = s.prefix(while: { $0 == " " }).utf16.count, s.dropFirst(indent).hasPrefix("> ") {
                    let slanted = NSFontManager.shared.convert(base, toHaveTrait: .italicFontMask)
                    storage.addAttribute(.font, value: slanted, range: line)
                    // A quote stands in by one measure wherever it is; on the cursor's line its mark stands in that room.
                    let mark = NSRange(location: line.location, length: indent + 2)
                    let here = NSIntersectionRange(line, cursor).length > 0 || line.location == cursor.location
                    let shown = here ? (text.substring(with: mark) as NSString).size(withAttributes: [.font: slanted]).width : 0
                    let stands = NSMutableParagraphStyle()
                    stands.lineSpacing = NoteMark.air
                    stands.headIndent = NoteMark.quoteIn
                    stands.firstLineHeadIndent = max(0, NoteMark.quoteIn - shown)
                    storage.addAttribute(.paragraphStyle, value: stands, range: line)
                    marker(mark, in: line)
                    moment = NoteMark.noted(storage, line, s, grey: grey)
                } else {
                    let here = NSIntersectionRange(line, cursor).length > 0 || line.location == cursor.location
                    moment = NoteMark.style(storage, line, s, base: base, grey: grey, here: here)
                }
                var taken: [NSRange] = []
                for (re, kind, width) in inline {
                    for m in re.matches(in: storage.string, range: line) {
                        let r = m.range
                        if r.length <= 2 * width || taken.contains(where: { NSIntersectionRange($0, r).length > 0 }) { continue }
                        taken.append(r)
                        // `[[note|name]]` reads as its name.
                        let bar = kind == "link" ? text.range(of: "|", range: r).location : NSNotFound
                        let opening = bar == NSNotFound ? width : bar + 1 - r.location
                        let inner = NSRange(location: r.location + opening, length: r.length - opening - width)
                        if inner.length == 0 { continue }
                        let current = (storage.attribute(.font, at: inner.location, effectiveRange: nil) as? NSFont) ?? base
                        switch kind {
                        case "bold": storage.addAttribute(.font, value: stressed(current), range: inner)
                        case "italic": storage.addAttribute(.font, value: NSFontManager.shared.convert(current, toHaveTrait: .italicFontMask), range: inner)
                        case "code": storage.addAttribute(.font, value: NSFont.monospacedSystemFont(ofSize: current.pointSize, weight: .regular), range: inner)
                        // A link is the accent's, but not the time of a moment: that is one grey wherever it stands.
                        default: if moment.map({ NSIntersectionRange($0, inner).length > 0 }) != true { storage.addAttribute(.foregroundColor, value: Theme.nsAccent, range: inner) }
                        }
                        marker(NSRange(location: r.location, length: opening), in: line)
                        marker(NSRange(location: r.location + r.length - width, length: width), in: line)
                    }
                }
            }
            storage.endEditing()
        }
    }
}
