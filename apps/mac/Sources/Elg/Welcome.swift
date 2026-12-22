import SwiftUI

/// The welcome page as the core tells it: setting up is the first agenda (spec: FirstRun.tla).
struct Welcome: Decodable, Equatable {
    struct Press: Decodable, Equatable { let act: String; let label: String; let main: Bool; let on: Bool }
    struct Bar: Decodable, Equatable { let share: Double; let left: String; let right: String }
    struct Item: Decodable, Equatable { let state: String; let title: String; let text: String; let bars: [Bar]; let levels: [Double]?; let buttons: [Press] }
    let title: String; let lead: String; let picture: String; let picture_said: String
    let items: [Item]; let buttons: [Press]; let note: String; let details: String; let can_start: Bool
}

struct WelcomePage: View {
    @EnvironmentObject var core: Core
    @Environment(\.colorScheme) private var scheme
    let page: Welcome
    let start: () -> Void
    @State private var why = false
    /// The microphones there are, once somebody asks for another.
    @State private var microphones: [String] = []
    @State private var choosing = false

    var body: some View {
        GeometryReader { window in
            ScrollView {
                HStack(alignment: .top, spacing: 56) {
                    agenda.frame(maxWidth: .infinity, alignment: .leading)
                    // The picture stands beside the agenda, and goes where there is no room for both.
                    if window.size.width >= 820, let picture { picture.frame(width: 380) }
                }
                .frame(maxWidth: 1000).padding(.horizontal, 28).padding(.top, 28).padding(.bottom, 32)
                .frame(maxWidth: .infinity)
            }
        }
        .alert("What went wrong?", isPresented: $why) { Button("OK") {} } message: { Text("The last message from the download:\n\n\(page.details)") }
        .confirmationDialog("Which microphone?", isPresented: $choosing) {
            Button("System default") { core.send("welcome_microphone", ["name": ""]) }
            ForEach(microphones, id: \.self) { name in Button(name) { core.send("welcome_microphone", ["name": name]) } }
        }
    }

    /// Read from its file once: the page is drawn many times a second while the meter moves.
    private static var drawings: [String: NSImage] = [:]
    private static func drawing(_ name: String) -> NSImage? {
        if let known = drawings[name] { return known }
        let read = Bundle.main.url(forResource: name, withExtension: "jpg", subdirectory: "welcome").flatMap { NSImage(contentsOf: $0) }
        drawings[name] = read
        return read
    }

    private var picture: AnyView? {
        // The one of Elg on a call is always by day.
        let name = page.picture == "call" ? "call-day" : page.picture + (scheme == .dark ? "-evening" : "-day")
        guard let image = WelcomePage.drawing(name) else { return nil }
        return AnyView(Image(nsImage: image).resizable().scaledToFit().clipShape(RoundedRectangle(cornerRadius: 18)).accessibilityLabel(page.picture_said))
    }

    private var agenda: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(page.title).font(.system(size: 34, weight: .bold)).tracking(-0.8).accessibilityAddTraits(.isHeader)
            Text(page.lead).font(.system(size: 15)).lineSpacing(4).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true).padding(.top, 10).padding(.bottom, 22)
            ForEach(Array(page.items.enumerated()), id: \.offset) { _, item in
                Divider()
                row(item).padding(.vertical, 16)
            }
            HStack(spacing: 12) {
                ForEach(page.buttons, id: \.act) { button($0) }
                Text(page.note).foregroundStyle(.secondary)
            }.padding(.top, 14)
        }
    }

    private func row(_ item: Welcome.Item) -> some View {
        HStack(alignment: .top, spacing: 14) {
            tick(item.state)
            VStack(alignment: .leading, spacing: 5) {
                Text(item.title).font(.system(size: 16, weight: .semibold)).foregroundStyle(item.state == "later" ? .secondary : .primary)
                if !item.text.isEmpty {
                    Text(item.text).lineSpacing(3).foregroundStyle(item.state == "stopped" ? Color.orange : Color.secondary).fixedSize(horizontal: false, vertical: true)
                }
                ForEach(Array(item.bars.enumerated()), id: \.offset) { _, bar in
                    ProgressView(value: min(max(bar.share, 0), 1)).accessibilityLabel(bar.left).padding(.top, 4)
                    HStack { Text(bar.left); Spacer(); Text(bar.right).foregroundStyle(.secondary) }.font(.caption.monospacedDigit())
                }
                if let levels = item.levels { Meter(levels: levels).padding(.vertical, 4) }
                if !item.buttons.isEmpty { HStack(spacing: 8) { ForEach(item.buttons, id: \.act) { button($0) } }.padding(.top, 6) }
            }
        }
    }

    private func tick(_ state: String) -> some View {
        let done = state == "done"
        let edge: Color = state == "stopped" ? .orange : state == "now" ? Theme.accent : .secondary
        return ZStack {
            RoundedRectangle(cornerRadius: 6).fill(done ? Theme.fill : Color.clear)
            if done { Image(systemName: "checkmark").font(.system(size: 12, weight: .bold)).foregroundStyle(.white) }
            else { RoundedRectangle(cornerRadius: 6).strokeBorder(edge, lineWidth: 2) }
        }
        .frame(width: 22, height: 22)
        .accessibilityElement().accessibilityLabel(done ? "Done" : state == "stopped" ? "Needs your help" : "Not done yet")
    }

    @ViewBuilder private func button(_ b: Welcome.Press) -> some View {
        if b.main { Button(b.label) { press(b.act) }.buttonStyle(.borderedProminent).controlSize(.large).disabled(!b.on) }
        else { Button(b.label) { press(b.act) }.controlSize(.large).disabled(!b.on) }
    }

    private func press(_ act: String) {
        switch act {
        case "documents": core.useDocuments()
        case "choose": core.chooseVault()
        case "download": core.send("get_models")
        case "why": why = true
        case "listen": core.send("welcome_listen")
        case "quiet": core.send("welcome_quiet")
        case "microphone": core.send("settings") { reply in microphones = reply.result?.inputs ?? []; choosing = true }
        case "start": start()
        case "type": core.send("welcome_done") { _ in start() }
        case "look": core.send("welcome_done")
        // What is spoken in meetings: the core has the answers.
        case let act where act.hasPrefix("speak_"): core.send("welcome_" + act)
        default: break
        }
    }
}

/// How loud the microphone has been in the last moments.
private struct Meter: View {
    let levels: [Double]
    var body: some View {
        HStack(spacing: 4) {
            ForEach(Array(levels.enumerated()), id: \.offset) { _, level in Capsule().fill(Theme.accent).frame(width: 5, height: 5 + 31 * level) }
        }
        .frame(height: 36).accessibilityElement().accessibilityLabel("Your microphone, moving as you speak")
    }
}
