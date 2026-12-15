# note-taker

A native, fully local meeting-notes app: Markdown notepad, who-said-what transcript,
summary on demand, and fast lookup in an Obsidian vault.

- `spec/` – TLA+ specification (`MeetingNotes.tla`) with five model-checking
  configurations. Run `./check.sh /path/to/tla2tools.jar` to check them all and
  `./mutants.py /path/to/tla2tools.jar` to confirm every deliberate break is caught.
- `design/` – UI design screens (light and dark) as HTML artboards.

## Building the Linux app

Needs Rust, GTK 4.12+ and libadwaita 1.5+ (`pacman -S gtk4 libadwaita` on Arch,
`apt install libgtk-4-dev libadwaita-1-dev` on Ubuntu).

    cargo run --release -p notetaker

The first start asks for your Obsidian vault folder.

### Transcription

The speech models are not bundled (about 700 MB). Download them once:

    scripts/get-models.sh            # Linux and Mac
    scripts\get-models.ps1           # Windows

When the models are present and `notetaker-engine` sits next to the app, the
app uses it automatically. The engine listens to the microphone ("Me") and to
what the computer plays (the other people, told apart by voice). Audio is held
in memory only until it is transcribed. `notetaker-engine --devices` lists the
audio sources it can see; `--mic NAME` / `--system NAME` choose others.

To try the app without a microphone, use the scripted demo engine:

    NOTETAKER_ENGINE=target/release/notetaker-engine-demo cargo run --release -p notetaker

### Summary by a local model (optional)

If you run a model server on this computer (Ollama, llama.cpp, LM Studio), the
app can ask it to write the summary when a meeting stops. Set
`NOTETAKER_LLM_URL=http://localhost:11434` and `NOTETAKER_LLM_MODEL=<name>`
(or `llm_url` / `llm_model` in the app's config file). Only addresses on this
computer are accepted.

- `crates/core` – shared logic for all platforms (meeting state, crash-safe
  storage, vault index, Markdown export). No `unsafe`.
- `crates/gtk` – the Linux app (GTK 4 / libadwaita).
- `crates/engine` – the transcription engine (helper process; the only part that links C++ model runtimes).
- `crates/engine-demo` – a scripted stand-in for it.
- `crates/service` – the core as a helper process, for the Mac and Windows apps.
- `packaging/arch` – PKGBUILD for Arch Linux.

## Building the Mac app

Needs Xcode 16+ and Rust, on macOS 14 or later:

    apps/mac/make-app.sh        # produces "target/Note Taker.app"

## Building the Windows app

Needs the .NET 8 SDK and Rust, on Windows 10 or 11:

    cargo build --release -p notetaker-service -p notetaker-engine-demo
    dotnet publish apps/windows/NoteTaker.csproj -c Release -p:Platform=x64 -o out
    copy target\release\notetaker-service.exe out\
    copy target\release\notetaker-engine-demo.exe out\
    out\NoteTaker.exe

The Mac (SwiftUI) and Windows (WinUI 3) apps are thin native views. All logic
lives in `crates/core`; they reach it through `crates/service`, a helper
process spoken to over standard input/output (no network, no FFI, no `unsafe`).
Every push builds all three apps in GitHub Actions and uploads them as artifacts.
