import SwiftUI

/// How meetings are transcribed, as kept in transcriber.json.
struct Transcriber: Codable {
    var languages: [String] = []
    var model = ""
    var microphone = ""
    var system_audio = ""
    var tell_speakers_apart = true
    /// The mode the next meeting opens in; chosen on the meeting, not here.
    var in_room = false
    var echo_cancelling = true
    var noise_removal = false
    var calendar = ""
    var offer_on_call = true
    var auto_start = false
    /// The folder with questions and answers, inside the vault; "" is "Q&A".
    var questions_folder = ""
    /// "" for Elg's own colours, "computer" for the Mac's.
    var colours = ""
    /// Whose keys the notepad knows: "", "vscode", "vim" or "emacs".
    var editor = ""
    /// "" for the models on this Mac, "openai" for OpenAI or a service like it.
    var service = ""
    var service_model = ""
    var service_address = ""
    /// Ask once a day whether there is a newer version of Elg.
    var ask_for_updates = true
}

/// Who writes the notes, as kept in writer.json: "" is the model on this Mac.
struct WrittenBy: Codable, Equatable {
    var by = ""
    var model = ""
    var address = ""
    var command = ""
}

/// The rows of Settings that say who writes the notes.  The key is only ever
/// sent to the core, never read back: `hasKey` says whether one is kept.
struct WriterSettings: View {
    @EnvironmentObject var core: Core
    @Binding var by: WrittenBy
    @Binding var hasKey: Bool
    @State private var key = ""

    var body: some View {
        Picker("Notes are written by", selection: $by.by) {
            Text("This Mac").tag("")
            Text("Claude (Anthropic API)").tag("anthropic")
            Text("OpenAI or similar").tag("openai")
            Text("A command of my own").tag("command")
        }
        .onChange(of: by.by) { _, _ in save() }
        .onDisappear(perform: save)
        if by.by == "anthropic" || by.by == "openai" {
            SecureField("API key", text: $key, prompt: Text(hasKey ? "saved" : "")).onSubmit(save)
            TextField("Model", text: $by.model, prompt: Text(by.by == "anthropic" ? "claude-opus-5-5 if left empty" : "")).onSubmit(save)
        }
        if by.by == "openai" {
            TextField("Address", text: $by.address, prompt: Text("if not OpenAI itself, e.g. http://localhost:11434/v1")).onSubmit(save)
        }
        if by.by == "command" {
            TextField("Command", text: $by.command, prompt: Text("e.g. claude -p")).onSubmit(save)
        }
    }

    func save() {
        guard let data = try? JSONEncoder().encode(by), let text = String(data: data, encoding: .utf8) else { return }
        var with = ["text": text]
        if !key.isEmpty { with["key"] = key }
        core.send("set_writer", with) { reply in
            if let has = reply.result?.has_key { hasKey = has; if has { key = "" } }
        }
    }
}

/// Settings: how meetings are transcribed and begin, where the notes go and
/// who writes them, and what Elg remembers.  Changes are kept as they are made
/// and used from the next time a recording starts.
struct SettingsView: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) private var dismiss
    @State private var t = Transcriber()
    @AppStorage("systemCalendar") private var systemCalendar = false
    @State private var languages = ""
    @State private var inputs: [String] = []
    @State private var loaded = false
    @State private var writer = WrittenBy()
    @State private var hasKey = false
    @State private var speechKey = ""
    @State private var hasSpeechKey = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("Settings").font(.heading(Scale.h3))
                Spacer()
                Button("Done") { save(); dismiss() }.keyboardShortcut(.defaultAction).mainButton()
            }.padding(20)
            Form {
                Section {
                    TextField("Languages spoken", text: $languages, prompt: Text("e.g. English, Norwegian")).onSubmit(save)
                    Picker("Microphone", selection: $t.microphone) {
                        Text("System default").tag("")
                        ForEach(inputs, id: \.self) { Text($0).tag($0) }
                    }
                    Toggle("Transcribe the other people", isOn: Binding(get: { t.system_audio != "off" }, set: { t.system_audio = $0 ? "" : "off" }))
                    Toggle("Tell the other people apart by voice", isOn: $t.tell_speakers_apart)
                    Picker("Meetings are transcribed by", selection: $t.service) {
                        Text("This Mac").tag("")
                        Text("OpenAI or similar").tag("openai")
                    }
                    if t.service == "openai" {
                        SecureField("API key", text: $speechKey, prompt: Text(hasSpeechKey ? "saved" : "")).onSubmit(save)
                        TextField("Model", text: $t.service_model, prompt: Text("e.g. gpt-4o-transcribe")).onSubmit(save)
                        TextField("Address", text: $t.service_address, prompt: Text("if not OpenAI itself")).onSubmit(save)
                    }
                } header: { Text("Transcription") } footer: {
                    // Only a meeting that runs is not changed by what is chosen here.
                    if core.state.phase == "recording" {
                        Text("Used from the next time you press Start.").foregroundStyle(Theme.muted).frame(maxWidth: .infinity, alignment: .leading).padding(.leading, 10)
                    }
                }
                Section("Starting a meeting") {
                    Toggle("Listen as soon as a meeting opens", isOn: $t.auto_start)
                    Toggle("Use this Mac's calendar", isOn: $systemCalendar)
                        .onChange(of: systemCalendar) { _, _ in SystemCalendar.read(into: core) }
                    TextField("Another calendar", text: $t.calendar, prompt: Text("its private address, or an .ics file")).onSubmit(save)
                    Toggle("Offer to take notes when a call starts", isOn: $t.offer_on_call)
                }
                Section("Your notes") {
                    LabeledContent("Folder") {
                        HStack {
                            Text(core.state.vault ?? "Not chosen yet").foregroundStyle(Theme.muted).lineLimit(1).truncationMode(.middle)
                            Button("Change…") { dismiss(); core.chooseVault() }
                        }
                    }
                    if loaded { WriterSettings(by: $writer, hasKey: $hasKey) }
                }
                let known = core.state.known_voices ?? [], words = core.state.words ?? []
                if !known.isEmpty || !words.isEmpty {
                    Section("What Elg remembers") {
                        ForEach(known, id: \.self) { name in
                            LabeledContent(name) { Button("Forget") { core.send("forget_voice", ["name": name]) } }
                        }
                        ForEach(words) { word in
                            LabeledContent { Button("Forget") { core.send("forget_word", ["name": word.heard]) } } label: { Text(word.right); Text("Heard as \(word.heard)") }
                        }
                    }
                }
                // What few people change.
                Section("More") {
                    Toggle("Check for updates", isOn: $t.ask_for_updates)
                    Picker("Colours", selection: $t.colours) {
                        Text("Elg").tag("")
                        Text("This Mac").tag("computer")
                    }
                    Picker("Keyboard shortcuts in the notes", selection: $t.editor) {
                        Text("Standard").tag("")
                        Text("VS Code").tag("vscode")
                        Text("Vim").tag("vim")
                        Text("Emacs").tag("emacs")
                    }
                    TextField("Folder for questions and answers", text: $t.questions_folder, prompt: Text("Q&A if left empty")).onSubmit(save)
                }
            }.formStyle(.grouped)
        }
        .frame(width: 560, height: 620)
        .onAppear {
            core.send("settings") { reply in
                if let got = reply.result?.transcriber { t = got; languages = got.languages.joined(separator: ", ") }
                inputs = reply.result?.inputs ?? []
                writer = reply.result?.writer ?? WrittenBy()
                hasKey = reply.result?.has_key ?? false
                hasSpeechKey = reply.result?.has_speech_key ?? false
                if !t.microphone.isEmpty, !inputs.contains(t.microphone) { inputs.append(t.microphone) }
                loaded = true
            }
        }
        .onChange(of: t.colours) { _, _ in save() }
        .onChange(of: t.editor) { _, _ in save() }
        .onChange(of: t.microphone) { _, _ in save() }
        .onChange(of: t.system_audio) { _, _ in save() }
        .onChange(of: t.tell_speakers_apart) { _, _ in save() }
        .onChange(of: t.ask_for_updates) { _, _ in save() }
        .onChange(of: t.offer_on_call) { _, _ in save() }
        .onChange(of: t.auto_start) { _, _ in save() }
        .onChange(of: t.service) { _, _ in save() }
    }

    func save() {
        guard loaded else { return }
        t.languages = languages.split(whereSeparator: { ", ;".contains($0) }).map { $0.lowercased() }
        guard let data = try? JSONEncoder().encode(t), let text = String(data: data, encoding: .utf8) else { return }
        var with = ["text": text]
        // A key goes to the core only when one was typed; the kept one is never read back.
        if !speechKey.isEmpty { with["key"] = speechKey; speechKey = ""; hasSpeechKey = true }
        core.send("set_settings", with)
    }
}

