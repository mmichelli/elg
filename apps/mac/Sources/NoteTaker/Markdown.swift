// Markdown shown formatted while you type.  The text stays plain Markdown;
// this only changes how it looks.  Markers (##, **) are hidden except on the
// line the cursor is on.
import SwiftUI
import AppKit

struct MarkdownEditor: NSViewRepresentable {
    @Binding var text: String
    var editable = true

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        scroll.drawsBackground = false
        scroll.hasHorizontalScroller = false
        guard let view = scroll.documentView as? NSTextView else { return scroll }
        view.delegate = context.coordinator
        view.drawsBackground = false
        view.isRichText = false
        view.allowsUndo = true
        view.isAutomaticQuoteSubstitutionEnabled = false
        view.isAutomaticDashSubstitutionEnabled = false
        view.textContainerInset = NSSize(width: 0, height: 6)
        view.string = text
        Coordinator.style(view)
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.parent = self
        guard let view = scroll.documentView as? NSTextView else { return }
        if view.isEditable != editable { view.isEditable = editable }
        guard view.string != text else { return }
        view.string = text
        Coordinator.style(view)
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: MarkdownEditor
        init(_ parent: MarkdownEditor) { self.parent = parent }

        func textDidChange(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            parent.text = view.string
            Coordinator.style(view)
        }

        // Moving to another line shows that line's markers and hides the old line's.
        private var cursorLine = NSRange(location: NSNotFound, length: 0)
        func textViewDidChangeSelection(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            let line = (view.string as NSString).lineRange(for: NSRange(location: min(view.selectedRange().location, (view.string as NSString).length), length: 0))
            if line != cursorLine { cursorLine = line; Coordinator.style(view) }
        }

        static let inline: [(NSRegularExpression, String, Int)] = [
            (try! NSRegularExpression(pattern: "\\*\\*([^*]+)\\*\\*"), "bold", 2),
            (try! NSRegularExpression(pattern: "`([^`]+)`"), "code", 1),
            (try! NSRegularExpression(pattern: "\\[\\[([^\\]]+)\\]\\]"), "link", 2),
            (try! NSRegularExpression(pattern: "\\*([^*\\s][^*]*)\\*"), "italic", 1),
        ]

        static func style(_ view: NSTextView) {
            guard let storage = view.textStorage else { return }
            let text = storage.string as NSString
            let base = NSFont.systemFont(ofSize: 15)
            let grey = NSColor.secondaryLabelColor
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
            storage.setAttributes([.font: base, .foregroundColor: NSColor.labelColor], range: NSRange(location: 0, length: text.length))
            text.enumerateSubstrings(in: NSRange(location: 0, length: text.length), options: [.byLines, .substringNotRequired]) { _, line, _, _ in
                let s = text.substring(with: line)
                var hashes = 0
                for c in s { if c == "#" { hashes += 1 } else { break } }
                if (1...3).contains(hashes), s.dropFirst(hashes).hasPrefix(" ") {
                    let size: CGFloat = [23, 19, 16][hashes - 1]
                    storage.addAttribute(.font, value: NSFont.systemFont(ofSize: size, weight: .bold), range: line)
                    marker(NSRange(location: line.location, length: hashes + 1), in: line)
                } else if s.hasPrefix("> ") {
                    storage.addAttribute(.font, value: NSFontManager.shared.convert(base, toHaveTrait: .italicFontMask), range: line)
                    storage.addAttribute(.foregroundColor, value: grey, range: line)
                    marker(NSRange(location: line.location, length: 2), in: line)
                } else {
                    let trimmed = s.drop { $0 == " " || $0 == "\t" }
                    if trimmed.hasPrefix("- ") || trimmed.hasPrefix("* ") {
                        storage.addAttribute(.foregroundColor, value: grey, range: NSRange(location: line.location + (s.count - trimmed.count), length: 1))
                    }
                }
                var taken: [NSRange] = []
                for (re, kind, width) in inline {
                    for m in re.matches(in: storage.string, range: line) {
                        let r = m.range
                        if r.length <= 2 * width || taken.contains(where: { NSIntersectionRange($0, r).length > 0 }) { continue }
                        taken.append(r)
                        let inner = NSRange(location: r.location + width, length: r.length - 2 * width)
                        let current = (storage.attribute(.font, at: inner.location, effectiveRange: nil) as? NSFont) ?? base
                        switch kind {
                        case "bold": storage.addAttribute(.font, value: NSFontManager.shared.convert(current, toHaveTrait: .boldFontMask), range: inner)
                        case "italic": storage.addAttribute(.font, value: NSFontManager.shared.convert(current, toHaveTrait: .italicFontMask), range: inner)
                        case "code": storage.addAttribute(.font, value: NSFont.monospacedSystemFont(ofSize: current.pointSize - 1, weight: .regular), range: inner)
                        default: storage.addAttribute(.foregroundColor, value: NSColor.controlAccentColor, range: inner)
                        }
                        marker(NSRange(location: r.location, length: width), in: line)
                        marker(NSRange(location: r.location + r.length - width, length: width), in: line)
                    }
                }
            }
            storage.endEditing()
        }
    }
}
