# Elg for developers

How Elg is built, how to build it, and how its promises are checked. (The
code still uses the working name `note-taker` / `notetaker-*`.)

## Building the Linux app

Needs Rust, GTK 4.12+ and libadwaita 1.5+ (`pacman -S gtk4 libadwaita` on Arch,
`apt install libgtk-4-dev libadwaita-1-dev` on Ubuntu).

    cargo run --release -p notetaker

The first start asks for your Obsidian vault folder. To try it without a
microphone, use the scripted demo engine:

    NOTETAKER_ENGINE=target/release/notetaker-engine-demo cargo run --release -p notetaker

## Building the Mac app

Needs Xcode 16+, Rust and CMake, on macOS 14 or later:

    apps/mac/make-app.sh        # produces "target/Note Taker.app" and target/NoteTaker.dmg

## Building the Windows app

Needs the .NET 8 SDK, Rust, CMake and LLVM (Clang), on Windows 10 or 11:

    cargo build --release -p notetaker-service -p notetaker-engine-demo
    dotnet publish apps/windows/NoteTaker.csproj -c Release -p:Platform=x64 -o out
    copy target\release\notetaker-service.exe out\
    copy target\release\notetaker-engine-demo.exe out\
    out\NoteTaker.exe

The Mac (SwiftUI) and Windows (WinUI 3) apps are thin native views. All logic
lives in `crates/core`; they reach it through `crates/service`, a helper
process spoken to over standard input/output (no network, no FFI, no `unsafe`).
Every push builds all three apps in GitHub Actions and uploads them as artifacts.

## Layout

- `crates/core` – shared logic for all platforms (meeting state, crash-safe
  storage, vault index, Markdown export). No `unsafe`.
- `crates/gtk` – the Linux app (GTK 4 / libadwaita).
- `crates/mcp` – `notetaker-mcp`, the server an AI assistant uses to look after the app.
- `crates/engine` – the transcription engine (a helper process that links a C++ model runtime).
- `crates/writer` – `notetaker-writer`, the helper that writes the notes (links llama.cpp, C++). These two
  helpers are the only places C++ runs, each in a process of its own; build the writer with
  `scripts/build-writer.sh` (needs CMake and Clang).
- `crates/engine-demo` – a scripted stand-in for it.
- `crates/service` – the core as a helper process, for the Mac and Windows apps.
- `packaging/` – PKGBUILD for Arch Linux, the Linux tarball installer, the Windows installer script, and the icon.
- `spec/` – the TLA+ specification (`MeetingNotes.tla`): the promises the app
  makes, as properties, with eleven model-checking configurations. Run
  `./check.sh /path/to/tla2tools.jar` to check them all and
  `./mutants.py /path/to/tla2tools.jar` to confirm every deliberate break is
  caught. A change to a rule changes the spec first.
- `design/` – UI design screens (light and dark) as HTML artboards.
- `docs/superpowers/` – designs and implementation plans.
- `docs/competitors.md` – how Elg compares with Granola and the open-source note-takers.

## The checklist checker

`notetaker-checker`, beside the app, is told each finished turn and the open
checklist items, one JSON line each way, and answers which items the turn
settled (see `crates/core/src/checker.rs`). It only judges: the core decides
what may be ticked. Any program that speaks the protocol works, which is how
the checklist is tested before the real model lands:

    {"id": 7, "turn": "Pricing stays as it is.", "lang": "en", "items": ["pricing"]}
    {"id": 7, "settled": [0], "kind": "decision"}

## Tests

    cargo test --workspace --exclude notetaker-engine
    spec/check.sh /path/to/tla2tools.jar && spec/mutants.py /path/to/tla2tools.jar
