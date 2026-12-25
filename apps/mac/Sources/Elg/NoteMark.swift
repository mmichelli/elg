// Bullets and boxes in the notes.  The text stays `- ` and `- [ ] `: the
// characters are made invisible and the mark is drawn where they stand.
import AppKit

enum NoteMark: String {
    case bullet, open, done, talked

    static let key = NSAttributedString.Key("elg.mark")
    /// How much of a line is there yet while it comes in, from 0 to 1 (Motion): its mark is drawn as its words are.
    static let there = NSAttributedString.Key("elg.there")
    /// What is not parted where a line wraps.
    static let whole = NSAttributedString.Key("elg.whole")
    /// How far a quote stands in from the notes' edge.
    static let quoteIn: CGFloat = 14
    /// Room for a box before its words, and for each space a line is indented by, as on Linux.
    static let room: CGFloat = 26, step: CGFloat = 7
    /// Between one line and the next.
    static let air: CGFloat = 5
    static let list = try! NSRegularExpression(pattern: "^([ \\t]*)(?:\\d{1,3}\\. (?=\\[))?((?:(?<=\\d\\. )|[-*+] )\\[([ xX])\\] |[-*+] )")

    /// Who and when, noted beside an item the talk came to (the core's `moment_span`).
    static let moment = try! NSRegularExpression(pattern: " (💬|✓\\??) [^💬✓]*(?:\\d:\\d\\d|\\]\\])\\s*$")
    /// The name in a moment: what stands between its sign, or a link's bar, and the time.
    static let name = try! NSRegularExpression(pattern: "(?:(?:💬|✓\\??) |\\|)([^|\\[\\]]+) \\d{1,3}:\\d\\d(?::\\d\\d)?(?:\\]\\])?\\s*$")

    /// Who said it and when, as a point of the written notes ends.
    static let citation = try! NSRegularExpression(pattern: "\\(\\*\\*[^*]+\\*\\*(?:, [\\d:]{4,8})?\\)\\s*$")

    /// Who said it and when at the end of a point go to the next line together.
    static func cited(_ storage: NSTextStorage, _ line: NSRange, _ s: String) {
        guard let cited = citation.firstMatch(in: s, range: NSRange(location: 0, length: line.length)) else { return }
        keep(storage, NSRange(location: line.location + cited.range.location, length: cited.range.length))
    }

    /// The line may end before the first letter of `words`, and nowhere in them.
    private static func keep(_ storage: NSTextStorage, _ words: NSRange) {
        // The speech bubble is two characters to the text: parted, it loses half its room.
        let first = storage.mutableString.rangeOfComposedCharacterSequence(at: words.location).length
        storage.addAttribute(whole, value: true, range: NSRange(location: words.location + first, length: words.length - first))
    }

    /// Style the start of a line, if it is a point or an item: `here` when the cursor is on it.
    /// Returns where who and when stand at its end, if they do.
    @discardableResult
    static func style(_ storage: NSTextStorage, _ line: NSRange, _ s: String, base: NSFont, grey: NSColor, here: Bool) -> NSRange? {
        let words = s as NSString
        guard let m = list.firstMatch(in: s, range: NSRange(location: 0, length: words.length)) else { return nil }
        func inText(_ r: NSRange) -> NSRange { NSRange(location: line.location + r.location, length: r.length) }
        let (indent, marker, tick) = (m.range(at: 1), m.range(at: 2), m.range(at: 3))
        var from: CGFloat = 0
        for i in 0..<indent.length {
            let tab = words.character(at: i) == 9
            from += tab ? 4 * step : step
            if !tab { storage.addAttribute(.kern, value: step - width(" ", base), range: inText(NSRange(location: i, length: 1))) }
        }
        // An item's number stays, before its box.
        from += width(words.substring(with: NSRange(location: NSMaxRange(indent), length: marker.location - NSMaxRange(indent))), base)
        let wide = width(words.substring(with: marker), base)
        let isBox = tick.location != NSNotFound
        if isBox {
            // As wide with an x in it as without: the words don't move when it is ticked.
            storage.addAttribute(.kern, value: (room - wide) / CGFloat(marker.length), range: inText(marker))
        }
        if isBox || !here {
            let mark: NoteMark = !isBox ? .bullet : words.substring(with: tick) == " " ? .open : .done
            storage.addAttributes([key: mark.rawValue, .foregroundColor: NSColor.clear], range: inText(marker))
        } else {
            storage.addAttribute(.foregroundColor, value: grey, range: inText(marker))
        }
        let moment = isBox ? noted(storage, line, s, grey: grey) : nil
        // Lines that go on start below the words, not below the mark.
        let hanging = NSMutableParagraphStyle()
        hanging.lineSpacing = air
        hanging.headIndent = from + (isBox ? room : wide)
        storage.addAttribute(.paragraphStyle, value: hanging, range: line)
        return moment
    }

    /// Who and when at the end of a line are set apart from its words, the one way everywhere: small and
    /// upright, the name as what is pressed and in ink, the time in the grey with figures of one width.
    /// Returns where they stand.
    @discardableResult
    static func noted(_ storage: NSTextStorage, _ line: NSRange, _ s: String, grey: NSColor) -> NSRange? {
        let words = s as NSString
        guard let noted = moment.firstMatch(in: s, range: NSRange(location: 0, length: words.length)) else { return nil }
        func inText(_ r: NSRange) -> NSRange { NSRange(location: line.location + r.location, length: r.length) }
        storage.addAttributes([.font: NSFont.monospacedDigitSystemFont(ofSize: Scale.small, weight: .regular), .foregroundColor: grey], range: inText(noted.range))
        if let who = name.firstMatch(in: s, range: noted.range) {
            storage.addAttributes([.font: NSFont.systemFont(ofSize: Scale.small, weight: .medium), .foregroundColor: NSColor.labelColor], range: inText(who.range(at: 1)))
        }
        // The speech bubble gives way to an icon, in the room it leaves.
        let bubble = noted.range(at: 1), sign = words.substring(with: bubble)
        keep(storage, inText(NSRange(location: bubble.location, length: NSMaxRange(noted.range) - bubble.location)))
        guard sign != "✓" else { return inText(noted.range) }
        storage.addAttributes([key: NoteMark.talked.rawValue, .font: NSFont.systemFont(ofSize: 0.01), .foregroundColor: NSColor.clear, .kern: 14 / CGFloat(sign.count)], range: inText(bubble))
        return inText(noted.range)
    }

    private static func width(_ s: String, _ font: NSFont) -> CGFloat { (s as NSString).size(withAttributes: [.font: font]).width }

    /// Draw the mark at the start of `place`, the room its characters take.
    func draw(in place: NSRect) {
        switch self {
        case .bullet:
            Theme.nsMuted.setFill()
            NSBezierPath(ovalIn: NSRect(x: place.minX + 1.5, y: place.midY - 2, width: 4.5, height: 4.5)).fill()
        case .talked:
            let size = NSImage.SymbolConfiguration(pointSize: 11, weight: .regular).applying(.init(hierarchicalColor: Theme.nsMuted))
            guard let icon = NSImage(systemSymbolName: "bubble.left", accessibilityDescription: nil)?.withSymbolConfiguration(size) else { return }
            icon.draw(in: NSRect(x: place.minX, y: place.midY - icon.size.height / 2, width: icon.size.width, height: icon.size.height), from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
        case .open, .done:
            let square = NoteMark.square(in: place)
            let edge = NSBezierPath(roundedRect: square, xRadius: 4, yRadius: 4)
            edge.lineWidth = 1.5
            // The edge of an empty box is what shows it is one: the quieter grey was too faint to see.
            guard self == .done else { Theme.nsMuted.setStroke(); edge.stroke(); return }
            Theme.nsAccent.setFill()
            edge.fill()
            // The text view counts downwards.
            let tick = NSBezierPath()
            tick.move(to: NSPoint(x: square.minX + 3.5, y: square.midY + 0.5))
            tick.line(to: NSPoint(x: square.minX + 6, y: square.midY + 3))
            tick.line(to: NSPoint(x: square.maxX - 3.5, y: square.midY - 3))
            tick.lineWidth = 1.8
            tick.lineCapStyle = .round
            tick.lineJoinStyle = .round
            NSColor.textBackgroundColor.setStroke()
            tick.stroke()
        }
    }
    static func square(in place: NSRect) -> NSRect { NSRect(x: place.minX + 1, y: place.midY - 7, width: 14, height: 14) }
}

private final class MarkLayout: NSLayoutManager, NSLayoutManagerDelegate {
    func layoutManager(_ layoutManager: NSLayoutManager, shouldBreakLineByWordBeforeCharacterAt charIndex: Int) -> Bool {
        guard let storage = textStorage, charIndex < storage.length else { return true }
        return storage.attribute(NoteMark.whole, at: charIndex, effectiveRange: nil) == nil
    }

    override func drawGlyphs(forGlyphRange glyphs: NSRange, at origin: NSPoint) {
        super.drawGlyphs(forGlyphRange: glyphs, at: origin)
        guard let storage = textStorage else { return }
        storage.enumerateAttribute(NoteMark.key, in: characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)) { value, part, _ in
            guard let mark = (value as? String).flatMap(NoteMark.init), let place = place(ofMarkAt: part.location) else { return }
            // A mark comes in with its words, never before them.
            let there = (temporaryAttribute(NoteMark.there, atCharacterIndex: part.location, effectiveRange: nil) as? Double) ?? 1
            guard there > 0 else { return }
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current?.cgContext.setAlpha(CGFloat(there))
            mark.draw(in: place.offsetBy(dx: origin.x, dy: origin.y))
            NSGraphicsContext.restoreGraphicsState()
        }
    }

    /// Where the mark is that the character at `at` belongs to.
    func place(ofMarkAt at: Int) -> NSRect? {
        guard let storage = textStorage, let container = textContainers.first else { return nil }
        var whole = NSRange()
        guard storage.attribute(NoteMark.key, at: at, longestEffectiveRange: &whole, in: NSRange(location: 0, length: storage.length)) != nil else { return nil }
        let glyphs = glyphRange(forCharacterRange: whole, actualCharacterRange: nil)
        var place = boundingRect(forGlyphRange: glyphs, in: container)
        // In the middle of the capitals, whatever air there is below the line.
        let capitals = NSFont.systemFont(ofSize: Scale.text).capHeight
        let baseline = lineFragmentRect(forGlyphAt: glyphs.location, effectiveRange: nil).minY + location(forGlyphAt: glyphs.location).y
        place.origin.y = baseline - capitals / 2 - place.height / 2
        return place
    }
}

/// The notepad: a click on a box ticks it, or takes the tick away.
final class NoteView: NSTextView {
    static func scrolling(_ keeper: MarkdownEditor.Coordinator) -> NSScrollView {
        let storage = NSTextStorage(), layout = MarkLayout()
        layout.delegate = layout
        let container = NSTextContainer(size: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude))
        container.widthTracksTextView = true
        storage.addLayoutManager(layout)
        layout.addTextContainer(container)
        keeper.storage = storage
        let view = NoteView(frame: .zero, textContainer: container)
        view.minSize = .zero
        view.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        view.isVerticallyResizable = true
        view.isHorizontallyResizable = false
        view.autoresizingMask = [.width]
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        scroll.documentView = view
        return scroll
    }

    /// Room above the first line that scrolls away with it: a saved meeting's page begins at the window's own edge.
    var above: CGFloat = 0 { didSet { textContainerInset = NSSize(width: 0, height: 6 + above / 2) } }
    override var textContainerOrigin: NSPoint { NSPoint(x: super.textContainerOrigin.x, y: 6 + above) }
    /// The first line is the title of a saved meeting.
    var titled = false

    /// Where the key that adds what was said works, a right click has it too.
    weak var place: NotesPlace?
    override func menu(for event: NSEvent) -> NSMenu? {
        let menu = super.menu(for: event)
        guard isEditable, place?.said != nil, let menu else { return menu }
        let item = NSMenuItem(title: "Add what was said", action: #selector(addWhatWasSaid), keyEquivalent: "")
        item.target = self
        menu.insertItem(item, at: 0)
        menu.insertItem(.separator(), at: 1)
        return menu
    }
    @objc private func addWhatWasSaid() { place?.said?() }

    /// ⌘Return ticks or unticks the cursor's line.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let held = event.modifierFlags.intersection([.command, .shift, .option, .control])
        guard isEditable, window?.firstResponder === self, held == .command, [36, 76].contains(event.keyCode) else { return super.performKeyEquivalent(with: event) }
        tick(line(at: selectedRange().location))
        return true
    }

    private func line(at place: Int) -> NSRange {
        var start = 0, end = 0
        (string as NSString).getLineStart(&start, end: nil, contentsEnd: &end, for: NSRange(location: place, length: 0))
        return NSRange(location: start, length: end - start)
    }

    /// The line whose box is at a point of the view.
    private func item(at point: NSPoint) -> NSRange? {
        guard let storage = textStorage, let layout = layoutManager as? MarkLayout, let container = textContainer, storage.length > 0 else { return nil }
        let inside = NSPoint(x: point.x - textContainerOrigin.x, y: point.y - textContainerOrigin.y)
        let at = layout.characterIndexForGlyph(at: layout.glyphIndex(for: inside, in: container))
        guard at < storage.length, let mark = storage.attribute(NoteMark.key, at: at, effectiveRange: nil) as? String, [NoteMark.open.rawValue, NoteMark.done.rawValue].contains(mark),
              let place = layout.place(ofMarkAt: at), NoteMark.square(in: place).insetBy(dx: -4, dy: -4).contains(inside) else { return nil }
        return self.line(at: at)
    }

    override func mouseDown(with event: NSEvent) {
        guard isEditable, let line = item(at: convert(event.locationInWindow, from: nil)) else { return super.mouseDown(with: event) }
        tick(line)
    }

    private func tick(_ line: NSRange) {
        let was = (string as NSString).substring(with: line)
        Core.shared?.send("tick_line", ["text": was]) { [weak self] reply in
            // Not when the text has moved on meanwhile.
            guard let self, let now = reply.result?.text, NSMaxRange(line) <= (self.string as NSString).length,
                  (self.string as NSString).substring(with: line) == was, self.shouldChangeText(in: line, replacementString: now) else { return }
            let cursor = self.selectedRange()
            self.textStorage?.replaceCharacters(in: line, with: now)
            self.didChangeText()
            let grown = (now as NSString).length - line.length, length = (self.string as NSString).length
            // The cursor stays by the same words.
            let moves = cursor.location >= NSMaxRange(line)
                || (cursor.location >= line.location && now.hasSuffix((was as NSString).substring(from: cursor.location - line.location)))
            let at = moves ? cursor.location + grown : cursor.location
            self.setSelectedRange(NSRange(location: min(max(at, 0), length), length: 0))
        }
    }
}
