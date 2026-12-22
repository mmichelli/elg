# Using Elg

The detailed guide: everything the app does and every setting. For what Elg
is and how to install it, see the [README](../README.md).

## The first time

Elg opens on a welcome page, with setting up as its first agenda:

1. **A home for your notes.** One click makes `Documents/Elg`, or choose a
   folder of your own, such as an Obsidian vault.
2. **Something to listen with.** The page says how much there is to download
   (4.4 GB) and waits for you to press the button. Speech comes first
   (720 MB): once it is here you can start a meeting. The models that follow
   the agenda and write the notes arrive meanwhile.
3. **A quick sound check.** Elg opens the microphone when you press the button,
   shows how loud you are, and once speech has arrived, the words it heard. Then
   it closes the microphone again, after a minute at the latest.

A meeting you hold before everything is here has its notes written when the model
that writes them arrives, also if you closed Elg in between; the meeting's page
says so. A download that stops keeps what it has. The page says why, and
**Go on with it** carries on from there, as does opening Elg again. **Take notes
without listening** is offered while there is no speech.

The page is gone once you leave it. If you had a folder already, from an earlier
version, you never see it: **Get the models** on the home screen is the same download.

## Transcription

The models are not bundled. The welcome page or **Get the models** on the home
screen downloads them (from GitHub, and the notes model from Hugging Face). Nothing
about your meetings leaves the computer. The app goes online to download the models, when
you ask it to, to read a calendar address if you gave one, and once a day to
ask GitHub whether there's a newer version (Settings turns that off). **Update now**
on the home screen installs it, once no meeting is open, and only if it was signed
with Elg's release key: releases are signed by `scripts/sign-release.sh`, with a key
that is kept off GitHub. If you yourself
chose an outside service to transcribe or to write the notes, the speech or
the notes go to that service. The same script can be run by hand:

    scripts/get-models.sh            # Linux and Mac
    scripts\get-models.ps1           # Windows

When the models are present and `elg-engine` sits next to the app, the
app uses it automatically. The engine listens to the microphone ("Me") and to
what the computer plays (the other people, told apart by voice). Audio is held
in memory only until it is transcribed. `elg-engine --devices` lists the
audio sources it can see; `--mic NAME` / `--system NAME` choose others.

To try the app without a microphone, use the scripted demo engine:

    ELG_ENGINE=target/release/elg-engine-demo cargo run --release -p elg

## Written notes

When a meeting is saved, `elg-writer` (a helper program next to the app)
is given your notes and the transcript and writes the notes into the saved
file, under **Notes**; your own notes move to **My notes**. The transcript
is not in the note: it is saved beside it as
`Meetings/Transcripts/<meeting> transcript.md`, linked from the note, and the
**Transcript** button on a saved meeting shows it (and **Notes** goes back).
Meetings saved by earlier versions, with the transcript in the note, still work. **Write the notes again**, under **Actions** on a saved meeting, does it again, for
example after renaming a speaker. Tasks you ticked in the written notes stay
ticked; one the new notes no longer have is kept, ticked, under **Already done**.
The helper runs the model with
[llama.cpp](https://github.com/ggml-org/llama.cpp) and ends when it is done, so
it only uses memory (about 5.5 GB) while it writes. On the test computer
(eight processor threads, no graphics chip) a quarter of an hour of talk takes
about a minute, an hour about three, and an hour and a half about five and a
half; a Mac uses its graphics chip and should be quicker (not yet measured). On an Intel or AMD processor without AVX2 (older than about 2013)
the helper says it cannot run, and a provider can write the notes instead.

- The model is [Gemma 4 E2B](https://huggingface.co/google/gemma-4-E2B-it)
  from Google DeepMind (Apache 2.0, 3.1 GB). Of six small models we measured
  on the same meetings, its notes had by far the fewest sentences a checking
  model could not find in the transcript.
- It writes **every language** the meeting may be held in. Elg asks it in that
  language, so a Norwegian meeting gets Norwegian notes under Norwegian
  headings, and gives it more room to write, so the decisions and action
  items always fit.
- What was decided and who does what stand first, then what was talked about.
  Whoever writes the notes, no item is ever ticked for you.
- A meeting you didn't name takes the first line of your notes as its name, when
  that line reads as one (`Pricing sync`, not a sentence or an item).
- On a computer that cannot spare the memory, the app says so and offers the
  other ways to write the notes: a provider (below), or your own assistant
  through Elg's MCP server. No weaker model stands in. Recording, the
  transcript and **Summary** work as before.
- A small model can get a detail wrong (who said it, or stating something as
  decided that was left open). The transcript is one click from the notes for
  that reason.
- Before the meeting is saved, **Summary** still answers at once: it shows
  lines picked from the transcript, not written text.

## Having a service transcribe

**Settings → Transcription → Speech is turned into text by** is *This
computer* unless you change it. The other choice is **OpenAI, or a service
like it**: any service with OpenAI's transcription protocol
(`/v1/audio/transcriptions`). Give the model's name (for OpenAI, for example
`gpt-4o-transcribe` or `whisper-1`), an API key, and an address if it is not
OpenAI itself. An address on your own machine (`http://localhost:…`) needs no
key and sends nothing off the computer. Nor does one on another of your own
computers in your [Tailscale](https://tailscale.com) network (`http://100.…` or
a `….ts.net` name), which Tailscale encrypts: a bigger computer at home can
transcribe for a small laptop. Any other address must start with `https://`.

What is sent, and when: while a meeting is being recorded, each piece of
speech (a sentence or so, yours and the other people's) is sent to the
service when it has been said, and the text comes back into the transcript.
The sound goes straight from memory to the service; it is still never written
to disk, here. What the service keeps is up to the service. If you list one
language in *Languages spoken*, the service is told it.

What stays on your computer: finding where speech is, cancelling echo, and
telling voices apart, so who-said-what and remembered voices work the same.
Those need two small models (about 30 MB); the large speech models are not
needed, but they are worth having. When the service doesn't answer within five
seconds, they take over: Elg tells you once, transcribes on this computer, and
asks the service again every half a minute. Without them the transcript says
what is missing (`[5 s of speech not transcribed: …]`) rather than dropping it
silently. The home screen says that speech is being sent while this is on.

The key is kept like the notes provider's, in a file of its own
(`speech-key`) that only your user account can read.

## Having a provider write the notes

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
  are a way to use a model of your own choosing. The same goes for one on
  another of your computers in your Tailscale network.
- **A command of my own.** Any program that reads the request on its standard
  input and prints the notes. `claude -p` (Claude Code) is one, and is how to
  use a Claude subscription rather than an API key. Give the full path if
  the app does not find the program.

A chat subscription (Claude Pro, ChatGPT Plus) does not include API access;
the first two choices need an API key, which is billed by use.

Whoever writes the notes, Elg reads them before they go into the file. A line
is left out when it has a figure nobody said (as a figure or in words), gives
a task to somebody who was not in the meeting, or says that somebody did or
said something when nobody by that name was mentioned. The note then ends with
how many lines were left out. This catches what was plainly never in the
meeting; it does not prove the rest, so the transcript is still the record.
A meeting with fewer than forty words said and typed gets no written notes:
there is too little to write from, and what was said is quoted in the note
anyway.

What is sent, and when: only when a meeting's notes are written (after it is
saved, and when you choose **Write the notes again**), the provider gets that meeting's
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

## Letting an assistant look after the app

`elg-mcp`, installed beside the app, is a
[Model Context Protocol](https://modelcontextprotocol.io) server. Any
assistant that speaks the protocol can use it: Claude (the desktop app or
Claude Code), or a local model in a client such as LM Studio. With Claude Code:

```sh
claude mcp add elg -- elg-mcp
```

On a Mac the program is inside the app
(`/Applications/Elg.app/Contents/MacOS/elg-mcp`); on Windows it is
`elg-mcp.exe` in the app's folder. It finds the app's data and your
vault by itself once the app has run (`--data` and `--vault` say otherwise).

The assistant can then:

- start a meeting, which listens at once, and stop it. The app does the
  recording, so it has to be open; its window shows the recording as usual, and
  a stopped meeting is saved after a few seconds unless you press **Resume**;
- list saved meetings, by person or title, and read a meeting's notes and transcript;
- search the vault, as the lookup key does;
- have a meeting's notes written again, and name a speaker throughout a meeting;
- write a meeting's summary itself and save it into the note (below);
- read and change the settings: languages, microphone, telling speakers apart,
  echo and noise, the offer when a call starts, who transcribes and who writes
  the notes;
- change how the app looks (below);
- say how the app is set up (models installed, a meeting in progress), and
  forget a remembered voice;
- check the whole install and say how to fix each problem (`doctor`).

There is no tool for editing your notes: they are Markdown files in your vault,
which an assistant edits as files.

### From a terminal

The same checks and settings are commands, for you or for an assistant that
runs commands, such as Claude Code. On Linux the program is `elg`; on a Mac
and on Windows it is `elg-mcp`, where it is above.

```sh
elg status                   # how Elg is set up here
elg doctor                   # check everything, and say how to fix each problem
elg config                   # every setting; elg config NAME shows one
elg config languages nb,en   # change one
elg models                   # which models are installed and used
elg models get               # download the missing ones
```

Add `--json` for output a program can read. `elg doctor` ends with 1 while
something needs fixing. An assistant setting Elg up from scratch can follow
[elg.michelli.no/llms.txt](https://elg.michelli.no/llms.txt), which is written
for it: tell it *Set up Elg on this computer, following elg.michelli.no/llms.txt*.
Keys, service addresses, the calendar and the vault are still yours to set,
in the app.

### How Elg looks

Elg is mostly text, so how the text is set is most of how it looks. You can
change that by asking: "make the text bigger", "a narrower column", "use
Atkinson Hyperlegible", "hide the keys on the buttons". The assistant changes
it and the open app follows within a second or two.

| | What it is | Can be | Elg's own |
|---|---|---|---|
| `text` | Size of the text you read and write, in pixels | 13 to 26 | 17 |
| `line` | Line height, as a multiple of the text size | 1.2 to 2 | 1.5 |
| `scale` | How much larger each heading is than the one below it | 1.1 to 1.5 | 1.2 |
| `column` | Width the text is set in, in pixels | 420 to 1100 | 640 |
| `font` | Typeface, by its name on your computer | a name | the system's |
| `accent` | Colour of buttons, links and marks | `#rrggbb` | Elg's blue |
| `keys` | Whether buttons show their keys | true or false | true |
| `tips` | Whether Elg gives tips | true or false | true |
| `language` | Language Elg speaks, by its code | `en`, `nb`, or one you added | the computer's |

Every value has a range inside which the app still reads well. A change
outside it is refused whole, with the reason, so the look is never left half
changed. "Put it back" resets it.

The look is a small file, `look.json`, beside the app's other settings
(`~/.local/share/elg` on Linux). It holds only what you changed, and you can
edit it by hand:

```json
{ "text": 19, "column": 560 }
```

A file with a mistake in it changes nothing: Elg says what is wrong and wears
its own look until the file is put right. For now the Linux app follows the
look; the Mac and Windows apps are next.

### The language of the interface

Elg speaks English and Norwegian Bokmål. It follows the language your computer
is set to, so on a Norwegian computer it is Norwegian from the start. To
choose for yourself, pick one under **Settings**, **Appearance**, **Language
of the interface**, or ask your assistant: "speak Norwegian", "back to
English". The assistant sets `language` in the look, and Elg says so at once.
Texts already on the pages change the next time Elg starts; what is said from
then on is in the new language.

You can add a language, or correct a text you would say differently. Put a
file named after the language's code in a folder called `words`, beside
`look.json` (`~/.local/share/elg/words/nb.json` for Norwegian on Linux). It
holds the English text and what to say for it:

```json
{ "_language": "Norsk bokmål",
  "Stop": "Stans",
  "{n} meetings": "{n} møter" }
```

What is in your file wins over what Elg comes with, and a text you leave out
is said as before, in English if nobody translated it. A name in braces stands
for a value and has to be kept as it is. `_language` is the name shown in
Settings. A file with a mistake in it changes nothing: Elg says what is wrong
and speaks as it did.

A meeting is saved in the app's language: in Norwegian its headings are
`## Notater`, `## Mine notater`, `## Beslutninger og oppgaver`, `## Spørsmål`
and `## Transkripsjon`, the list of people is `Deltakere:`, and a decision
and an action are `Beslutning:` and `Oppgave:`. Only the lines Elg writes
itself change; what you typed and what was said stay as they are. A note keeps
the language it was saved in when its notes are written again, and Elg reads
notes in either language, so older English notes work as before. The file
names stay as they were (`… transcript.md`), so links keep working. The
headings inside the notes the model writes are still English for now. For now
it is the Linux app that speaks other languages; the Mac and Windows apps are
not translated yet.

### A summary from your assistant

Ask it to summarise a meeting, or pick **Summarise a meeting** where your
client lists what Elg offers. The assistant reads the meeting, your notes and
the transcript, and writes the summary: what was talked about, then the
decisions, the action items and what was left open. It saves it with
`save_summary`.

- Every decision and action item comes with a quote, the words from the
  meeting it rests on. Elg looks each quote up in your notes and the
  transcript, and saves nothing if one is not there. The assistant is told
  which, so it can correct itself.
- Three more things are checked, and nothing is saved if one fails. A
  decision cannot rest on a line that only asks a question; a matter that was
  raised and not settled goes under **Open questions**. A number or a date in
  a point has to be in the line it quotes. An action item has to be for
  somebody who was in the meeting: named in its heading, or in what was said
  or noted.
- It replaces the written notes only, as **Write the notes again** does. What you typed
  moves under **My notes**; the transcript and the people are not touched.
- The note says the summary was written by your assistant.
- **From last time.** If there was an earlier meeting with the same title or
  the same people, the assistant reads that too and lists what was to be done
  after it: which items came up again, with the words, and which nobody
  mentioned. Each item is checked against the earlier meeting the same way.
- **Names.** It can search your vault to spell people, customers and products
  the way you do and link them. A link to a note that does not exist is
  written as plain text.
- **Templates.** A note in the `Templates` folder of your vault says how a
  kind of meeting should be summed up, in your own words: which headings, what
  to look for, how long. Its title is the template's name. A meeting whose
  title contains that name ("One-to-one with Lena" for a template called
  "One-to-one") is summarised that way; when two names fit, the longer one
  wins. Each template is also listed where your client shows what Elg offers,
  as **Summarise as …**, to use it on any meeting. A template shapes the
  summary text only: decisions, action items and open questions are listed,
  quoted and checked as always. Elg's own notes, written on your computer, do
  not use templates.
- **From elsewhere.** What the assistant adds from outside the meeting, from
  your vault or from other things you have connected to it, goes under a
  heading of its own that says it was not said in the meeting. Decisions and
  action items never come from there.
- A quote shows that something was said. It does not show that the point is a
  fair account of it, so read a summary before you send it on.

To write it the assistant has to read the meeting, and the one before it if
there is one, so with a cloud assistant those go to its provider. Lines you dropped from the transcript are
left out of what it is given. Elg's own notes, written on your computer, are
what you get when you do not ask an assistant.

What it cannot do, on purpose: set the calendar, a provider's or service's
address, an API key or a command to run. An assistant reads transcripts, and a transcript is
whatever somebody said in a meeting; those four could send your meetings
somewhere or run a program, so only you set them, in Settings. It can switch
to a provider or transcription service you have already set up, never to one
you have not. It reads
only files in the meetings folder.

Changes made while the app is open show the next time the app reads them:
settings at the next recording, a meeting's text when it is next opened.

## Starting a meeting

**New meeting** opens a page that isn't listening yet, so there is time to
write the agenda, talk, and wait for everyone. When you're ready, press
**Start** (Ctrl Shift S, or ⌘ Shift S; the same key stops). **Close** leaves
without recording: what you wrote is kept as a note, and an empty page leaves
nothing behind. So does a follow-up you opened and wrote nothing in: what it
showed is still in the meeting it follows. A page that is waiting is still
waiting after a restart.

Elg follows checkbox lines. If you press Start and your notes have none, a tip
offers **Make my lines checkboxes**, which turns each line and bullet into one
(headings stay headings). If the models aren't downloaded yet, a tip points
you to them, since without them nothing is noted beside the agenda.

To skip that step, turn on *Listen as soon as a meeting opens* in
**Settings**. A meeting an assistant starts for you through MCP always listens
at once.

While it records, Elg shows which side it hears, beside the red dot: **You** and
**Call** (or **Room**). A full dot is somebody speaking now, a ring somebody it has
heard, a dotted ring nobody yet. If one side stays silent while the other talks,
Elg says so once, with what to look at. Without *Transcribe the other people* there
is no **Call**.

## Starting from the calendar, or when a call starts

In **Settings**, *Calendar* takes an `.ics` file or the private address of
one (Google Calendar: Settings, your calendar, "Secret address in iCal
format"; Outlook: Calendar settings, Shared calendars, Publish, ICS link). It
is read when the app starts and every ten minutes; an address is downloaded
with the system's `curl` and nothing is sent to it. Giving it in Settings
reads it at once and says how many meetings are on today, or why it
could not be read: no file there, not a calendar (often a sign-in page), or no
answer from the address. The home screen then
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

## While you type

During a meeting the notes keep the keyboard and stay where they are:

- Every key press is written to disk at once. If the app or the computer
  stops, the meeting comes back with your notes when you open the app again,
  and waits 30 seconds before saving so you can press **Resume**.
- The app never opens a dialog over an open meeting. What it has to say
  (an error, *Has the call ended?*) is a line at the lower edge of the window
  that does not move the notes or take the keyboard.
- The app changes the text in the editor only to add what you asked for (a
  loaded note, an earlier meeting, a link to an answer) or to write beside an
  agenda item when the talk came to it. An older copy of the notes never comes
  back over newer text.
- Tab or Enter in the title goes to the notes.
- A line that starts with `- [ ]` is a checklist item. **Ctrl+Enter** (⌘Return
  on a Mac) ticks or unticks the line you are on, and turns a plain line into
  an item. On a checkbox with nothing written in it yet, the same key takes
  the box away again. On Linux the line shows a real checkbox, in the notes and in a
  saved meeting: click it to tick or untick, and press Backspace right after
  it to take it away. The note itself stays plain Markdown.
- Enter after an item starts the next one; Enter on an empty item ends the list.
- On Mac and Windows, if the app's core stops, the window says so and keeps
  what you type in `unsaved-notes.md` in the app's data folder.

## The agenda

Write the agenda as a checklist. While people talk, Elg writes beside each
item the moment the talk came to it: who was speaking, and when.

    - [ ] The migration email 💬 Lena 00:34

- That is all Elg does to the agenda. It never ticks a box. You tick: press
  Ctrl+Enter (⌘Return on a Mac) on the line, or on Linux click the box.
- Only the first moment is kept.
- The note never lands on the line you are typing on. It waits until you move.
- Click the time beside an item and the transcript opens at that line, lit
  for a moment. In the saved note, the time points to the same line of the
  transcript.
- A mark is never one of your undo steps: Ctrl+Z takes back what you typed,
  not what Elg noted.
- Notes saved by the previous version may carry a `✓?` mark. It is still read.

It does not catch every item: about two of three in our tests on real
conversations. It can be early or late, and it is poor in meetings where every
item is about the same thing. A turn that says an item's own words is always
noted.

This and the answers below use two models that come with **Get the models**,
about 575 MB in all (279 MB each, and a vocabulary they share):
[multilingual-e5-base](https://huggingface.co/intfloat/multilingual-e5-base)
(MIT) and
[paraphrase-multilingual-mpnet-base-v2](https://huggingface.co/sentence-transformers/paraphrase-multilingual-mpnet-base-v2)
(Apache 2.0). They are unchanged apart from being converted to ONNX in 8 bits,
and Elg fits a few weights on top.
[The release that holds them](https://github.com/mmichelli/elg/releases/tag/meaning-1)
says how well they do.

## Questions and answers in the meeting

A folder `Q&A` in the vault, next to `Meetings`, holds notes that are questions
with their answers. *Questions and answers* in Settings names another folder
inside the vault. The question is the note's title, and the answer is the
note's text. When you want several wordings, put them in the front matter:

    ---
    question: [What does it cost?, How much is it a month?]
    ---
    1 200 kr a month for each user.

When someone in the meeting asks a question you have an answer to, one quiet
line appears above the bar at the bottom: the question and the start of the
answer.

- **Open** (Ctrl+Shift+O, ⇧⌘O on a Mac) opens the note.
- **Link** (Ctrl+Shift+L, ⇧⌘L) puts `[[the note]]` in your notes where the
  cursor is.
- **×** takes the line away. It also goes by itself after a minute.

There is one line at a time, and only when the match is strong. Each answer
comes up at most once in a meeting. The line never moves your notes or takes
the keyboard.

### When no answer comes up

The line stays quiet unless it is sure, so a question asked in other words
than yours often brings up nothing. Then ask for it: **Find the answer to
that** (Ctrl+Shift+A, ⇧⌘A on a Mac).

- You can press it while the question is still being asked. Elg waits until
  the person has finished, and until what they said is written out, so it
  has the whole question. Meanwhile it says *Listening…*. If they talk on
  for more than 20 seconds, it looks with what it has.
- Then it lists up to three answers from your folder that fit what was just
  said, the best first. It looks at the last half minute of talk, whether or
  not it sounded like a question.
- The best one is chosen. **Open** and **Link** work as for the line, with
  the same keys. Press Ctrl+Shift+A again, or **Next**, to go to the next
  answer; past the last one the list closes. You can also click an answer.
- × puts the list away, and it goes by itself after a minute. It takes no
  keys from your notes.
- When nothing in the folder is close, it says so.

What is said after the question does not change the list. The list is only
there while the meeting is recorded, and it replaces the line if one is up.

After the meeting, the saved meeting offers **Questions and answers**: the
questions that were asked. Add the ones worth keeping to the folder (you can
change the answer first), or add one of your own.

## Keys

**Show all commands** (Ctrl+Shift+P, ⇧⌘P on a Mac) lists everything the app
can do, with its keys. Type a few letters to find a command. On a Mac, read ⌘
for Ctrl in this table.

| Command | Name in the keymap file | Key |
| --- | --- | --- |
| Show all commands | `palette` | Ctrl+Shift+P |
| New meeting | `new` | Ctrl+N |
| All meetings | `home` | |
| Start or stop the meeting | `start-stop` | Ctrl+Shift+S |
| Resume the meeting | `resume` | |
| Save the meeting now | `save` | |
| Close the meeting | `close-meeting` | |
| Look up in your notes | `lookup` | Ctrl+Shift+Space |
| Start from a note | `load` | Ctrl+L |
| Summary so far | `summary` | Ctrl+M |
| Show or hide the transcript | `transcript` | Ctrl+T |
| Open the answer that came up | `answer-open` | Ctrl+Shift+O |
| Link the answer in your notes | `answer-link` | Ctrl+Shift+L |
| Find the answer to that | `answer-find` | Ctrl+Shift+A |
| Write the notes again | `write` | |
| Settings | `settings` | Ctrl+, |
| Change the shortcuts | `keymap` | |
| Show or hide the list of meetings | `sidebar` | F9 |
| Choose the folder for your notes | `vault` | |
| Download the speech models | `models` | |
| Quit Elg (as the window's close button; during a recording it asks first) | `quit` | Ctrl+Q on Linux |

A saved meeting has a short bar: **All meetings**, **Transcript**, **Actions**
and **Follow-up**. **Actions** opens the same list with what can be done to the
note first, each also a command you can give a key:

| On a saved meeting | Command | Key |
|---|---|---|
| Write the notes again | `write` | |
| Read the transcript, or go back to the note | `note-transcript` | |
| Rename a speaker | `note-rename` | |
| Open the note | `note-open` | |
| Save a copy… | `note-download` | |
| Questions and answers | `note-questions` | |
| Start a follow-up meeting | `note-follow-up` | |

### Your own keys

**Change the shortcuts** opens `keymap.json` (on Linux in `~/.config/elg`, on Mac
and Windows in the app's data folder). It is written as in VS Code:

    [
      { "key": "ctrl+k ctrl+t", "command": "transcript" },
      { "key": "ctrl+m", "command": "-summary" }
    ]

- Later lines win. A `-` before a command lets go of that key. A command keeps
  its own key until you do that, or give the key to another command.
- A key is one key, or two after each other. `mod` means Ctrl, or Cmd on a Mac.
- A letter alone is for typing: hold Ctrl, Alt or Cmd with it. A function key
  can stand alone.
- Comments and a comma after the last line are fine. If a line is wrong, the
  app says which, and the rest still works.

### Keys in the notes

**Settings → Keys in the notes** is *Standard*, *VS Code*, *Vim* or *Emacs*.
While the notes have the cursor, the chosen style's keys come before the app's
own shortcuts: with Emacs, Ctrl+N goes down a line and does not start a
meeting.

Every style has Tab and Shift+Tab to move a list item in and out.

**VS Code.** Alt+Up and Alt+Down move the line. Shift+Alt+Up and
Shift+Alt+Down copy it. Ctrl+Shift+K deletes it. Ctrl+] and Ctrl+[ move it in
and out (⌘ for Ctrl on a Mac).

**Emacs.**

| Keys | What they do |
| --- | --- |
| Ctrl+A, Ctrl+E | Start and end of the line |
| Ctrl+F, Ctrl+B, Ctrl+N, Ctrl+P | Forward, back, down, up |
| Alt+F, Alt+B | A word forward, a word back |
| Alt+<, Alt+> | Start and end of the notes |
| Ctrl+Space, Ctrl+G | Set the mark, so that moving selects, and let go of it |
| Ctrl+K, Ctrl+W | Cut to the end of the line, cut what is selected |
| Alt+D, Alt+Backspace | Cut a word forward, a word back |
| Alt+W, Ctrl+Y | Copy what is selected, paste |
| Ctrl+D, Ctrl+O, Ctrl+T | Delete a character, open a line, swap two characters |
| Alt+U, Alt+L, Alt+C | The word in capitals, in small letters, with a capital first |
| Ctrl+/, Alt+X | Undo, show all commands |

**Vim.** The notes start in Normal mode, and the mode (Normal, Insert or
Visual) is shown at the top of the window.

| Keys | What they do |
| --- | --- |
| `i` `a` `I` `A` `o` `O` | Start typing. Escape or Ctrl+[ goes back to Normal |
| `v` `V` | Select, by character or by line. `o` goes to the other end |
| `h` `j` `k` `l`, the arrows, `w` `b` `e` `W` `B` `E` | Move by character, line and word |
| `0` `^` `_` `$`, Home, End, `gg` `G`, `{` `}` | Ends of the line, of the notes, and paragraphs |
| `f` `t` `F` `T`, then `;` `,` | To a letter on the line, and again |
| Enter, `+` `-`, Ctrl+D, Ctrl+U | Lines down and up, and 15 lines at a time |
| `d` `c` `y` `>` `<` | Delete, change, copy, move in and out: with a motion (`dw`), twice for the line (`dd`), or on a selection |
| `iw` `aw` `ip` `ap`, `i"` `i'` `` i` `` `i*`, `i(` `i[` `i{` `i<` | Text objects after an operator or in Visual (`ciw`, `da(`) |
| `x` `X` `s` `D` `C` `S` `Y` `p` `P` `r` `~` `J` | The usual short forms: delete a character, paste, replace, join lines |
| `.` `u` Ctrl+R `:` | Repeat the last change, undo, redo, show all commands |

A count works before a command, an operator or a motion (`3w`, `2dd`, `d2w`).
There are no registers, no search, no ex commands and no macros.

## Transcriber settings and multilingual meetings

**Settings** on the home screen (Ctrl , or ⌘ ,) has the vault folder, the
languages, the microphone, the switches below, and the voices Elg
remembers, each with a Forget button. Changes are used from the next time a
recording starts. The vault changes only when no meeting is open: a meeting
is finished in the vault it began in.

The same settings live in `transcriber.json` in the app's data folder, which is
`~/.local/share/elg` on Linux, `~/Library/Application Support/Elg`
on Mac and `%LOCALAPPDATA%\Elg\data` on Windows.

    {
      "languages": ["en", "no"],
      "model": "",
      "microphone": "",
      "system_audio": "",
      "tell_speakers_apart": true,
      "echo_cancelling": true,
      "noise_removal": false,
      "calendar": "",
      "offer_on_call": true,
      "auto_start": false
    }

- `languages`: the languages spoken in your meetings, as names or two-letter
  codes (`English, Norwegian` or `en, no`; they are kept as codes). Empty means any. With
  one language, detection is switched off. With several, each stretch of
  speech is checked and the detector may only choose among the ones you
  listed, which is what keeps a mixed meeting from being tagged wrongly. A
  speaker starts in the first language listed and changes only when the
  detector is sure, so a laugh or a short "ok" never switches them.
  People can switch language mid-meeting; each line is transcribed in the
  language it was spoken in, and the saved transcript marks the language of
  each line when there was more than one.
- `model`: speech-model folder to prefer. Left empty, the main model
  (Parakeet v3, 25 European languages) is used where it knows the language,
  NB-Whisper (`nb-whisper-small`) for Norwegian, and the Whisper model for
  anything else. Put a larger Whisper folder in the models folder for better
  results in those languages. A model is loaded the first time a meeting
  needs it, not before.
- `microphone`, `system_audio`: part of a device name; `"off"` for
  `system_audio` transcribes the microphone only. Leave them empty and Elg
  follows the computer: put your headphones on in the middle of a call, or
  pull them out, and it listens there within a second or two. A microphone
  you chose by name is used whenever it is plugged in, and the computer's own
  while it is not.
- `tell_speakers_apart`: set to `false` for one-to-one calls.
- `echo_cancelling`: when you listen on loudspeakers, the others' voices
  reach your microphone too. The app notices this (the microphone gets loud
  in step with what is played) and then cancels them out, so they are not
  written down a second time as you. With headphones it does nothing.
- `noise_removal`: turns down steady background noise on the microphone.
  Off by default: in our tests the speech model was as accurate or better on
  the untouched microphone.

## Who said what

Your microphone is always "Me". People on the call are told apart by voice.
Under the meeting title is a row with the people in the meeting: add their
names once with **+** (several at a time, separated by commas). While someone
talks, their name lights up. When a voice the app does not know yet is
talking, click that person's name (or press Ctrl 1 to 9, ⌘ 1 to 9 on a Mac): their
lines get the name for the rest of the meeting, and the app keeps their voice
signature in `voices.json` in its data folder, so next time it lights up their
name by itself about a second and a half after they start talking. Naming a
speaker afterwards, in a saved meeting, teaches the app the voice as well.

A name is plain words. Give two voices the same name and they are one person
from then on, which is what you want when one person was heard as two; it
cannot be taken apart again. The written notes keep the old label until you
choose **Write the notes again** under **Actions**.

One meeting is one note. If saving is cut short, by a crash or by a disk that
says no, it is finished later under the name it had chosen, never started
over under another, and a file that is already in your vault under a name is
never written over.

On a saved meeting, each voice without a name is a question: **Who is Speaker 2?**
It shows something they said, and the names it may be: first the people in the meeting
who haven't spoken under their name, then the ones you meet most. The name goes into
the transcript and into what Elg wrote in the note. What you typed yourself is left as it is.

## Your editor and Elg on the same note

A saved meeting is a file in your vault, and you may have it open in Obsidian
at the same time. What you change there is never written over from Elg's
copy: when the file changed underneath, Elg reads it in again, and a note you
moved, renamed or deleted elsewhere is not put back. In a saved note, a click
on the time beside an item opens the transcript at that line.

## Finding a person's meetings, and follow-ups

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

While somebody is still talking, their words so far are shown in grey under
the last line, a few seconds after they are said. When they stop, the finished
line takes their place. The grey words are a first reading and can be a little
off; the finished line is the transcript, and only that is saved, summed up
and held against your agenda. Elg reads ahead like this only while the
transcript is open, because it is extra work for the computer; with the
transcript closed nothing is different. It works for English and the other
languages of the main speech model. Norwegian turns, and meetings a service
transcribes, are written when the turn is finished, as before.

A voice signature is a list of numbers, not audio; speech cannot be played
back from it. It stays on this computer. Delete a name from `voices.json` to
forget that person.

**Still to do**, on the home screen, lists the action items nobody has ticked in the
notes of the last thirty days: yours first, then the others'. Ticking one ticks it in
the note, and in earlier notes that have the same item. After a few
seconds it folds away (on Linux) and is counted as done: press that to see it again
and take the tick back, until your next meeting. An item carried on from meeting to
meeting is listed once, and the newest note decides whether it is done. Click a
person's name to see only what they said they would do.

## Summary

**Summary** (Ctrl M) can be asked for at any time during the meeting, for
instance just before hanging up: key points, decisions, action items and open
questions so far. Every saved meeting gets the same. The key points come from
a built-in summariser that picks the most central lines of the transcript and
quotes them, so it can only say what was said. No language model is involved.
