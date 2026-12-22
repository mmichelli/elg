import SwiftUI

/// What is still to do from the last meetings, on the home screen: yours first, or one
/// person's when the list is theirs.  A tick here is a tick in the note.
struct TodoList: View {
    @EnvironmentObject var core: Core
    let person: String?
    let open: (String) -> Void
    @State private var all = false
    private let first = 4

    var body: some View {
        let list = (core.state.todo ?? []).filter { person == nil || $0.who == person }
        // One more is shown rather than hidden behind a button of its own size.
        let shown = all || list.count == first + 1 ? list.count : first
        if !list.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                Text("Still to do").font(.headline).foregroundStyle(.secondary)
                ForEach(list.prefix(shown)) { item in
                    HStack(spacing: 8) {
                        Toggle(isOn: Binding(get: { item.done }, set: { _ in core.send("tick_todo", ["name": item.key]) })) {
                            Text(item.who.isEmpty ? item.what : "\(item.who): \(item.what)").strikethrough(item.done).foregroundStyle(item.done ? .secondary : .primary)
                        }
                        .toggleStyle(.checkbox).help(item.done ? "Take the tick back" : "Tick it off, here and in the note")
                        Spacer(minLength: 8)
                        Button("\(item.title) · \(item.day)") { open(item.path) }.buttonStyle(.plain).font(.caption).foregroundStyle(.secondary).lineLimit(1).help("Open the note")
                    }.padding(.vertical, 3)
                }
                if list.count > shown { Button("Show \(list.count - shown) more") { all = true }.buttonStyle(.link).font(.caption) }
            }.padding(.top, 8)
        }
    }
}

/// Beside the red dot: which side Elg hears.
struct HearingView: View {
    let hears: Hearing
    var body: some View {
        HStack(spacing: 10) {
            side(hears.room ? "Room" : "You", hears.you)
            if let call = hears.call { side("Call", call) }
        }.font(.caption)
    }
    private func side(_ name: String, _ how: String) -> some View {
        // Told by the ring as well as by how strong the word is, not by colour alone.
        let (ring, said, strength) = how == "now" ? ("●", "speaking now", 1.0) : how == "before" ? ("○", "heard", 0.65) : ("◌", "not heard yet", 0.45)
        return Text("\(ring) \(name)").fontWeight(how == "now" ? .bold : .regular).opacity(strength).help("\(name): \(said)").accessibilityLabel("\(name): \(said)")
    }
}

/// A voice in a saved meeting that nobody has named: something it said, and who it may be.
struct WhoIs: View {
    let voice: Unnamed
    let names: [String]
    let named: (String) -> Void
    @State private var asking = false
    @State private var name = ""
    var body: some View {
        Button { asking = true } label: {
            Text("Who is \(voice.label)?").padding(.horizontal, 12).padding(.vertical, 5).foregroundStyle(Theme.accent).background(Theme.accent.opacity(0.12), in: Capsule())
        }
        .buttonStyle(.plain)
        .popover(isPresented: $asking, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 10) {
                Text("“\(voice.said)”").italic().foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                ForEach(names, id: \.self) { who in Button(who) { give(who) } }
                TextField("Their name", text: $name).textFieldStyle(.roundedBorder).onSubmit { give(name) }
            }.padding(14).frame(width: 270)
        }
    }
    private func give(_ who: String) {
        let who = who.trimmingCharacters(in: .whitespaces)
        guard !who.isEmpty else { return }
        asking = false
        named(who)
    }
}
