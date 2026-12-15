import SwiftUI

enum Screen: Hashable { case meeting, summary, saved(String) }

@main
struct NoteTakerApp: App {
    @StateObject private var core = Core()
    var body: some Scene {
        WindowGroup("Note Taker") {
            ContentView().environmentObject(core).frame(minWidth: 560, minHeight: 420)
        }
        .defaultSize(width: 1100, height: 760)
        .commands { CommandGroup(replacing: .newItem) {} }
    }
}

struct ContentView: View {
    @EnvironmentObject var core: Core
    @State private var screen: Screen = .meeting
    @State private var columns: NavigationSplitViewVisibility = .detailOnly   // sidebar closed until asked for
    @State private var notes = ""
    @State private var title = ""
    @State private var lookup: LookupMode?
    @State private var countdown = 0
    @State private var naming = false
    @State private var namingIndex = 0
    @State private var voiceName = ""
    @State private var clock = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    var phase: String { core.state.phase }
    var open: Bool { phase == "recording" || phase == "stopped" }

    var body: some View {
        NavigationSplitView(columnVisibility: $columns) {
            Sidebar(screen: $screen).navigationSplitViewColumnWidth(min: 200, ideal: 240)
        } detail: {
            detail
                .toolbar {
                    ToolbarItem(placement: .principal) { titleView }
                    ToolbarItem(placement: .primaryAction) { status }
                }
        }
        .sheet(item: $lookup) { mode in
            LookupView(mode: mode) { text in notes += (notes.isEmpty || notes.hasSuffix("\n") ? "" : "\n") + text }
        }
        .alert("Note Taker", isPresented: Binding(get: { core.message != nil }, set: { if !$0 { core.message = nil } })) {
            Button("OK") { core.message = nil }
        } message: { Text(core.message ?? "") }
        .onChange(of: core.state.notes ?? "") { _, new in if new != notes { notes = new } }
        .onChange(of: core.state.title ?? "") { _, new in if new != title { title = new } }
        .onChange(of: phase) { old, new in
            // A stop can be undone for a few seconds; then the meeting is saved.
            if new == "stopped" { countdown = 5 }
            if new == "recording" || new == "stopped" { if case .saved = screen { screen = .meeting } }
        }
        .onAppear {
            GlobalHotKey.action = {
                NSApp.activate(ignoringOtherApps: true)
                if core.state.phase != "none" && lookup == nil { lookup = .lookup }
            }
            GlobalHotKey.register()
        }
        .onReceive(clock) { _ in
            if phase == "recording" { core.send("state") }
            if phase == "stopped" && countdown > 0 {
                countdown -= 1
                if countdown == 0 { save() }
            }
        }
    }

    @ViewBuilder var detail: some View {
        if phase == "none" {
            Welcome(text: "Choose your Obsidian vault folder to begin.", button: "Choose vault folder…") { core.chooseVault() }
        } else if case .saved(let path) = screen {
            SavedView(path: path, newMeeting: start).id(path)
        } else if !open {
            Welcome(text: "Notes and transcript stay on this Mac and are saved to your vault as Markdown.", button: "New meeting", key: "n", action: start)
        } else if screen == .summary {
            SummaryView(back: { screen = .meeting })
        } else {
            meeting
        }
    }

    var titleView: some View {
        Group {
            if open, screen == .meeting {
                TextField("Meeting title", text: $title)
                    .textFieldStyle(.plain).font(.headline).multilineTextAlignment(.center).frame(minWidth: 220)
                    .onSubmit { core.send("set_title", ["title": title]) }
            } else { Text(open ? (core.state.title ?? "") : "").font(.headline) }
        }
    }

    var status: some View {
        Group {
            if phase == "recording" {
                Label("Recording \(core.state.elapsed ?? "")" + (core.state.has_engine == true ? "" : " · notes only (speech models not installed)"), systemImage: "circle.fill")
                    .labelStyle(.titleAndIcon).foregroundStyle(.red).font(.callout)
            } else if phase == "stopped" {
                Text("Stopped at \(core.state.elapsed ?? "")").font(.callout).foregroundStyle(.secondary)
            }
        }
    }

    var meeting: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("Your notes (Markdown)").font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                    Spacer()
                    KeyButton("Load a note from your vault", keys: "⌘ L") { lookup = .load }.keyboardShortcut("l")
                }
                if let from = core.state.loaded_from, !from.isEmpty {
                    Text("Started from \(from.joined(separator: ", ")) (a copy; the original is not changed)").font(.caption)
                }
                TextEditor(text: $notes)
                    .font(.system(size: 15)).scrollContentBackground(.hidden)
                    .onChange(of: notes) { _, new in if new != (core.state.notes ?? "") { core.send("set_notes", ["text": new]) } }
            }
            .frame(maxWidth: 720).padding(.horizontal, 20).padding(.top, 20)
            .frame(maxWidth: .infinity)
            Divider()
            // Who is talking on the other side, and a quick way to name them.
            if let who = core.state.last_remote {
                HStack(spacing: 12) {
                    Text("\(phase == "recording" ? "Last to speak:" : "Last spoke:") \(who.speaker)").lineLimit(1)
                    Spacer()
                    KeyButton(who.unnamed ? "Who is this?" : "Rename", keys: "⌘ K") { voiceName = ""; namingIndex = who.index; naming = true }.keyboardShortcut("k")
                }
                .padding(.horizontal, 20).padding(.vertical, 8)
                .alert("Who is \(who.speaker)?", isPresented: $naming) {
                    TextField("Their name", text: $voiceName)
                    Button("Name") {
                        let name = voiceName.trimmingCharacters(in: .whitespaces)
                        if !name.isEmpty { core.send("relabel", ["index": namingIndex, "name": name, "all": true]) }
                    }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text("They just said: “\(who.text)”\n\nTheir lines get this name, and their voice is remembered on this Mac for later meetings.")
                }
                Divider()
            }
            if phase == "stopped" {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Recording stopped").font(.headline)
                        Text(countdown > 0 ? "Saving to your vault in \(countdown) second\(countdown == 1 ? "" : "s"). Nothing but text is kept." : "Not saved yet.").font(.caption)
                    }
                    Spacer()
                    KeyButton("Resume recording", keys: "⌘ Z", prominent: true) { countdown = 0; core.send("resume") }.keyboardShortcut("z")
                    Button("Save now", action: save)
                }.padding(.horizontal, 20).padding(.vertical, 12)
            } else {
                HStack(spacing: 12) {
                    KeyButton("Summary so far", keys: "⌘ M") { core.send("summarize"); screen = .summary }.keyboardShortcut("m")
                    KeyButton("Look up in vault", keys: "⌘ ⇧ Space") { lookup = .lookup }.keyboardShortcut(.space, modifiers: [.command, .shift])
                    Spacer()
                    KeyButton("Stop", keys: "⌘ ⇧ S") { core.send("set_notes", ["text": notes]); core.send("stop") }.keyboardShortcut("s", modifiers: [.command, .shift])
                }.padding(.horizontal, 20).padding(.vertical, 12)
            }
        }
    }

    func start() {
        if open { screen = .meeting; return }
        notes = ""; title = "Untitled meeting"
        core.send("start", ["title": title])
        screen = .meeting
    }

    func save() {
        countdown = 0
        core.send("set_notes", ["text": notes])
        core.send("save") { reply in if let p = reply.result?.saved { screen = .saved(p) } }
    }
}

struct Welcome: View {
    let text: String; let button: String; var key: KeyEquivalent? = nil; let action: () -> Void
    var body: some View {
        VStack(spacing: 14) {
            Text("No meeting open").font(.title2.weight(.semibold))
            Text(text).foregroundStyle(.secondary).multilineTextAlignment(.center)
            if let key {
                KeyButton(button, keys: "⌘ N", prominent: true, action: action).keyboardShortcut(key).controlSize(.large)
            } else {
                Button(button, action: action).buttonStyle(.borderedProminent).controlSize(.large)
            }
        }.padding(40).frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// A button that shows its shortcut, so the keys can be learned by looking.
struct KeyButton: View {
    let label: String; let keys: String; var prominent = false; let action: () -> Void
    init(_ label: String, keys: String, prominent: Bool = false, action: @escaping () -> Void) {
        self.label = label; self.keys = keys; self.prominent = prominent; self.action = action
    }
    var body: some View {
        let content = HStack(spacing: 8) {
            Text(label)
            Text(keys).font(.system(.caption, design: .monospaced)).opacity(0.7)
        }
        if prominent { Button(action: action) { content }.buttonStyle(.borderedProminent) }
        else { Button(action: action) { content } }
    }
}

struct Sidebar: View {
    @EnvironmentObject var core: Core
    @Binding var screen: Screen
    var body: some View {
        List {
            Section("Meetings") {
                if core.state.phase == "recording" || core.state.phase == "stopped" {
                    Button { screen = .meeting } label: {
                        VStack(alignment: .leading) {
                            Text(core.state.title ?? "")
                            Text(core.state.phase == "recording" ? "Recording now" : "Stopped, not saved yet").font(.caption).foregroundStyle(.secondary)
                        }
                    }.buttonStyle(.plain)
                }
                ForEach(core.state.library ?? []) { m in
                    Button { screen = .saved(m.path) } label: {
                        VStack(alignment: .leading) {
                            Text(m.title).lineLimit(1)
                            Text(m.date).font(.caption).foregroundStyle(.secondary)
                        }
                    }.buttonStyle(.plain)
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Vault: \(core.state.vault ?? "not chosen")").font(.caption).foregroundStyle(.secondary).lineLimit(2)
                Button("Change vault…") { core.chooseVault() }.buttonStyle(.link)
            }.frame(maxWidth: .infinity, alignment: .leading).padding(12)
        }
    }
}
