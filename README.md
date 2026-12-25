<h1 align="center">Elg</h1>

<p align="center"><b>When you hear the answer, keep it.</b></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/img/cabin-evening.webp">
    <img src="site/img/cabin-day.webp" width="640" alt="Elg, a moose with headphones, on a video call with a fox, a hare, and an owl, with a paper agenda">
  </picture>
</p>

<p align="center">
  <a href="https://elg.michelli.no/download/"><b>Download</b></a> ·
  <a href="https://elg.michelli.no/guide/">Guide</a> ·
  <a href="https://elg.michelli.no/use-cases/">Use cases</a> ·
  <a href="https://elg.michelli.no/private/">Privacy</a> ·
  <a href="https://elg.michelli.no/no/">Norsk</a>
</p>

Elg is a free meeting notepad for Mac, Windows, and Linux. Write down what you
want to find out. When somebody answers, press one key and pick what they
said. It goes into your notes word for word, with who said it and when.

Elg listens on your own computer. No bot joins the call, there is no account,
and the audio isn't kept. Your notes are plain Markdown files in a folder you
choose, such as your Obsidian vault. Elg is Norwegian for moose.

## "I came to find out one thing, and I left without it"

Write your question in the notes. When you hear the answer, press
**Ctrl+Shift+Enter** (**⇧⌘Return** on a Mac) on that line. Elg shows you up to
three things people said, and the one you pick goes under your question, word for
word:

```markdown
When do we go live?
> We go live on the twelfth of January, if the tests are green. 💬 Kari 14:31
```

On any other line, the same key puts in the last thing said. A saved meeting tells
you how many of your questions are still open, and looks through all of it for the
answers.

It happens on your computer. In our tests on real meetings in English, the answer was
among the three about six times in ten; the rest is in the transcript.

[More about your questions](https://elg.michelli.no/agenda/#questions)

## "I've got five things to get through in half an hour"

Write the agenda as a checklist, then talk as you normally would:

```markdown
- [ ] pricing for the enterprise tier
- [ ] who owns the launch checklist
- [ ] date for the next review
```

While people talk, Elg notes beside each item the moment the conversation
reached it: who was speaking, and when.

```markdown
- [ ] pricing for the enterprise tier 💬 Lena 00:34
```

You can see what's left while there's still time to deal with it.

<p align="center"><img src="site/img/guide/during.webp" width="640" alt="A meeting in Elg: two agenda items marked with who brought them up and when, and the one being talked about lit"></p>

<p align="center"><sub>The pictures are from the Linux app.</sub></p>

That is all Elg does to the agenda. It never ticks a box; you do, with
**Ctrl+Enter** (**⌘Return** on a Mac) on the line. You can also click the box.

It doesn't catch every item: about two in three in our tests on real
conversations, sometimes a little early or late. It struggles in a meeting
where every item is about the same thing.

[How the agenda works](https://elg.michelli.no/agenda/)

## "Half the meeting is in Norwegian"

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/img/scene-languages-evening.webp">
    <img src="site/img/scene-languages-day.webp" width="480" alt="Elg taking notes between a puffin with a Norwegian flag and a robin with a British one, both talking at once">
  </picture>
</p>

So is the transcript. Tell Elg which languages your meetings use, and each line
is written in the language it was said in, even when people switch mid-meeting.
A quick "ok" won't confuse it. With the transcript open you see the words in
grey while somebody is still talking; the finished line replaces them, and only
that is kept.

Norwegian goes to NB-Whisper, the speech model from the National Library of
Norway. English and 24 other European languages go to Parakeet, from NVIDIA.
Notes from a Norwegian meeting are written in Norwegian.

No speech model knows how your colleagues and customers spell their names. Correct
a name once, and it is right throughout the transcript and the notes,
and in later meetings too. What you typed yourself is never touched.

On Linux, Elg itself speaks Norwegian too, either because your computer
does or because you chose it in Settings, under Elg's language.

[Languages and voices](https://elg.michelli.no/languages/)

## "I want the notes where the rest of my notes are"

When you stop, the meeting is saved as a Markdown note in your vault. It holds
your agenda as you left it, the people as links, and the decisions and action
items. The transcript is in a file beside it, and the time beside an agenda
item links to that moment in it.

<p align="center"><img src="site/img/guide/after.webp" width="640" alt="The notes from the meeting in Elg: decisions, and action items for Lina and Me"></p>

What nobody has ticked off yet is gathered on the home screen, your own action
items first. Tick one there and it is ticked in the note.

The notes are written by a small language model, so read them through. It can
get a detail wrong, and the transcript is there to check against. Elg checks
them first: a line with a figure nobody said, or a task for somebody who
wasn't in the meeting, is left out, and the note says how many went. When
almost nothing was said, Elg writes no notes at all rather than invent some.

One model writes every language: [Gemma 4 E2B](https://huggingface.co/google/gemma-4-E2B-it),
asked in the language the meeting was held in. It needs about 5.5 GB of memory
while it writes. On a computer that can't spare that, Elg still records,
transcribes, and sums up, and offers two ways to have the notes written: a
service of your choice, or your own assistant through Elg's MCP server.
There's no weaker model standing in.

**Follow-up** starts the next meeting with the same people and the last one's
decisions and action items already in it. If you don't use Obsidian, any folder
works.

[What the notes look like](https://elg.michelli.no/notes/) ·
[How they are written, and how to change it](https://elg.michelli.no/summaries/)

## "My company won't let a note-taker bot into our calls"

Elg doesn't join the call. It hears your microphone and what your computer
plays, so it works with Zoom, Teams, Google Meet, and any other call app. The
transcript and the notes are made on your computer, and the audio isn't kept.

You can choose a cloud service to transcribe or write the notes. That's off
until you switch it on, and the home screen says so while it's on.

Nobody else can see that Elg is listening, so tell them. Press Stop for anything
that shouldn't be on the record. If you carry on, the note and the transcript
say when the pause began and ended, so anyone reading them later knows
something was left out. We wrote down some
advice on [taking notes fairly](https://elg.michelli.no/ethics/), with what the
law says.

[What stays on your computer](https://elg.michelli.no/private/)

## "What did we decide about that again?"

Ask your assistant. Elg comes with an MCP server, so Claude, or a model on your
own computer, can find a meeting, read it, and answer. It can also start and
stop a meeting for you.

It can write the summary too. Ask it to summarise a meeting and it reads the
transcript, then saves the decisions, the action items, and what was left open
into the note. Each one has to come with the words it rests on, and Elg
refuses any whose words aren't in the meeting. It also refuses a decision that
rests on a question, a number or date that isn't in the quoted line, and an
action item for somebody who wasn't there. Your own notes and the transcript
stay as they are.

An assistant also knows more than Elg does. It can look at the meeting before
and tell you which of its action items came up again and which nobody
mentioned, and it gets names right because it can check your vault. Anything
it adds that wasn't said in the meeting goes under its own heading, "From
elsewhere", so you can tell the two apart.

If your one-to-ones should be summed up differently from your customer calls,
say how in a note. Put it in the `Templates` folder of your vault and name it
"One-to-one": a meeting with that in its title is summarised the way the note
says. The decisions and action items are still listed and checked as before.

With a cloud assistant, what it reads goes to its provider. Elg's own summary,
written on your computer, is still what you get when you don't ask.

The assistant can also change how Elg looks. Ask for bigger text, a narrower
column, or another typeface or colour, and the open app follows in a second or
two. Each value has a range in which the app still reads well, so the look
can't be broken by asking. For now this works on Linux only, and the look is a
small file you can also edit by hand.

[Connect it over MCP](https://elg.michelli.no/assistant/)

## "Let me get back to you on that"

Some questions come up again and again: the price, the notice period, and
whether you can host it yourself. Keep each one as a note in the `Q&A` folder of your
vault: the question is the title, the answer is the text. When someone asks one
in a meeting, a line with the answer comes up in Elg, where only you see it.
Open the note, put a link to it in your notes, or keep talking, and it goes
away after a minute.

The line only comes up when Elg is sure. When someone asks in words other than
yours, press Ctrl+Shift+A (⇧⌘A on a Mac), even while they are still asking. Elg
waits for the whole question and lists the answers that fit.

When the meeting is over, Elg lists the questions that were asked. You add the
ones worth keeping to the folder yourself.

[How the answers work](https://elg.michelli.no/answers/)

## It also helps with the small things

When a call app opens the microphone, Elg offers to take notes. Connect your
calendar, and the meeting starts with its title and people filled in. Name a
voice on the call once, and Elg recognises it next time. Everything you type is
saved as you go, so if the computer crashes, the meeting is there when you open
Elg again. Closing Elg while it's listening asks first.

Every command can be found by typing: **Ctrl+Shift+P** (**⇧⌘P** on a Mac). You
can give the commands your own keys, and the notes can answer to the keys you
know from VS Code, Vim, or Emacs.

## Get it

Download it from [the website](https://elg.michelli.no/download/) or the
[releases page](https://github.com/mmichelli/elg/releases/latest). It's free,
with no account.

Once a day Elg asks GitHub whether there's a newer version, and if there is,
the home screen says so. The question carries nothing of yours, and Settings
turns it off. Press **Update now** while no meeting is open: Elg downloads it, checks that it was
signed with our release key, installs it, and starts again. If the install fails,
the old version stays as it was and
the home screen sends you to the website. A copy installed by a package manager, such as the Arch package
below, is left to that package manager.

**Mac** (Apple silicon, macOS 14.6 or later; not for Intel Macs yet). Open
`Elg.dmg` and drag Elg to Applications. It isn't signed by Apple, so macOS stops
it the first time. Choose Done in the warning, not Move to Trash. Then open
System Settings, go to Privacy & Security, scroll down to Security, and choose
Open Anyway; the button is there for about an hour after you tried. The Mac asks
once more, and then for your password. On macOS 14 you can instead right-click
the app and choose Open. A Mac that your employer manages may not show the button.

**Windows** (10 or 11, 64-bit). Run `Elg-Setup.exe`. It installs for you alone,
with no administrator needed. It isn't code-signed, so a blue box says that
Windows protected your PC: choose More info, then Run anyway. If Edge holds the
download back first, open the three dots beside it and choose Keep, Show more,
and Keep anyway. A PC with Smart App Control switched on can't run Elg yet.

**Linux** (x86-64, with GTK 4.14 and libadwaita 1.5 or later, such as Ubuntu
24.04). Unpack `elg-linux-x86_64.tar.gz` and run `./install.sh`; root isn't needed.

**Arch Linux.** This builds the newest code, which can be ahead of the release:

```sh
git clone https://github.com/mmichelli/elg && cd elg/packaging/arch && makepkg -si
```

### The first time

Elg opens with its first agenda, and you tick it off together:

1. **A home for your notes:** `Documents/Elg`, your Obsidian vault, or any folder.
2. **What do you speak in meetings?** Norwegian and English, English, or
   something else. Mixing is fine.
3. **One download:** 4.5 GB, or 4.9 GB with Norwegian. You can start a meeting
   before it's finished.
4. **A quick sound check:** say a few words, and see them written down.

Do you speak something new later? Add it to the languages in **Settings**.

An assistant that runs commands, such as Claude Code, can do this for you, and
fix things later: tell it *Set up Elg on this computer, following
elg.michelli.no/llms.txt*. It uses `elg doctor`, which checks everything and
says how to fix each problem.

Until the first part of the download is in, a meeting is only the notes you type. The
[guide](https://elg.michelli.no/guide/) takes you through a meeting with
pictures and lists the
[shortcuts](https://elg.michelli.no/guide/#shortcuts). [Every setting](docs/guide.md) is described
here on GitHub.

## Who makes it

Elg is a hobby project from Norway. Bugs and ideas are welcome in
[issues](https://github.com/mmichelli/elg/issues). If you want to build it or
see how it works, start with [DEVELOPERS.md](DEVELOPERS.md).

The app is open source under the [MIT licence](LICENSE). The models have their
own licences, listed in the [credits](https://elg.michelli.no/credits/), and
all of them are open for any use, at home or at work.
