import AppKit
import SwiftUI

/// The little that moves (docs/design-system.md, Motion).  Nothing here changes any
/// text, and with the Mac set to less motion nothing moves.
enum Motion {
    /// How long a change takes.
    static let change = 0.22
    // The Mac that films the motion for us may be set to show none.
    static let filmed = ProcessInfo.processInfo.environment["ELG_SHOW"] == "motion"
    static var moves: Bool { filmed || !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    static var animation: Animation? { moves ? .easeOut(duration: change) : nil }

    /// Fast at first and settling, from 0 to 1.
    static func settling(_ passed: Double) -> Double { 1 - pow(1 - min(max(passed / change, 0), 1), 3) }

    /// Fade parts of the text in: each range from its own moment on, and a mark that is drawn on a
    /// line with its words.  Only how the text is drawn changes, never the text or how it is laid
    /// out, so no line is set again while it comes in.  Over at once when the text changes: what
    /// somebody types is all there.
    private static func fadeIn(_ view: NSTextView, _ parts: [(NSRange, Double)]) {
        guard moves, let storage = view.textStorage, let layout = view.layoutManager, let last = parts.map(\.1).max() else { return }
        let rest = NSAttributedString(attributedString: storage)
        let began = Date()
        func draw() -> Bool {
            guard storage.string == rest.string else { return false }
            let passed = Date().timeIntervalSince(began)
            for (range, from) in parts {
                let there = settling(passed - from)
                rest.enumerateAttribute(.foregroundColor, in: range) { colour, r, _ in
                    let colour = colour as? NSColor ?? .labelColor
                    layout.addTemporaryAttribute(.foregroundColor, value: there >= 1 ? colour : colour.withAlphaComponent(colour.usingColorSpace(.sRGB).map(\.alphaComponent).map { $0 * there } ?? there), forCharacterRange: r)
                }
                layout.addTemporaryAttribute(NoteMark.there, value: there, forCharacterRange: range)
                layout.invalidateDisplay(forCharacterRange: range)
            }
            return passed < last + change
        }
        // As it is at rest: nothing of the fade is left on the text.
        func rests() {
            let all = NSRange(location: 0, length: storage.length)
            for range in storage.string == rest.string ? parts.map(\.0) : [all] {
                layout.removeTemporaryAttribute(.foregroundColor, forCharacterRange: range)
                layout.removeTemporaryAttribute(NoteMark.there, forCharacterRange: range)
                layout.invalidateDisplay(forCharacterRange: range)
            }
        }
        guard draw() else { rests(); return }
        let clock = Timer(timeInterval: 1 / 60, repeats: true) { clock in
            if draw() { return }
            clock.invalidate()
            rests()
        }
        RunLoop.main.add(clock, forMode: .common)
    }

    /// The notes on the page have just been written: they come in line by line.
    static func written(_ view: NSTextView) {
        let text = view.string as NSString
        let head = text.range(of: "\n## Notes\n")
        guard head.location != NSNotFound else { return }
        let from = head.location + head.length
        let next = text.range(of: "\n## ", range: NSRange(location: from, length: text.length - from))
        let to = next.location == NSNotFound ? text.length : next.location
        var lines: [NSRange] = []
        text.enumerateSubstrings(in: NSRange(location: from, length: to - from), options: [.byLines, .substringNotRequired]) { _, line, _, _ in if line.length > 0 { lines.append(line) } }
        let step = min(0.045, 1.1 / Double(max(lines.count, 1)))
        fadeIn(view, lines.enumerated().map { ($1, Double($0) * step) })
    }

    /// Who and when has just been noted beside an item: its line glows, and the words come in.
    static func arrives(_ view: NSTextView, before: String, after: String) {
        guard moves else { return }
        let was = before.components(separatedBy: "\n"), now = after.components(separatedBy: "\n")
        guard was.count == now.count else { return }
        let changed = now.indices.filter { was[$0] != now[$0] }
        // A note that was loaded is no news.
        guard changed.count <= 2 else { return }
        for n in changed where now[n].hasPrefix(was[n]) && now[n].dropFirst(was[n].count).contains("💬") {
            let start = MarkdownEditor.Coordinator.offset(after, line: n, column: 0)
            let line = NSRange(location: start, length: (now[n] as NSString).length), had = (was[n] as NSString).length
            glow(view, line)
            fadeIn(view, [(NSRange(location: start + had, length: line.length - had), 0)])
        }
    }

    /// Something said has been put on the page: it glows.
    static func added(_ view: NSTextView, _ range: NSRange) { if moves { glow(view, range) } }

    private static func glow(_ view: NSTextView, _ line: NSRange) {
        guard let window = view.window else { return }
        let onScreen = view.firstRect(forCharacterRange: line, actualRange: nil)
        let place = view.convert(window.convertFromScreen(onScreen), from: nil)
        guard place.width > 0, place.height > 0 else { return }
        view.wantsLayer = true
        let light = CALayer()
        light.frame = place.insetBy(dx: -6, dy: -2)
        light.cornerRadius = 6
        light.backgroundColor = Theme.nsAccent.withAlphaComponent(0.16).cgColor
        light.opacity = 0
        view.layer?.addSublayer(light)
        let bright = CAKeyframeAnimation(keyPath: "opacity")
        bright.values = [0, 1, 1, 0]
        bright.keyTimes = [0, 0.12, 0.45, 1]
        bright.duration = 1.4
        CATransaction.begin()
        CATransaction.setCompletionBlock { light.removeFromSuperlayer() }
        light.add(bright, forKey: "glow")
        CATransaction.commit()
    }
}

/// Words with a line drawn through them, from the first letter on, as far as `part` says.
struct Struck: View, Animatable {
    let words: String
    var part: Double
    var animatableData: Double { get { part } set { part = newValue } }
    var body: some View {
        var text = AttributedString(words)
        let to = text.index(text.startIndex, offsetByCharacters: Int((Double(words.count) * min(max(part, 0), 1)).rounded()))
        if to > text.startIndex { text[text.startIndex..<to].strikethroughStyle = .single }
        return Text(text)
    }
}
