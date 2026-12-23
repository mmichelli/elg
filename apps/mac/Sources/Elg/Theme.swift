import SwiftUI

/// The colours the app wears: Elg's own, as on the website
/// (docs/design-system.md), or the Mac's.  Light or dark follows the Mac.
enum Theme {
    /// The user's setting, kept in step with the core's state.
    static var elg = true

    /// Ticks, links, outlines and washes.
    static var nsAccent: NSColor { elg ? colour(light: 0x2F63B0, dark: 0x8FB1EA) : .controlAccentColor }
    static var accent: Color { elg ? Color(nsColor: nsAccent) : .accentColor }
    /// Filled buttons and chips, with white on them.
    static var fill: Color { elg ? Color(nsColor: colour(light: 0x2F63B0, dark: 0x2F63B0)) : .accentColor }
    /// Behind the page.
    static var ground: Color { Color(nsColor: elg ? colour(light: 0xF5F6F3, dark: 0x12161E) : .windowBackgroundColor) }

    /// What opens over the page: the sheets and the bar of buttons.
    static var raised: Color { Color(nsColor: elg ? colour(light: 0xFFFFFF, dark: 0x232B3D) : .windowBackgroundColor) }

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
