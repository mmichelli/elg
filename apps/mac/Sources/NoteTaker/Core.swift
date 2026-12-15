// The Mac app draws what the shared Rust core tells it.  The core runs as a
// helper process inside the app bundle and is spoken to over its standard
// input and output, one JSON object per line.  No network is involved.
import Foundation
import SwiftUI

struct Seg: Decodable, Identifiable {
    let index: Int; let at: String; let speaker: String; let text: String; let kind: String; let keep: Bool
    var id: Int { index }
}
struct SummaryState: Decodable {
    let upto: Int; let until: String; let more: Bool
    let decisions: [Seg]; let actions: [Seg]; let questions: [Seg]
}
struct SavedMeeting: Decodable, Identifiable, Hashable {
    let path: String; let title: String; let date: String
    var id: String { path }
}
struct AppState: Decodable {
    var phase: String = "none"
    var title: String?
    var notes: String?
    var loaded_from: [String]?
    var elapsed: String?
    var has_engine: Bool?
    var enhancing: Bool?
    var enhanced: Bool?
    var save_wait: Int?
    var segments: [Seg]?
    var summary: SummaryState?
    var library: [SavedMeeting]?
    var vault: String?
}
struct Hit: Decodable, Identifiable {
    let path: String; let title: String; let folder: String; let excerpt: String; let modified: Double
    var id: String { path }
}
struct ReplyResult: Decodable { var hits: [Hit]?; var text: String?; var saved: String?; var renamed: Int? }
struct Reply: Decodable {
    var id: Int?; var ok: Bool?; var error: String?; var event: String?; var state: AppState?; var result: ReplyResult?
}

final class Core: ObservableObject {
    @Published var state = AppState()
    @Published var message: String?

    private var process: Process?
    private var input: FileHandle?
    private var buffer = Data()
    private var nextId = 1
    private var waiting: [Int: (Reply) -> Void] = [:]

    init() {
        let p = Process()
        let env = ProcessInfo.processInfo.environment
        p.executableURL = env["NOTETAKER_SERVICE"].map { URL(fileURLWithPath: $0) }
            ?? Bundle.main.url(forAuxiliaryExecutable: "notetaker-service")
            ?? Bundle.main.bundleURL.appendingPathComponent("notetaker-service")
        let stdin = Pipe(), stdout = Pipe()
        p.standardInput = stdin
        p.standardOutput = stdout
        stdout.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            if data.isEmpty { return }
            DispatchQueue.main.async { self?.receive(data) }
        }
        do {
            try p.run()
            process = p
            input = stdin.fileHandleForWriting
        } catch {
            message = "The app's core could not be started: \(error.localizedDescription)"
        }
        if let vault = UserDefaults.standard.string(forKey: "vault") { open(vault: vault) }
    }

    deinit { process?.terminate() }

    private func receive(_ data: Data) {
        buffer.append(data)
        while let nl = buffer.firstIndex(of: 0x0A) {
            let line = buffer.subdata(in: buffer.startIndex..<nl)
            buffer.removeSubrange(buffer.startIndex...nl)
            guard let reply = try? JSONDecoder().decode(Reply.self, from: line) else { continue }
            if let s = reply.state { state = s }
            if reply.ok == false, let e = reply.error { message = e }
            if let id = reply.id, let done = waiting.removeValue(forKey: id) { done(reply) }
        }
    }

    func send(_ cmd: String, _ args: [String: Any] = [:], then: ((Reply) -> Void)? = nil) {
        var body = args
        body["cmd"] = cmd
        body["id"] = nextId
        if let then { waiting[nextId] = then }
        nextId += 1
        guard let input, var data = try? JSONSerialization.data(withJSONObject: body) else { return }
        data.append(0x0A)
        try? input.write(contentsOf: data)
    }

    func open(vault: String) {
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("NoteTaker")
        let engine = ProcessInfo.processInfo.environment["NOTETAKER_ENGINE"] ?? UserDefaults.standard.string(forKey: "engine") ?? ""
        let env = ProcessInfo.processInfo.environment
        let llmUrl = env["NOTETAKER_LLM_URL"] ?? UserDefaults.standard.string(forKey: "llm_url") ?? ""
        let llmModel = env["NOTETAKER_LLM_MODEL"] ?? UserDefaults.standard.string(forKey: "llm_model") ?? ""
        send("open", ["data_dir": support.path, "vault": vault, "engine": engine, "llm_url": llmUrl, "llm_model": llmModel]) { reply in
            if reply.ok == true { UserDefaults.standard.set(vault, forKey: "vault") }
        }
    }

    func chooseVault() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Use this vault"
        panel.message = "Choose your Obsidian vault folder"
        if panel.runModal() == .OK, let url = panel.url { open(vault: url.path) }
    }
}

/// The lookup key works from any app: ⌘⇧Space brings Note Taker forward
/// with the vault window open.
import Carbon.HIToolbox

enum GlobalHotKey {
    static var action: (() -> Void)?
    private static var registered = false

    static func register() {
        if registered { return }
        registered = true
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
            DispatchQueue.main.async { GlobalHotKey.action?() }
            return noErr
        }, 1, &spec, nil, nil)
        var ref: EventHotKeyRef?
        let id = EventHotKeyID(signature: OSType(0x4E_54_4B_52), id: 1)
        RegisterEventHotKey(UInt32(kVK_Space), UInt32(cmdKey | shiftKey), id, GetApplicationEventTarget(), 0, &ref)
    }
}
