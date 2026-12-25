import CoreText
import SwiftUI

/// The colours the app wears: Elg's own, as on the website
/// (docs/design-system.md), or the Mac's.  Light or dark follows the Mac.
enum Theme {
    /// The user's setting, kept in step with the core's state.
    static var elg = true

    /// Ticks, links, outlines and washes.
    static var nsAccent: NSColor { elg ? colour(light: 0x2F63B0, dark: 0x8FB1EA) : .controlAccentColor }
    static var accent: Color { elg ? Color(nsColor: nsAccent) : .accentColor }
    /// What Elg fills itself, such as a chosen name: the accent, with `onFill` on it.  The filled button is the
    /// Mac's own: it takes the accent as its tint and chooses its words' colour itself.
    static var fill: Color { accent }
    /// What stands on something filled: white by day, the ground's own colour in the dark.
    static var onFill: Color { elg ? Color(nsColor: colour(light: 0xFFFFFF, dark: 0x12161E)) : .white }
    /// The one grey: what stands beside the words, such as times, keys, hints and what is not there yet.
    static var nsMuted: NSColor { elg ? colour(light: 0x5A6577, dark: 0xA3ADBE) : .secondaryLabelColor }
    static var muted: Color { Color(nsColor: nsMuted) }
    /// Stop, and the dot while Elg listens.
    static var stop: Color { elg ? Color(nsColor: colour(light: 0xC30000, dark: 0xFF938C)) : .red }
    /// Behind the page.
    static var ground: Color { Color(nsColor: elg ? colour(light: 0xF5F6F3, dark: 0x12161E) : .windowBackgroundColor) }

    /// What opens over the page: the sheets and the bar of buttons.
    static var raised: Color { Color(nsColor: elg ? colour(light: 0xFFFFFF, dark: 0x232B3D) : .windowBackgroundColor) }

    /// Titles and headings are set in Space Grotesk, as on the website.  Its files travel inside the app,
    /// with their licence, and are made known to this app alone as it starts.
    static let headingFace = "SpaceGrotesk-Bold"
    static func wearFonts() {
        for file in ["SpaceGrotesk-Bold", "SpaceGrotesk-Medium"] {
            guard let font = Bundle.main.url(forResource: file, withExtension: "ttf", subdirectory: "fonts") else { continue }
            _ = CTFontManagerRegisterFontsForURL(font as CFURL, .process, nil)
        }
    }
    /// The font of a title or a heading at one of the scale's sizes.  Where the face is missing, the system's stands in.
    static func nsHeading(_ size: CGFloat) -> NSFont { NSFont(name: headingFace, size: size) ?? .systemFont(ofSize: size, weight: .bold) }

    private static func colour(light: Int, dark: Int) -> NSColor {
        NSColor(name: nil) { look in
            let hex = look.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light
            return NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
        }
    }
}

extension View {
    /// The button most people press next.
    func mainButton() -> some View { buttonStyle(.borderedProminent).tint(Theme.fill) }
    /// A sheet in the colours of the window it opens over.
    func raisedSheet() -> some View { tint(Theme.fill).scrollContentBackground(.hidden).presentationBackground(Theme.raised) }
}

/// The type is the design (docs/design-system.md): one scale, each step 1.2 times the last,
/// from the 17 the notes are read at, and one column to read them in.
enum Scale {
    static let small: CGFloat = 14.17, text: CGFloat = 17, h3: CGFloat = 20.4, h2: CGFloat = 24.48, title: CGFloat = 29.38
    static let column: CGFloat = 640
}

extension Font {
    /// Asides and what is pressed: times, keys, chips, the bar.
    static let small = Font.system(size: Scale.small)
    /// What is read: the notes, and the rows of a list.
    static let reading = Font.system(size: Scale.text)
    /// A page's title, or a heading of one of the scale's three sizes.
    static func heading(_ size: CGFloat) -> Font { Font(Theme.nsHeading(size) as CTFont) }
}
