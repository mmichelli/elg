# Your assistant and Elg

How to connect an assistant, what it can do, and how it changes the way Elg looks
and speaks.

## Connecting it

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

## From a terminal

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

## How Elg looks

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

## The language of the interface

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

## A summary from your assistant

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
