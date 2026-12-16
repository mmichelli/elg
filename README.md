<p align="center"><img src="docs/img/elg-icon.png" width="96" alt="Elg, a young moose with headphones"></p>

<h1 align="center">Elg</h1>

<p align="center"><b>All ears. Nothing missed.</b><br><i>Alle ører. Ingenting går tapt.</i></p>

<p align="center">A free meeting notepad for your own computer. It listens, writes down
who said what, and saves it all to your Obsidian vault as plain Markdown.</p>

<p align="center"><img src="docs/img/elg-hero.jpg" width="720" alt="Elg in a video call, ticking off the agenda"></p>

## Bring an agenda. Leave with notes.

Type your agenda as a checklist before the call. While you talk, Elg keeps the
transcript, tells the voices apart, and lets you tick items off with one key.
When the meeting ends, the notes are written for you: decisions, action items
with names, and the topics you covered, with the transcript one click away.

> **Coming next: the agenda that ticks itself.** Each item ticks the moment
> the meeting settles it, with the time it happened, linked to what was said.
> It never ticks the line you are typing on, and a box you set yourself is
> yours. The app and its rules are in place; the small model that decides is
> being trained and tested on English, Norwegian and mixed meetings.

## Made for the meetings you actually have

- **Norwegian, English, or both at once.** Every line is transcribed in the
  language it was spoken, and with a second notes model (2.5 GB more) the
  notes are written in the meeting's own language.
- **It starts when the call does.** When Zoom, Teams or Meet opens the
  microphone, Elg offers to take notes. With your calendar connected, the
  meeting arrives with its title and people, and a meeting that repeats starts
  from what was decided last time.
- **It lives in your vault.** Every meeting is a Markdown note in Obsidian
  from the start, linked to its people, with the transcript beside it. During
  a meeting, one key searches your vault and pulls a note into your notepad.
- **Your AI assistant can use it.** `notetaker-mcp` lets Claude, or any
  assistant that speaks MCP, find meetings, read them, start and stop a
  recording, and rename a speaker.
- **Your notes stay where you typed them.** The app never puts a tick on the
  line you are typing on, never opens a dialog during a meeting, and saves every key press, so a crash
  loses nothing.

## On your computer, unless you say otherwise

No bot joins the call, and no audio is kept. Speech is transcribed and notes
are written on your own machine. If you prefer a service (OpenAI for speech,
Claude or another provider for the notes), you switch it on, and the app says
so while it is on.

What the app promises is written down as a formal specification (TLA+) and
checked with a model checker: that only you change your words, that
nothing leaves the computer unless you chose it, and that a summary only
quotes what was said. See [DEVELOPERS.md](DEVELOPERS.md).

## Get it

Free and open source, for Linux, Mac and Windows.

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

## More

- [The guide](docs/guide.md): transcription and languages, written notes,
  services and providers, the assistant, the calendar, speakers, the summary.
- [For developers](DEVELOPERS.md): building, the code, the specification.
- [How Elg compares](docs/competitors.md) with Granola and the open-source note-takers.
