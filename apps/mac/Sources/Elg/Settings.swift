import SwiftUI

/// How meetings are transcribed, as kept in transcriber.json.
struct Transcriber: Codable {
    var languages: [String] = []
    var model = ""
    var microphone = ""
    var system_audio = ""
    var tell_speakers_apart = true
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

/// The part of Settings that says who writes the notes.  The key is only ever
/// sent to the core, never read back: `hasKey` says whether one is kept.
struct WriterSettings: View {
    @EnvironmentObject var core: Core
    @Binding var by: WrittenBy
    @Binding var hasKey: Bool
    @State private var key = ""

    var about: String {
        switch by.by {
        case "": return "A model on this Mac writes the notes. Nothing leaves the Mac."
        case "command": return "When a meeting's notes are written, its notes and transcript are handed to the command. Where they go from there is up to the command."
        default: return "When a meeting's notes are written, its notes and transcript are sent to the provider, under your own account and key. Audio is never sent, and nothing else is. This needs an API key, which is separate from a chat subscription."
        }
    }

    var body: some View {
        Section {
            Picker("Notes are written by", selection: $by.by) {
                Text("This Mac").tag("")
                Text("Claude (Anthropic API)").tag("anthropic")
                Text("OpenAI, or a service like it").tag("openai")
                Text("A command of my own").tag("command")
            }
            if by.by == "anthropic" || by.by == "openai" {
                SecureField("API key", text: $key, prompt: Text(hasKey ? "One is kept; type to replace it" : "")).onSubmit(save)
                TextField("Model", text: $by.model, prompt: Text(by.by == "anthropic" ? "claude-opus-5-5 if left empty" : "the provider's name for it")).onSubmit(save)
            }
            if by.by == "openai" {
                TextField("Address", text: $by.address, prompt: Text("if not OpenAI itself, e.g. http://localhost:11434/v1")).onSubmit(save)
            }
            if by.by == "command" {
                TextField("Command", text: $by.command, prompt: Text("reads the request, prints the notes, e.g. claude -p")).onSubmit(save)
            }
        } header: { Text("Written notes") } footer: { Text(about).foregroundStyle(.secondary) }
        .onChange(of: by.by) { _, _ in save() }
        .onDisappear(perform: save)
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

/// Settings: where the vault is, how meetings are transcribed, and the
/// voices the app remembers.  Changes are kept as they are made and used
/// from the next time a recording starts.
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
                Text("Settings").font(.title2.bold())
                Spacer()
                Button("Done") { save(); dismiss() }.keyboardShortcut(.defaultAction)
            }.padding(20)
            Form {
                Section("Vault") {
                    LabeledContent("Obsidian vault folder") {
                        HStack {
                            Text(core.state.vault ?? "Not chosen yet").foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                            Button("Change…") { dismiss(); core.chooseVault() }
                        }
                    }
                    TextField("Questions and answers", text: $t.questions_folder, prompt: Text("a folder in the vault (Q&A if left empty)")).onSubmit(save)
                }
                Section("Appearance") {
                    Picker(selection: $t.colours) {
                        Text("Elg").tag("")
                        Text("This Mac").tag("computer")
                    } label: { Text("Colours"); Text("Light or dark follows the Mac.") }
                }
                Section("Writing") {
                    Picker(selection: $t.editor) {
                        Text("Standard").tag("")
                        Text("VS Code").tag("vscode")
                        Text("Vim").tag("vim")
                        Text("Emacs").tag("emacs")
                    } label: { Text("Keys in the notes"); Text("The keys your hands know from another editor.") }
                }
                Section {
                    TextField("Languages spoken", text: $languages, prompt: Text("e.g. English, Norwegian (any if left empty)")).onSubmit(save)
                    Picker("Microphone", selection: $t.microphone) {
                        Text("System default").tag("")
                        ForEach(inputs, id: \.self) { Text($0).tag($0) }
                    }
                    Toggle(isOn: Binding(get: { t.system_audio != "off" }, set: { t.system_audio = $0 ? "" : "off" })) {
                        Text("Transcribe the other people")
                        Text("Listens to what the computer plays. When it's off, only your microphone is heard.")
                    }
                    Toggle(isOn: $t.tell_speakers_apart) { Text("Tell the other speakers apart"); Text("Tells them apart by voice. Turn it off for one-to-one calls.") }
                    Toggle(isOn: $t.in_room) { Text("Everyone is in the room"); Text("Tells apart the voices around this computer, not only those on the call. Name your own voice once.") }
                    Toggle(isOn: $t.echo_cancelling) { Text("Cancel echo"); Text("On loudspeakers, keeps the others' voices out of your own lines. Does nothing with headphones.") }
                    Toggle(isOn: $t.noise_removal) { Text("Remove background noise"); Text("Rarely needed: the speech model copes with noise by itself.") }
                    Picker("Speech is turned into text by", selection: $t.service) {
                        Text("This Mac").tag("")
                        Text("OpenAI, or a service like it").tag("openai")
                    }
                    if t.service == "openai" {
                        SecureField("API key", text: $speechKey, prompt: Text(hasSpeechKey ? "One is kept; type to replace it" : "")).onSubmit(save)
                        TextField("Model", text: $t.service_model, prompt: Text("e.g. gpt-4o-transcribe")).onSubmit(save)
                        TextField("Address", text: $t.service_address, prompt: Text("if not OpenAI itself")).onSubmit(save)
                    }
                } header: { Text("Transcription") } footer: {
                    Text(t.service == "openai"
                         ? "Each piece of speech, yours and the others', is sent to the service as it is said, under your own account and key. Nothing is kept as audio. Voices are still told apart on this Mac. Used from the next time a recording starts."
                         : "Used from the next time a recording starts.").foregroundStyle(.secondary)
                }
                Section {
                    Toggle(isOn: $t.auto_start) { Text("Listen as soon as a meeting opens"); Text("When it's off, you have time to write the agenda and let everyone arrive, and Elg listens when you press Start.") }
                    Toggle(isOn: $systemCalendar) { Text("Use this Mac's calendar"); Text("The accounts set up in the Calendar app. The Mac asks for your permission once.") }
                        .onChange(of: systemCalendar) { _, _ in SystemCalendar.read(into: core) }
                    TextField("Another calendar", text: $t.calendar, prompt: Text("an .ics file, or its private address")).onSubmit(save)
                    Toggle(isOn: $t.offer_on_call) { Text("Offer to take notes when a call starts"); Text("When another app starts using the microphone. Nothing is recorded until you say so.") }
                } header: { Text("Starting a meeting") } footer: {
                    Text("A new meeting takes its title and people from the calendar event that is on. The calendar is only read; nothing about your meetings is sent.").foregroundStyle(.secondary)
                }
                Section {
                    Toggle(isOn: $t.ask_for_updates) { Text("Ask once a day whether there's a newer version"); Text("Elg asks GitHub, and the question carries nothing of yours. When there is one, the home screen says so.") }
                } header: { Text("Updates") }
                if loaded { WriterSettings(by: $writer, hasKey: $hasKey) }
                Section {
                    let known = core.state.known_voices ?? []
                    if known.isEmpty { Text("Nobody yet. Name a speaker in a meeting and their voice is remembered.").foregroundStyle(.secondary) }
                    ForEach(known, id: \.self) { name in
                        LabeledContent(name) { Button("Forget") { core.send("forget_voice", ["name": name]) } }
                    }
                } header: { Text("Voices Elg remembers") } footer: {
                    Text("People you have named are recognised in later meetings. What is kept is a list of numbers describing the voice, not audio.").foregroundStyle(.secondary)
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
        .onChange(of: t.in_room) { _, _ in save() }
        .onChange(of: t.echo_cancelling) { _, _ in save() }
        .onChange(of: t.noise_removal) { _, _ in save() }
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
