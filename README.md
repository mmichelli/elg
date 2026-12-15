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

The speech models are not bundled (about 800 MB). Download them once:

    scripts/get-models.sh            # Linux and Mac
    scripts\get-models.ps1           # Windows

When the models are present and `notetaker-engine` sits next to the app, the
app uses it automatically. The engine listens to the microphone ("Me") and to
what the computer plays (the other people, told apart by voice). Audio is held
in memory only until it is transcribed. `notetaker-engine --devices` lists the
audio sources it can see; `--mic NAME` / `--system NAME` choose others.

To try the app without a microphone, use the scripted demo engine:

    NOTETAKER_ENGINE=target/release/notetaker-engine-demo cargo run --release -p notetaker

### Transcriber settings and multilingual meetings

The app's data folder holds `transcriber.json` (written with defaults the
first time; edit it and restart the app). The data folder is
`~/.local/share/notetaker` on Linux, `~/Library/Application Support/NoteTaker`
on Mac and `%LOCALAPPDATA%\NoteTaker\data` on Windows.

    {
      "languages": ["en", "no"],
      "model": "",
      "microphone": "",
      "system_audio": "",
      "tell_speakers_apart": true
    }

- `languages` – the languages spoken in your meetings. Empty means any. With
  one language, detection is switched off. With several, each stretch of
  speech is checked and the detector may only choose among the ones you
  listed, which is what keeps a mixed meeting from being tagged wrongly.
  People can switch language mid-meeting; each line is transcribed in the
  language it was spoken in, and the saved transcript marks the language of
  each line when there was more than one.
- `model` – speech-model folder to prefer. Left empty, the main model
  (Parakeet v3, 25 European languages) is used where it knows the language and
  the Whisper model for anything else. Put a larger Whisper folder in the
  models folder for better results in those languages.
- `microphone`, `system_audio` – part of a device name; `"off"` for
  `system_audio` transcribes the microphone only.
- `tell_speakers_apart` – set to `false` for one-to-one calls.

### Who said what

Your microphone is always "Me". People on the call are told apart by voice.
Under the meeting title is a row with the people in the meeting: add their
names once with **+** (several at a time, separated by commas). While someone
talks, their name lights up. When a voice the app does not know yet is
talking, click that person's name (or press Ctrl 1–9, ⌘ 1–9 on Mac): their
lines get the name for the rest of the meeting, and the app keeps their voice
signature in `voices.json` in its data folder, so next time it lights up their
name by itself about a second and a half after they start talking. Naming a
speaker afterwards, in a saved meeting, teaches the app the voice as well.

### Finding a person's meetings, and follow-ups

Every saved meeting lists who was in it (`People: [[Tomas]], [[Lena]]`, so in
Obsidian each person's page links back to their meetings). The home screen
shows everyone you have met; click a person to see only their meetings. The
people on a saved meeting are clickable the same way. **Follow-up** on a saved
meeting starts a new one with the same people already listed and the earlier
decisions and action items copied into the notes.

During a meeting, **Transcript** (Ctrl T) shows what is being said beside your
notes. Notes are shown as formatted Markdown while you type.

A voice signature is a list of numbers, not audio; speech cannot be played
back from it. It stays on this computer. Delete a name from `voices.json` to
forget that person.

### Summary

Every saved meeting gets a short summary. It is made by a built-in summariser
that picks the most central lines of the transcript and quotes them, so it can
only say what was said. No language model is involved.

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
