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
                Part("Still to do")
                if list.isEmpty { Text("Nothing left. Well done.").font(.reading).foregroundStyle(Theme.muted).padding(.vertical, 3) }
                ForEach(list.prefix(shown)) { row($0) }
                HStack(spacing: 14) {
                    if list.count > shown { Button("Show \(list.count - shown) more") { all = true } }
                    if everything.count > list.count {
                        Button("\(everything.count - list.count) done") { withAnimation(Motion.animation) { folded = [] } }
                    }
                }.buttonStyle(.link).font(.small)
            }
            .onReceive(NotificationCenter.default.publisher(for: .init("ElgTickFirst"))) { _ in if let item = list.first { tick(item) } }
        }
    }

    private func row(_ item: ToDo) -> some View {
        // Where it comes from stands on the first line of the words, as the box does, however many there are.
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Toggle(isOn: Binding(get: { item.done }, set: { _ in tick(item) })) {
                Struck(words: item.who.isEmpty ? item.what : "\(item.who): \(item.what)", part: item.done ? 1 : 0)
                    .font(.reading).foregroundStyle(item.done ? Theme.muted : Color.primary)
                    .animation(Motion.animation, value: item.done)
            }
            .toggleStyle(.checkbox)
            Spacer(minLength: 8)
            // As short as the core cuts it, it is shown whole: the words beside it take a second line.
            Button("\(item.beside) · \(item.day)") { open(item.path) }.buttonStyle(.plain).font(.small).foregroundStyle(Theme.muted).fixedSize()
                .accessibilityLabel("\(item.title) · \(item.day)")
        }
        .padding(.vertical, 5).frame(minHeight: 36)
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

/// Beside the red dot: which side Elg hears.  Each name stands after a mark that is drawn and is no letter, so
/// the marks are one size and no word moves when one changes: a disc where somebody speaks now, a ring where the
/// side is heard, and a dotted ring where it is not heard yet or has given no sound for a minute.
struct HearingView: View {
    let hears: Hearing
    var body: some View {
        HStack(spacing: 10) {
            ForEach(hears.sides ?? [], id: \.name) { side in
                // Told by the mark as well as by how strong the word is, not by colour alone.
                HStack(spacing: 4) {
                    mark(side.ring).frame(width: 9, height: 9)
                    Text(side.name).fontWeight(.medium)
                }
                .opacity(side.ring == "filled" ? 1 : 0.65)
                .accessibilityElement(children: .ignore).accessibilityLabel(side.says).help(side.says)
            }
        }.font(.small)
    }
    /// The dotted ring is six round dots.
    @ViewBuilder private func mark(_ ring: String) -> some View {
        if ring == "filled" { Circle() }
        else if ring == "whole" { Circle().strokeBorder(lineWidth: 1.5) }
        else { Circle().strokeBorder(style: StrokeStyle(lineWidth: 1.5, lineCap: .round, dash: [0.01, 3.92])) }
    }
}

/// A voice in a saved meeting that nobody has named: something it said, and who it may be.
struct WhoIs: View {
    let voice: Unnamed
    let names: [String]
    let named: (String) -> Void
    @State private var asking = false
    var body: some View {
        Button { asking = true } label: {
            Text("Who is \(voice.label)?").fontWeight(.medium).padding(.horizontal, 12).padding(.vertical, 5).foregroundStyle(Theme.accent).background(Theme.accent.opacity(0.12), in: Capsule())
        }
        .buttonStyle(.plain)
        .popover(isPresented: $asking, arrowEdge: .bottom) { WhoAsks(said: voice.said, names: names) { who in asking = false; named(who) } }
    }
}

/// What opens where Elg asks who a voice is, on a saved meeting and while one runs: what it said, the names it may
/// have, and a field for another.
struct WhoAsks: View {
    let said: String?
    let names: [String]
    let named: (String) -> Void
    @State private var name = ""
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let said { Text("“\(said)”").italic().foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true) }
            ForEach(names, id: \.self) { who in Button(who) { named(who) } }
            TextField("Their name", text: $name).textFieldStyle(.roundedBorder).onSubmit {
                let typed = name.trimmingCharacters(in: .whitespaces)
                if !typed.isEmpty { named(typed) }
            }
        }.padding(14).frame(width: 270)
    }
}
