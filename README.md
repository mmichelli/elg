# note-taker

A native meeting-notes app that is local unless you choose otherwise: Markdown
notepad, who-said-what transcript, finished notes, and fast lookup in an
Obsidian vault. Speech is transcribed and notes are written on your own
computer; if you prefer, either can be handed to OpenAI, Claude or another
service instead.

## What it does for you

- **Starts by itself, almost.** When a call app starts using the microphone the
  app offers to take notes (in its window and as a notification). With a
  calendar set, the meeting arrives with its title and people filled in, and,
  for a meeting that repeats, with what was decided last time.
- **Writes the notes.** After a meeting is saved, a small language model on
  your computer writes the notes from what you typed and what was said: topics,
  decisions, and action items as tick-boxes with the person's name. It takes a
  minute or two. What you typed stays underneath; the transcript is one click away, in a file of its own.
- **Keeps everything on the machine.** No bot joins the call, no audio is
  kept, and nothing about a meeting is sent anywhere, unless you yourself
  choose a service to transcribe or a provider to write the notes (see
  *Having a service transcribe* and *Having a provider write the notes*).

See `docs/competitors.md` for how this compares with Granola and the others.

- `spec/` – TLA+ specification (`MeetingNotes.tla`) with ten model-checking
  configurations. Run `./check.sh /path/to/tla2tools.jar` to check them all and
  `./mutants.py /path/to/tla2tools.jar` to confirm every deliberate break is caught.
- `design/` – UI design screens (light and dark) as HTML artboards.

## Installing

Every push builds an installer for each platform (GitHub Actions, the
"Artifacts" of each run); pushing a `v*` tag attaches them to a release.

- **Arch Linux** – `cd packaging/arch && makepkg -si`
- **Other Linux** – unpack `notetaker-linux-x86_64.tar.gz` and run
  `./install.sh` (installs for your user, no root; needs GTK 4 and libadwaita).
- **Mac** – open `NoteTaker.dmg` and drag the app to Applications. The app is
  not signed with an Apple developer certificate, so the first time
  right-click it and choose Open. macOS 14.6 or later; it asks once for the
  microphone and once to record what the computer plays.
- **Windows** – run `NoteTaker-Setup.exe` (per-user, no administrator rights).
  It is not code-signed, so SmartScreen asks you to confirm.

The first start asks for your Obsidian vault folder. Then press
**Get the models** on the home screen (about 2.5 GB, once: 900 MB for speech
and 1.6 GB for writing the notes). Until they are there, a meeting is your
typed notes only.

## Building the Linux app

Needs Rust, GTK 4.12+ and libadwaita 1.5+ (`pacman -S gtk4 libadwaita` on Arch,
`apt install libgtk-4-dev libadwaita-1-dev` on Ubuntu).

    cargo run --release -p notetaker

The first start asks for your Obsidian vault folder.

### Transcription

The models are not bundled. **Get the models** on the home screen downloads
them from their publishers (the speech models from GitHub, the notes model
from Hugging Face). Apart from a calendar address, if you set one, this is the
only time the app uses the network, and it sends nothing. The same script can
be run by hand:

    scripts/get-models.sh            # Linux and Mac
    scripts\get-models.ps1           # Windows

When the models are present and `notetaker-engine` sits next to the app, the
app uses it automatically. The engine listens to the microphone ("Me") and to
what the computer plays (the other people, told apart by voice). Audio is held
in memory only until it is transcribed. `notetaker-engine --devices` lists the
audio sources it can see; `--mic NAME` / `--system NAME` choose others.

To try the app without a microphone, use the scripted demo engine:

    NOTETAKER_ENGINE=target/release/notetaker-engine-demo cargo run --release -p notetaker

### Written notes

When a meeting is saved, `notetaker-writer` (a helper program next to the app)
is given your notes and the transcript and writes the notes into the saved
file, under **Notes**; your own notes move to **My notes**. The transcript
is not in the note: it is saved beside it as
`Meetings/Transcripts/<meeting> transcript.md`, linked from the note, and the
**Transcript** button on a saved meeting shows it (and **Notes** goes back).
Meetings saved by earlier versions, with the transcript in the note, still work. **Write notes** on a saved meeting does it again, for
example after renaming a speaker. The helper runs the model with
[llama.cpp](https://github.com/ggml-org/llama.cpp) and ends when it is done, so
it only uses memory (about 3 GB) while it writes. On the four-core test
computer (no graphics chip) a three-minute meeting takes about half a minute
and ten minutes of talk about a minute, growing with the length of the
meeting; a Mac uses its graphics chip and should be quicker (not yet measured). On an Intel or AMD processor without AVX2 (older than about 2013)
the helper says it cannot run, and a provider can write the notes instead.

- The model is [LFM2-2.6B-Transcript](https://huggingface.co/LiquidAI/LFM2-2.6B-Transcript),
  made for meeting notes on a laptop. Its licence (LFM Open License 1.0) is free
  for personal use and for companies under 10 million USD in yearly revenue;
  read it before using the app in a larger company.
- It writes **English**. For meetings in other languages there is a second
  model, [Qwen3-4B](https://huggingface.co/Qwen/Qwen3-4B) (Apache 2.0, 2.5 GB
  more). Put a language other than `en` in *Languages spoken* in Settings and
  **Get the models** appears again and downloads it. The app looks at each
  meeting and uses the English model for English and the other one for
  anything else; the notes are in the meeting's language, with the headings
  *Decisions* and *Action items* kept in English. In our Norwegian test the
  decisions and action items were right, in about a minute, but the notes
  were shorter than the English model's. Without the second model, a meeting
  in another language keeps the lines the app picks out, never notes in the
  wrong language.
- A small model can get a detail wrong (who said it, or stating something as
  decided that was left open). The transcript is one click from the notes for
  that reason.
- Before the meeting is saved, **Summary** still answers at once: it shows
  lines picked from the transcript, not written text.

### Having a service transcribe

**Settings → Transcription → Speech is turned into text by** is *This
computer* unless you change it. The other choice is **OpenAI, or a service
like it**: any service with OpenAI's transcription protocol
(`/v1/audio/transcriptions`). Give the model's name (for OpenAI, for example
`gpt-4o-transcribe` or `whisper-1`), an API key, and an address if it is not
OpenAI itself. An address on your own machine (`http://localhost:…`) needs no
key and sends nothing off the computer.

What is sent, and when: while a meeting is being recorded, each piece of
speech (a sentence or so, yours and the other people's) is sent to the
service when it has been said, and the text comes back into the transcript.
The sound goes straight from memory to the service; it is still never written
to disk, here. What the service keeps is up to the service. If you list one
language in *Languages spoken*, the service is told it.

What stays on your computer: finding where speech is, cancelling echo, and
telling voices apart, so who-said-what and remembered voices work the same.
Those need two small models (about 30 MB); the large speech models are not
needed. If the service cannot be reached, the transcript says so in place of
the line (`[5 s of speech not transcribed: …]`) rather than dropping it
silently, and the home screen says that speech is being sent while this is on.

The key is kept like the notes provider's, in a file of its own
(`speech-key`) that only your user account can read.

### Having a provider write the notes

If you would rather not run a language model on your computer, **Settings →
Written notes → Notes are written by** offers three other choices. Speech is
still transcribed on your computer whichever you pick, and audio is never sent.

- **Claude (Anthropic API).** Needs an API key from the
  [Claude Console](https://platform.claude.com). The model is
  `claude-opus-5-5` unless you name another (for example `claude-haiku-5-5`,
  which is much cheaper and fine for most meetings). If the model declines a
  request, Anthropic lets another of its models answer instead.
- **OpenAI, or a service like it.** Needs the model's name and an API key.
  With an address it is any service that speaks the same chat protocol,
  including one on your own machine: Ollama (`http://localhost:11434/v1`),
  LM Studio or `llama-server` need no key, send nothing off the computer, and
  are a way to use a model of your own choosing.
- **A command of my own.** Any program that reads the request on its standard
  input and prints the notes. `claude -p` (Claude Code) is one, and is how to
  use a Claude subscription rather than an API key. Give the full path if
  the app does not find the program.

A chat subscription (Claude Pro, ChatGPT Plus) does not include API access;
the first two choices need an API key, which is billed by use.

What is sent, and when: only when a meeting's notes are written (after it is
saved, and when you press **Write notes**), the provider gets that meeting's
title, date, people, your notes and the transcript lines you did not drop.
Nothing else is sent, at any time: no audio, no other meeting, nothing from
your vault. A line dropped with × during the meeting is kept struck out in the
transcript file and is not sent. The note says who wrote it. The home screen
says so while a provider is chosen. If the provider refuses (a wrong key, no
connection), the app says why and the meeting keeps the lines it picked out.

The key is kept in the app's data folder in a file of its own (`writer-key`),
readable only by your user account, not in the system keychain. It is handed
to the system's `curl` on its standard input, so it is never on a command
line. Typing a new key replaces it; to forget it, delete the file.

### Letting an assistant look after the app

`notetaker-mcp`, installed beside the app, is a
[Model Context Protocol](https://modelcontextprotocol.io) server. Any
assistant that speaks the protocol can use it: Claude (the desktop app or
Claude Code), or a local model in a client such as LM Studio. With Claude Code:

```sh
claude mcp add note-taker -- notetaker-mcp
```

On a Mac the program is inside the app
(`/Applications/Note Taker.app/Contents/MacOS/notetaker-mcp`); on Windows it is
`notetaker-mcp.exe` in the app's folder. It finds the app's data and your
vault by itself once the app has run (`--data` and `--vault` say otherwise).

The assistant can then:

- start a meeting and stop it. The app does the recording, so it has to be
  open; its window shows the recording as usual, and a stopped meeting is saved
  after a few seconds unless you press **Resume**;
- list saved meetings, by person or title, and read a meeting's notes and transcript;
- search the vault, as the lookup key does;
- have a meeting's notes written again, and name a speaker throughout a meeting;
- read and change the settings: languages, microphone, telling speakers apart,
  echo and noise, the offer when a call starts, who transcribes and who writes
  the notes;
- say how the app is set up (models installed, a meeting in progress), and
  forget a remembered voice.

There is no tool for editing notes: they are Markdown files in your vault,
which an assistant edits as files.

What it cannot do, on purpose: set the calendar, a provider's or service's
address, an API key or a command to run. An assistant reads transcripts, and a transcript is
whatever somebody said in a meeting; those four could send your meetings
somewhere or run a program, so only you set them, in Settings. It can switch
to a provider or transcription service you have already set up, never to one
you have not. It reads
only files in the meetings folder.

Changes made while the app is open show the next time the app reads them:
settings at the next recording, a meeting's text when it is next opened.

### Starting a meeting from the calendar, or when a call starts

In **Settings**, *Calendar* takes an `.ics` file or the private address of
one (Google Calendar: Settings, your calendar, "Secret address in iCal
format"; Outlook: Calendar settings, Shared calendars, Publish, ICS link). It
is read when the app starts and every ten minutes; an address is downloaded
with the system's `curl` and nothing is sent to it. The home screen then
shows what is on now or next, and **New meeting** during an event (from ten
minutes before it) starts with the event's title and its people, without you
and without meeting rooms. If a saved meeting has the same title, the new one
follows it.

*Offer to take notes when a call starts* (on by default) watches for another
program opening the microphone: Zoom, Teams, a browser tab in a call. Only
the list of programs using the microphone is read; nothing is listened to
until you start. On Linux this needs `pactl` (PulseAudio or PipeWire).

When a meeting is recording and the call app lets go of the microphone, the
app asks *Has the call ended?* with a **Stop and save** button, in the window
and as a notification. It never stops by itself, and a stop can be undone for
a few seconds as always.

On the Mac, *Use this Mac's calendar* in Settings reads today's meetings from
the accounts set up in the Calendar app instead of (or as well as) an `.ics`
address. The Mac asks for permission once; the calendar is only read.

### While you type

During a meeting the notes keep the keyboard and stay where they are:

- Every key press is written to disk at once. If the app or the computer
  stops, the meeting comes back with your notes when you open the app again,
  and waits 30 seconds before saving so you can press **Resume**.
- The app never opens a dialog over an open meeting. What it has to say
  (an error, *Has the call ended?*) is a line at the lower edge of the window
  that does not move the notes or take the keyboard.
- The app changes the text in the editor only to add what you asked for (a
  loaded note, an earlier meeting). An older copy of the notes never comes
  back over newer text.
- Tab or Enter in the title goes to the notes.
- On Mac and Windows, if the app's core stops, the window says so and keeps
  what you type in `unsaved-notes.md` in the app's data folder.

### Transcriber settings and multilingual meetings

**Settings** on the home screen (Ctrl , or ⌘ ,) has the vault folder, the
languages, the microphone, the switches below, and the voices the app
remembers, each with a Forget button. Changes are used from the next time a
recording starts.

The same settings live in `transcriber.json` in the app's data folder, which is
`~/.local/share/notetaker` on Linux, `~/Library/Application Support/NoteTaker`
on Mac and `%LOCALAPPDATA%\NoteTaker\data` on Windows.

    {
      "languages": ["en", "no"],
      "model": "",
      "microphone": "",
      "system_audio": "",
      "tell_speakers_apart": true,
      "echo_cancelling": true,
      "noise_removal": false,
      "calendar": "",
      "offer_on_call": true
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
- `echo_cancelling` – when you listen on loudspeakers, the others' voices
  reach your microphone too. The app notices this (the microphone gets loud
  in step with what is played) and then cancels them out, so they are not
  written down a second time as you. With headphones it does nothing.
- `noise_removal` – turns down steady background noise on the microphone.
  Off by default: in our tests the speech model was as accurate or better on
  the untouched microphone.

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

A meeting can follow several earlier ones: tick them with **+** on the home
screen and press **New meeting**, or, during a meeting, load one as a note
(Ctrl L). Either way only its decisions, action items and people come along,
never its whole transcript.

During a meeting, **Transcript** (Ctrl T) shows what is being said beside your
notes. Notes are shown as formatted Markdown while you type.

A voice signature is a list of numbers, not audio; speech cannot be played
back from it. It stays on this computer. Delete a name from `voices.json` to
forget that person.

### Summary

**Summary** (Ctrl M) can be asked for at any time during the meeting, for
instance just before hanging up: key points, decisions, action items and open
questions so far. Every saved meeting gets the same. The key points come from
a built-in summariser that picks the most central lines of the transcript and
quotes them, so it can only say what was said. No language model is involved.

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
