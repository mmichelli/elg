<p align="center"><img src="docs/img/elg-icon.png" width="96" alt="Elg, a moose with headphones"></p>

<h1 align="center">Elg</h1>

<p align="center"><b>All ears. Nothing missed.</b><br><i>Alle ører. Ingenting går tapt.</i></p>

<p align="center">A free, open-source meeting notepad that runs on your own computer.
It listens, keeps track of the agenda, and saves the meeting to your Obsidian
vault as plain Markdown.</p>

<p align="center"><img src="docs/img/elg-hero.jpg" width="720" alt="Elg in a video call, ticking off the agenda"></p>

## You bring the agenda, Elg keeps track of it

Before the call, type what you want to cover, one checkbox per line:

```markdown
- [ ] pricing for the enterprise tier
- [ ] who owns the launch checklist
- [ ] date for the next review
```

While you talk, Elg records your microphone and the call, writes down who
said what, and keeps the transcript next to your notes. When the meeting
settles an item, Elg ticks the box and the line gets the time:

```markdown
- [x] pricing for the enterprise tier ✓ 12:40
```

In the saved note, that time links to the line in the transcript where it was
said, so you can check why it ticked.

A few rules keep you in charge:

- A box you tick or untick yourself is yours. Elg leaves it alone after that.
- A tick never lands on the line you're typing on. It waits until you move.
- Ticking by hand is one key: **Ctrl+Enter** (⌘Return on a Mac), or a click on
  the box on Linux, where the boxes are real checkboxes. Typing `[x]` works too.
- Elg only changes the box. It never touches your words or moves your cursor.

When the meeting ends, the notes get written for you: decisions, action items
with names, and the topics you covered.

What decides that an item is settled is a small model trained for this one
job, on English, Norwegian and mixed meetings. It is not a chatbot: it only
scores, on your computer, in a fraction of a second per turn. On meetings it
never saw, including kinds it was not trained on, it ticked 122 of 125 turns
that settled their item and none of the 183 that didn't (a question, "let's
take that next week", "I'd lean towards B, but"). When it is unsure, it
leaves the box for you.

## When the meeting is half Norwegian

Most transcription tools pick one language per meeting. Then someone switches
to English for the technical bit and the transcript falls apart.

In Elg you list the languages your meetings use (say, Norwegian and English).
Each stretch of speech is checked and transcribed in the language it was
spoken in, choosing only among the ones you listed, and the saved transcript
marks the language of each line. Short replies like "ja" or "ok" keep the
language of the speaker's previous line, and a laugh or a cough never
switches it: Elg changes a speaker's language only when it is sure.

English and 24 other European languages go to the main speech model (Parakeet
v3). Norwegian goes to NB-Whisper, the National Library of Norway's Whisper,
trained on Norwegian. It is downloaded when you list a language other than
English, and loaded only once somebody actually speaks Norwegian, so an
English meeting never carries it.

The written notes can be in Norwegian too. With a second notes model (2.5 GB
more), a Norwegian meeting gets Norwegian notes, and the headings *Decisions*
and *Action items* stay in English. Without it, a Norwegian meeting keeps the
lines Elg picked out of the transcript, and you never get notes in the wrong
language.

## When you already live in Obsidian

Elg doesn't need a sync plugin. Every meeting is a Markdown note in your vault
from the moment it starts:

- the note lists who was there as links (`People: [[Tomas]], [[Lena]]`), so
  each person's page shows their meetings
- the transcript is saved beside it, in `Meetings/Transcripts/`, linked from
  the note
- checklist ticks link to the transcript line they came from
- during a meeting, one key searches your vault and pulls a note into your
  notepad, as a copy (the original is never changed)
- **Follow-up** starts the next meeting with the same people and the earlier
  decisions and action items already in the notes

It's all plain files, so Obsidian search, links and your other plugins work on
meetings like on any other note.

## When your assistant runs your day

`elg-mcp` is a Model Context Protocol server that comes with the app.
Hook it up to Claude, or any assistant that speaks MCP, and you can ask it to
start or stop a meeting, find meetings by person or title, read the notes and
transcript, search the vault, or name a speaker.

It can't set an API key, a provider's address, the calendar or a command to
run. A transcript is whatever somebody said in a meeting, and those four could
send your meetings somewhere, so only you set them in Settings. Setup is in
[the guide](docs/guide.md#letting-an-assistant-look-after-the-app).

## Also handy

- **It notices the call.** When Zoom, Teams or a browser tab opens the
  microphone, Elg offers to take notes. When the call lets go of the mic, it
  asks if the meeting is over. It never stops by itself.
- **It knows your calendar.** Connect an `.ics` address (or the Mac's own
  calendar) and the meeting starts with its title and people.
- **It remembers voices.** Name a speaker once and Elg recognises them next
  time.
- **It doesn't lose your typing.** Every key press is saved to disk. If the app
  or the computer stops, your notes are there when you open it again.

## On your computer, unless you choose otherwise

No bot joins the call, and no audio is kept. Speech is turned into text on
your machine, and the notes are written on your machine.

You can choose a provider (Claude, OpenAI, or a local server like Ollama) to
write the notes, or a service to transcribe. Nothing goes anywhere until you
switch one on, and the home screen says so for as long as it is on.
[The guide](docs/guide.md#having-a-provider-write-the-notes) lists exactly
what is sent and when.

The app's promises are written as a formal specification in TLA+ and checked
with a model checker. Among them: only you change your words, the checker
only ticks a box and never one you've set, nothing leaves the computer unless
you chose it, and stopping waits for the sentence someone was in the middle of.
Every CI build also runs a meeting through the app on Linux, Mac and Windows,
records what it does, and checks that record against the same specification.
Details are in [DEVELOPERS.md](DEVELOPERS.md).

## On a Mac

Elg is a native SwiftUI app on the Mac. The model that writes the notes runs
on the graphics chip through Metal rather than on the processor. The app can
also read today's meetings straight from the Calendar app.

## Get it

Free and open source (MIT), for Linux, Mac and Windows. It's a hobby project,
made for fun in Norway. No accounts, no telemetry, no mailing
list.

Installers for each platform are on the
[releases page](https://github.com/mmichelli/elg/releases). Every push to
[github.com/mmichelli/elg](https://github.com/mmichelli/elg) also builds them
([Actions](https://github.com/mmichelli/elg/actions), under "Artifacts").

- **Arch Linux:**
  `git clone https://github.com/mmichelli/elg && cd elg/packaging/arch && makepkg -si`
- **Other Linux:** unpack `elg-linux-x86_64.tar.gz` and run
  `./install.sh` (installs for your user, no root; needs GTK 4 and
  libadwaita). The Linux app follows your GTK, libadwaita or Omarchy theme.
- **Mac:** open `Elg.dmg` and drag the app to Applications. The app is
  not signed with an Apple developer certificate, so the first time,
  right-click it and choose Open. macOS 14.6 or later. It asks once for the
  microphone and once to record what the computer plays.
- **Windows:** run `Elg-Setup.exe` (per user, no administrator rights).
  It is not code-signed, so SmartScreen asks you to confirm.

The first start asks for your Obsidian vault folder. Then press
**Get the models** on the home screen (about 3 GB, once: 900 MB for speech,
550 MB for the checklist, 86 MB for telling languages apart and 1.6 GB for
writing the notes). Until they're there, a meeting is your
typed notes only.

## More

- [The website](https://elg.michelli.no/), with a meeting
  replayed through the real checklist model.
- [The guide](docs/guide.md): transcription and languages, written notes,
  providers and services, the assistant, the calendar, speakers, the summary.
- [For developers](DEVELOPERS.md): building, the code, the specification.
- [How Elg compares](docs/competitors.md) with Granola and the open-source
  note-takers.
