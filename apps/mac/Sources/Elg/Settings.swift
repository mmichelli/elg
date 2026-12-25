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

/// The part of Settings that says who writes the notes.  The key is only ever
/// sent to the core, never read back: `hasKey` says whether one is kept.
struct WriterSettings: View {
    @EnvironmentObject var core: Core
    @Binding var by: WrittenBy
    @Binding var hasKey: Bool
    @State private var key = ""

    var about: String {
        switch by.by {
        case "": return "The notes are written on this Mac. Nothing leaves it."
        case "command": return "When a meeting's notes are written, its notes and transcript are handed to the command. Where they go from there is up to the command."
        default: return "When a meeting's notes are written, its notes and transcript are sent to the service, under your own account and key. Nothing else is sent, and never audio."
        }
    }

    var body: some View {
        Section {
            Picker("Notes are written by", selection: $by.by) {
                Text("This Mac").tag("")
                Text("Claude (Anthropic API)").tag("anthropic")
                Text("OpenAI or similar").tag("openai")
                Text("A command of my own").tag("command")
            }
            if by.by == "anthropic" || by.by == "openai" {
                SecureField("API key", text: $key, prompt: Text(hasKey ? "one is saved; type to replace it" : "separate from a chat subscription")).onSubmit(save)
                TextField("Model", text: $by.model, prompt: Text(by.by == "anthropic" ? "claude-opus-5-5 if left empty" : "as the service names it")).onSubmit(save)
            }
            if by.by == "openai" {
                TextField("Address", text: $by.address, prompt: Text("if not OpenAI itself, e.g. http://localhost:11434/v1")).onSubmit(save)
            }
            if by.by == "command" {
                TextField("Command", text: $by.command, prompt: Text("reads the request, prints the notes, e.g. claude -p")).onSubmit(save)
            }
        } footer: { Text(about).explains() }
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
                Text("Settings").font(.heading(Scale.h3))
                Spacer()
                Button("Done") { save(); dismiss() }.keyboardShortcut(.defaultAction).mainButton()
            }.padding(20)
            Form {
                // First what nobody can see for themselves; it follows what is chosen below.
                if let sent = core.state.what_leaves {
                    Section("What leaves this Mac") {
                        VStack(alignment: .leading, spacing: 4) { ForEach(sent, id: \.self) { Text($0) } }.fixedSize(horizontal: false, vertical: true)
                    }
                }
                Section {
                    TextField("Languages spoken", text: $languages, prompt: Text("e.g. English, Norwegian (any if left empty)")).onSubmit(save)
                    Picker("Microphone", selection: $t.microphone) {
                        Text("System default").tag("")
                        ForEach(inputs, id: \.self) { Text($0).tag($0) }
                    }
                    Toggle(isOn: Binding(get: { t.system_audio != "off" }, set: { t.system_audio = $0 ? "" : "off" })) {
                        Text("Transcribe the other people")
                        Text("Listens to what the computer plays.")
                    }
                    Toggle(isOn: $t.tell_speakers_apart) { Text("Tell the other people apart by voice"); Text("So the transcript says who said what. Turn it off for one-to-one calls.") }
                } header: { Text("Transcription") } footer: { Text("Used from the next time you press Start.").explains() }
                Section {
                    Toggle(isOn: $t.auto_start) { Text("Listen as soon as a meeting opens"); Text("When it's off, Elg waits for you to press Start.") }
                    Toggle(isOn: $systemCalendar) { Text("Use this Mac's calendar"); Text("The accounts set up in the Calendar app. The Mac asks for your permission once.") }
                        .onChange(of: systemCalendar) { _, _ in SystemCalendar.read(into: core) }
                    TextField("Another calendar", text: $t.calendar, prompt: Text("its private address, or an .ics file")).onSubmit(save)
                    Toggle(isOn: $t.offer_on_call) { Text("Offer to take notes when a call starts"); Text("When another app starts using the microphone. Elg doesn't listen until you say so.") }
                } header: { Text("Starting a meeting") } footer: {
                    Text("With a calendar, a new meeting takes its title and people from the event that is on. Whoever has a calendar's private address can read that calendar, so Elg keeps the address on this Mac.").explains()
                }
                Section("Your notes") {
                    LabeledContent("Folder") {
                        HStack {
                            Text(core.state.vault ?? "Not chosen yet").foregroundStyle(Theme.muted).lineLimit(1).truncationMode(.middle)
                            Button("Change…") { dismiss(); core.chooseVault() }
                        }
                    }
                }
                Section {
                    let known = core.state.known_voices ?? [], words = core.state.words ?? []
                    if known.isEmpty && words.isEmpty { Text("Nothing yet. Name a speaker or correct a word in a meeting, and Elg remembers it.").foregroundStyle(Theme.muted) }
                    ForEach(known, id: \.self) { name in
                        LabeledContent(name) { Button("Forget") { core.send("forget_voice", ["name": name]) } }
                    }
                    ForEach(words) { word in
                        LabeledContent { Button("Forget") { core.send("forget_word", ["name": word.heard]) } } label: { Text(word.right); Text("Heard as \(word.heard)") }
                    }
                } header: { Text("What Elg remembers") } footer: {
                    if !(core.state.known_voices ?? []).isEmpty || !(core.state.words ?? []).isEmpty {
                        Text("People you have named are recognised in later meetings, and a word you corrected is written your way from then on. Of a voice, Elg keeps a list of numbers that describe it, not audio.").explains()
                    }
                }
                Section {
                    Picker("Meetings are transcribed by", selection: $t.service) {
                        Text("This Mac").tag("")
                        Text("OpenAI or similar").tag("openai")
                    }
                    if t.service == "openai" {
                        SecureField("API key", text: $speechKey, prompt: Text(hasSpeechKey ? "one is saved; type to replace it" : "separate from a chat subscription")).onSubmit(save)
                        TextField("Model", text: $t.service_model, prompt: Text("e.g. gpt-4o-transcribe")).onSubmit(save)
                        TextField("Address", text: $t.service_address, prompt: Text("if not OpenAI itself")).onSubmit(save)
                    }
                } header: { Text("Who does the work") } footer: {
                    if t.service == "openai" {
                        Text("Each piece of speech, yours and the others', is sent to the service as it is said, under your own account and key. Nothing is kept here as audio. Voices are still told apart on this Mac. Used from the next time you press Start.").explains()
                    }
                }
                if loaded { WriterSettings(by: $writer, hasKey: $hasKey) }
                Section {
                    Toggle(isOn: $t.ask_for_updates) { Text("Ask once a day whether there's a newer version"); Text("Elg asks GitHub, and sends nothing about you or your meetings.") }
                } header: { Text("Elg itself") }
                // What few people change.
                Section("More") {
                    Picker(selection: $t.colours) {
                        Text("Elg").tag("")
                        Text("This Mac").tag("computer")
                    } label: { Text("Colours"); Text("Light or dark follows the Mac.") }
                    Picker(selection: $t.editor) {
                        Text("Standard").tag("")
                        Text("VS Code").tag("vscode")
                        Text("Vim").tag("vim")
                        Text("Emacs").tag("emacs")
                    } label: { Text("Keyboard shortcuts in the notes") }
                    TextField("Folder for questions and answers", text: $t.questions_folder, prompt: Text("in your notes (Q&A if left empty)")).onSubmit(save)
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

private extension View {
    /// The words under a group of settings, from its left edge.
    func explains() -> some View { foregroundStyle(Theme.muted).multilineTextAlignment(.leading).frame(maxWidth: .infinity, alignment: .leading).padding(.leading, 10) }
}
