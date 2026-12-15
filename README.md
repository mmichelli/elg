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

The first start asks for your Obsidian vault folder. Real audio capture and
speech models are not wired in yet; to try the whole flow with a scripted
conversation, build the demo engine and point the app at it:

    cargo build --release -p notetaker-engine-demo
    NOTETAKER_ENGINE=target/release/notetaker-engine-demo cargo run --release -p notetaker

- `crates/core` – shared logic for all platforms (meeting state, crash-safe
  storage, vault index, Markdown export). No `unsafe`.
- `crates/gtk` – the Linux app (GTK 4 / libadwaita).
- `crates/engine-demo` – a stand-in transcription engine.
