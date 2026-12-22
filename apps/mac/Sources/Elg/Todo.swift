import SwiftUI

/// What is still to do from the last meetings, on the home screen: yours first, or one
/// person's when the list is theirs.  A tick here is a tick in the note.
struct TodoList: View {
    @EnvironmentObject var core: Core
    let person: String?
    let open: (String) -> Void
    @State private var all = false
    /// Finished items that have folded away; they can be shown again to take a tick back.
    @State private var folded: Set<String> = []
    private let first = 4

    var body: some View {
        let everything = (core.state.todo ?? []).filter { person == nil || $0.who == person }
        let list = everything.filter { !($0.done && folded.contains($0.key)) }
        // One more is shown rather than hidden behind a button of its own size.
        let shown = all || list.count == first + 1 ? list.count : first
        if !everything.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                Text("Still to do").font(.headline).foregroundStyle(.secondary)
                if list.isEmpty { Text("Nothing left. Well done.").foregroundStyle(.secondary).padding(.vertical, 3) }
                ForEach(list.prefix(shown)) { row($0) }
                HStack(spacing: 14) {
                    if list.count > shown { Button("Show \(list.count - shown) more") { all = true } }
                    if everything.count > list.count {
                        Button("\(everything.count - list.count) done") { withAnimation(Motion.animation) { folded = [] } }.help("Show what you ticked off, to take a tick back")
                    }
                }.buttonStyle(.link).font(.caption)
            }.padding(.top, 8)
            .onReceive(NotificationCenter.default.publisher(for: .init("ElgTickFirst"))) { _ in if let item = list.first { tick(item) } }
        }
    }

    private func row(_ item: ToDo) -> some View {
        HStack(spacing: 8) {
            Toggle(isOn: Binding(get: { item.done }, set: { _ in tick(item) })) {
                Struck(words: item.who.isEmpty ? item.what : "\(item.who): \(item.what)", part: item.done ? 1 : 0)
                    .foregroundStyle(item.done ? .secondary : .primary)
                    .animation(Motion.animation, value: item.done)
            }
            .toggleStyle(.checkbox).help(item.done ? "Take the tick back" : "Tick it off, here and in the note")
            Spacer(minLength: 8)
            Button("\(item.title) · \(item.day)") { open(item.path) }.buttonStyle(.plain).font(.caption).foregroundStyle(.secondary).lineLimit(1).help("Open the note")
        }
        .padding(.vertical, 3)
        // Gone before the next row has moved up over it.
        .transition(.asymmetric(insertion: .opacity, removal: .opacity.animation(Motion.moves ? .easeOut(duration: Motion.change / 3) : nil)))
    }

    private func tick(_ item: ToDo) {
        core.send("tick_todo", ["name": item.key])
        folded.remove(item.key)
        guard !item.done else { return }
        // A few seconds to change one's mind; then the row folds away.
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
            guard core.state.todo?.first(where: { $0.key == item.key })?.done == true else { return }
            withAnimation(Motion.animation) { _ = folded.insert(item.key) }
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
