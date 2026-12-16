import SwiftUI

/// How meetings are transcribed, as kept in transcriber.json.
struct Transcriber: Codable {
    var languages: [String] = []
    var model = ""
    var microphone = ""
    var system_audio = ""
    var tell_speakers_apart = true
    var echo_cancelling = true
    var noise_removal = false
    var calendar = ""
    var offer_on_call = true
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
                }
                Section {
                    TextField("Languages spoken", text: $languages, prompt: Text("e.g. en, no (empty for any)")).onSubmit(save)
                    Picker("Microphone", selection: $t.microphone) {
                        Text("System default").tag("")
                        ForEach(inputs, id: \.self) { Text($0).tag($0) }
                    }
                    Toggle(isOn: Binding(get: { t.system_audio != "off" }, set: { t.system_audio = $0 ? "" : "off" })) {
                        Text("Transcribe the other people")
                        Text("Listens to what the computer plays. Off: only your microphone.")
                    }
                    Toggle(isOn: $t.tell_speakers_apart) { Text("Tell the other speakers apart"); Text("By voice. Turn off for one-to-one calls.") }
                    Toggle(isOn: $t.echo_cancelling) { Text("Cancel echo"); Text("On loudspeakers, keeps the others' voices out of your own lines. Does nothing with headphones.") }
                    Toggle(isOn: $t.noise_removal) { Text("Remove background noise"); Text("Rarely needed: the speech model copes with noise by itself.") }
                } header: { Text("Transcription") } footer: { Text("Used from the next time a recording starts.").foregroundStyle(.secondary) }
                Section {
                    Toggle(isOn: $systemCalendar) { Text("Use this Mac's calendar"); Text("The accounts set up in the Calendar app. The Mac asks for your permission once.") }
                        .onChange(of: systemCalendar) { _, _ in SystemCalendar.read(into: core) }
                    TextField("Another calendar", text: $t.calendar, prompt: Text("an .ics file, or its private address")).onSubmit(save)
                    Toggle(isOn: $t.offer_on_call) { Text("Offer to take notes when a call starts"); Text("When another app starts using the microphone. Nothing is recorded until you say so.") }
                } header: { Text("Starting a meeting") } footer: {
                    Text("A new meeting takes its title and people from the calendar event that is on. The calendar is only read; nothing about your meetings is sent.").foregroundStyle(.secondary)
                }
                Section {
                    let known = core.state.known_voices ?? []
                    if known.isEmpty { Text("Nobody yet. Name a speaker in a meeting and their voice is remembered.").foregroundStyle(.secondary) }
                    ForEach(known, id: \.self) { name in
                        LabeledContent(name) { Button("Forget") { core.send("forget_voice", ["name": name]) } }
                    }
                } header: { Text("Voices the app remembers") } footer: {
                    Text("People you have named are recognised in later meetings. What is kept is a list of numbers describing the voice, not audio.").foregroundStyle(.secondary)
                }
            }.formStyle(.grouped)
        }
        .frame(width: 560, height: 620)
        .onAppear {
            core.send("settings") { reply in
                if let got = reply.result?.transcriber { t = got; languages = got.languages.joined(separator: ", ") }
                inputs = reply.result?.inputs ?? []
                if !t.microphone.isEmpty, !inputs.contains(t.microphone) { inputs.append(t.microphone) }
                loaded = true
            }
        }
        .onChange(of: t.microphone) { _, _ in save() }
        .onChange(of: t.system_audio) { _, _ in save() }
        .onChange(of: t.tell_speakers_apart) { _, _ in save() }
        .onChange(of: t.echo_cancelling) { _, _ in save() }
        .onChange(of: t.noise_removal) { _, _ in save() }
        .onChange(of: t.offer_on_call) { _, _ in save() }
    }

    func save() {
        guard loaded else { return }
        t.languages = languages.split(whereSeparator: { ", ;".contains($0) }).map { $0.lowercased() }
        guard let data = try? JSONEncoder().encode(t), let text = String(data: data, encoding: .utf8) else { return }
        core.send("set_settings", ["text": text])
    }
}
