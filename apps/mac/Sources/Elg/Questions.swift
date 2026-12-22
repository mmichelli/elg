import SwiftUI

/// A question asked in a meeting, and what was said next.  `have` is what
/// the folder of questions and answers holds: "nothing", "open" (no answer
/// yet) or "answer".
struct AskedQuestion: Decodable, Identifiable {
    let question: String; let by: String; let at: String; let said: String; let said_by: String; let have: String; let entry: String?
    var id: String { question }
}
struct OpenQuestion: Decodable, Identifiable { let question: String; let path: String; var id: String { path + question } }

/// The questions from a meeting, when it is over.  Nothing is added to the
/// folder of questions and answers without a click.
struct QuestionsView: View {
    @EnvironmentObject var core: Core
    @Environment(\.dismiss) var dismiss
    /// The saved meeting.
    let path: String
    let asked: [AskedQuestion]
    @State private var question = ""
    @State private var answer = ""

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("Questions from this meeting").font(.title2.bold())
                Spacer()
                Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
            }.padding(20)
            ScrollView {
                VStack(alignment: .leading, spacing: 26) {
                    Text("Add the ones worth keeping to your questions and answers. You can change the answer first.").foregroundStyle(.secondary)
                    ForEach(asked) { AskedRow(path: path, asked: $0) }
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Add a question of your own").font(.headline)
                        TextField("Question", text: $question)
                        AnswerBox(text: $answer)
                        Button("Add") {
                            core.send("add_question", ["path": path, "name": question, "text": answer]) { reply in
                                if reply.ok == true { question = ""; answer = "" }
                            }
                        }.disabled(question.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                }.padding([.horizontal, .bottom], 20).frame(maxWidth: .infinity, alignment: .leading)
            }
        }.frame(width: 620, height: 600)
    }
}

private struct AnswerBox: View {
    @Binding var text: String
    var body: some View {
        TextField("Answer", text: $text, axis: .vertical).lineLimit(2...8)
    }
}

private struct AskedRow: View {
    @EnvironmentObject var core: Core
    let path: String
    let asked: AskedQuestion
    @State private var answer: String
    @State private var added = false

    init(path: String, asked: AskedQuestion) {
        self.path = path
        self.asked = asked
        _answer = State(initialValue: asked.said)
    }

    var empty: Bool { answer.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    /// Without an answer it can still be added, once, to be answered later.
    var button: String {
        if added { return "Added" }
        return empty && asked.have == "nothing" ? "Add without an answer" : "Add"
    }
    var about: String {
        let by = "\(asked.by), \(asked.at)."
        if asked.have == "answer" { return "\(by) Already in your questions and answers." }
        if !asked.said.isEmpty { return "\(by) \(asked.said_by) said:" }
        return asked.have == "open" ? "\(by) Nobody answered. It is in your folder without an answer." : "\(by) Nobody answered."
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(asked.question).font(.headline).fixedSize(horizontal: false, vertical: true)
            Text(about).font(.caption).foregroundStyle(.secondary)
            if asked.have == "answer" {
                if let entry = asked.entry { Button("Open") { openNote(entry) } }
            } else {
                AnswerBox(text: $answer).disabled(added)
                Button(button) {
                    core.send("add_question", ["path": path, "name": asked.question, "text": answer]) { reply in added = reply.ok == true }
                }.disabled(added || (empty && asked.have == "open"))
            }
        }
    }
}

/// Offers a folder for questions and answers: make one, choose one, or neither.
struct QuestionsOffer: View {
    @EnvironmentObject var core: Core
    var body: some View {
        HStack(spacing: 8) {
            Text("Keep the answers you give often in a folder, and Elg finds them for you.")
            Spacer()
            Button("No thanks") { core.send("no_questions_folder") }.help("You can choose a folder in Settings later")
            Button("Choose…", action: choose).help("Use a folder you already have among your notes")
            Button("Create Q&A") { core.send("questions_folder") }.help("A new folder among your notes")
        }.padding(12).background(Theme.accent.opacity(0.1), in: RoundedRectangle(cornerRadius: 10))
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Use this folder"
        panel.message = "Choose the folder with your questions and answers, inside the one for your notes"
        if let vault = core.state.vault { panel.directoryURL = URL(fileURLWithPath: vault) }
        if panel.runModal() == .OK, let folder = panel.url { core.send("questions_folder", ["path": folder.path]) }
    }
}

/// The answers the user asked for with a key: that Elg is listening for the
/// rest of the question, then up to three to choose from, or that there are
/// none.  Like the line, it leaves the notes and the keyboard alone.
struct AnswerList: View {
    @EnvironmentObject var core: Core
    @EnvironmentObject var keys: Keys
    let list: Answers
    let run: (String) -> Void
    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 4) {
                if list.listening { Text("Listening…").foregroundStyle(.secondary) }
                else if list.found.isEmpty { Text("Nothing about that in your questions and answers").foregroundStyle(.secondary) }
                ForEach(Array(list.found.enumerated()), id: \.offset) { n, found in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(found.question).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                        Text(found.text).lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    // With several to choose from, the chosen one stands out.
                    .background(list.found.count > 1 && n == list.chosen ? Color.accentColor.opacity(0.14) : .clear, in: RoundedRectangle(cornerRadius: 6))
                    .contentShape(Rectangle())
                    .onTapGesture { core.send("choose_answer", ["index": n]) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if list.found.count > 1 { Button("Next") { run("answer-find") }.help("Go to the next answer \(keys.shown["answer-find"] ?? "")") }
            if !list.found.isEmpty {
                Button("Open") { run("answer-open") }.help("Open the answer \(keys.shown["answer-open"] ?? "")")
                Button("Link") { run("answer-link") }.help("Link to it in your notes \(keys.shown["answer-link"] ?? "")")
            }
            Button { core.send("put_away") } label: { Image(systemName: "xmark") }.buttonStyle(.borderless).help("Hide this answer").accessibilityLabel("Hide this answer")
        }
        .focusable(false)
        .padding(.leading, 6).padding(.trailing, 10).padding(.vertical, 8)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))
    }
}

/// The answer to a question that was just asked: one quiet line over the
/// lower edge.  It leaves the notes and the keyboard alone, and goes by itself.
struct AnswerLine: View {
    @EnvironmentObject var core: Core
    @EnvironmentObject var keys: Keys
    let answer: Answer
    let run: (String) -> Void
    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(answer.question).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                Text(answer.text).lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button("Open") { run("answer-open") }.help("Open the answer \(keys.shown["answer-open"] ?? "")")
            Button("Link") { run("answer-link") }.help("Link to it in your notes \(keys.shown["answer-link"] ?? "")")
            Button { core.send("put_away") } label: { Image(systemName: "xmark") }.buttonStyle(.borderless).help("Hide this answer").accessibilityLabel("Hide this answer")
        }
        .focusable(false)
        .padding(.leading, 14).padding(.trailing, 10).padding(.vertical, 8)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))
    }
}
