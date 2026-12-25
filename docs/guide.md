# Using Elg

The detailed guide: everything the app does and every setting. For what Elg
is and how to install it, see the [README](../README.md).

This guide follows a meeting from start to finish, and ends with the settings. Three
things have pages of their own:

- [Keys](keys.md): your own shortcuts, and VS Code, Vim, and Emacs in the notes.
- [Having somebody else do the work](services.md): a service that transcribes or writes the notes.
- [Your assistant and Elg](assistant.md): connecting one over MCP, `elg` in a terminal, and how
  Elg looks and speaks.

## The first time

Elg opens on a welcome page, with setting up as its first agenda:

1. **A home for your notes.** One click makes `Documents/Elg`, or choose a
   folder of your own, such as an Obsidian vault.
2. **What do you speak in meetings?** Elg suggests an answer from how your
   computer is set up. Choose **Something else** for any other language, or many.
3. **One download.** 4.5 GB, or 4.9 GB with Norwegian. It starts when you press the
   button, and the page says when you can start a meeting: after the first 720 MB,
   or 1.1 GB with Norwegian.
4. **A quick sound check.** The microphone opens when you press the button and
   closes again after a minute at the latest. Nothing is kept.

A meeting you hold before the download is finished gets its notes afterwards, also
if you closed Elg in between. If the download stops, the page says why, and
**Resume the download** carries on from where it was, as does opening Elg again.
Elg also tries again by itself every few minutes for as long as it is open.
While a meeting listens the download takes a third of the speed it had, so that
the call keeps most of the line. Until you can start a meeting that listens, you
can **Take notes without listening**.

On a company network, the download has to reach two addresses, and the ones they
send the files on from: `github.com` (today on to
`release-assets.githubusercontent.com`) for the speech models and Elg's own, and
`huggingface.co` (today on to hosts under `cdn.hf.co`) for the model that writes
the notes and one more. If the page says it couldn't make a safe connection, ask
whoever runs the network to let Elg through to these.

To speak Norwegian later, add it to the languages in Settings, and press
**Get Norwegian** on the home screen.

The page is gone once you leave it. If you had a folder already, from an earlier
version, you never see it: **Finish setting up** on the home screen is the same
download, and says how much is left.

## Starting a meeting

**New meeting** opens a page that isn't listening yet, and says so in its
first line, so there is time to write the agenda, talk, and wait for everyone.
When you're ready, press **Start** (Ctrl Shift S, or ⌘ Shift S; the same key
stops). **Start a meeting** on the welcome page listens at once. **Close** leaves
without listening: what you wrote is kept as a note, and an empty page leaves
nothing behind. So does a follow-up you opened and wrote nothing in: what it
showed is still in the meeting it follows. A page that is waiting is still
waiting after a restart.

Until its download is here, Elg cannot listen. The page says so before you
press **Start**, and a meeting held that way is saved with what you typed and
says why it has no written notes.

Elg follows checkbox lines. If you press Start and your notes have none, a tip
offers **Make my lines checkboxes**, which turns each line and bullet into one
(headings stay headings). If the models aren't downloaded yet, a tip points
you to them, since without them nothing is noted beside the agenda.

To skip that step, turn on *Listen as soon as a meeting opens* in
**Settings**. A meeting an assistant starts for you through MCP always listens
at once.

While it listens, Elg shows which side it hears, beside the red dot and the
word *Listening*: **You** and **Call** (or **Room**). A full dot is somebody
speaking now, a ring somebody it has heard, a dotted ring a side not heard
yet. The ring is dotted again when a side has given no sound for a
minute; point at it to see for how long. If the others are talking while their
ring stays dotted, choose the same headset or loudspeaker in the call app as
the computer uses. If one side has not been heard at all after two minutes,
while the other talks, Elg says so with what to look at, in a line that stays
until that side is heard or you close it, and as a notification when Elg's
window is behind others. Without *Transcribe the other people* there is no
**Call**.

Elg asks the computer not to go to sleep by itself while it listens,
and until the transcript has caught up after **Stop**.

## Starting from the calendar, or when a call starts

In **Settings**, under *Starting a meeting*, give the private address of your
calendar, or an `.ics` file (Google Calendar: Settings, your calendar, "Secret address in iCal
format"; Outlook: Calendar settings, Shared calendars, Publish, ICS link).
When you enter it, Elg reads it at once and says how many meetings are on
today, or why it couldn't be read: no file there, not a calendar (often a
sign-in page), or no answer from the address. After that it is read when the
app starts and every ten minutes.

The address is a key to the calendar: whoever has it can read every event in
it. Elg keeps it on this computer, in its settings, downloads the calendar with
the computer's `curl` (on Linux with `wget`, where there is no `curl`), and
sends nothing to it.

The home screen then shows what is on now or next, and **New meeting** during
an event (from ten minutes before it) starts with the event's title and its
people, without you and without meeting rooms. If a saved meeting has the same
title, the new one follows it.

*Offer to take notes when a call starts* (on by default) watches for another
program opening the microphone: Zoom, Teams, a browser tab in a call. Only
the list of programs using the microphone is read; nothing is listened to
until you start. Answer the offer with **Take notes**, on the home screen or
in the notification, and the meeting opens already listening. On a page that
is waiting, the offer is a line at the lower edge with **Start**. The
notification stays until you answer it, where the desktop allows that, and if
you don't, Elg asks once more after a minute and then leaves it. Elg has to be
open to notice a call. On Linux the list comes from `pactl`, or from `pw-dump`
where there is no `pactl`. Where there is neither, Settings says so in place of
the switch, with the command that gets one.

When Elg is listening and the call app lets go of the microphone, the
app asks *Has the call ended?* with a **Stop and save** button, in the window
and as a notification that stays until you answer it. It asks again when
nobody has said a word for ten minutes, in a room as well, and after that at
most every half hour. It never stops by itself, and a stop can be undone for
a few seconds as always. After the save, **Resume the meeting** under **Actions**
carries on in the same meeting, for as long as the note is still
only what the meeting was: once its notes are written, or you have changed
it, it is a note.

On the Mac, *Use this Mac's calendar* in Settings reads today's meetings from
the accounts set up in the Calendar app instead of (or as well as) an `.ics`
address. The Mac asks for permission once; the calendar is only read.

## The agenda

Write the agenda as a checklist. While people talk, Elg writes beside each
item the moment the talk came to it: who was speaking, and when.

    - [ ] The migration email 💬 Lena 00:34

- That is all Elg does to the agenda. It never ticks a box. You tick: press
  Ctrl+Enter (⌘Return on a Mac) on the line, or click the box.
- Only the first moment is kept.
- The mark never lands on the line you are typing on. It waits until you move.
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

This and the answers below need the second part of the download, which
**Finish setting up** fetches. [The models](#the-models) says what is in it.

## When the computer falls behind

A slow or busy computer may not transcribe as fast as people talk. Nothing is
missed: the sound waits its turn, and Elg carries on after you press **Stop**
until it has caught up. The bar says how many minutes are left. If you close Elg
before then, it saves the meeting first and closes when it's done.

The first minutes wait in memory, and the rest on your disk, in a folder of
Elg's own. It isn't a recording you can open: it's encrypted with a key that
exists only in memory, and each piece is deleted as soon as it's transcribed.
It takes about 230 MB for each hour that waits when both sides are talking.

- **It never fills your disk.** Elg uses 4 GB at most, enough for 17 hours of
  talk, and always leaves 2 GB free. When there's no room, sound waits in
  memory, for about two hours more. Only after that does Elg skip a stretch, and
  the transcript says how long it was and where.
- **After a crash or a power cut,** nobody can read what was waiting, Elg
  included, so that part of the meeting is lost. What was already transcribed is
  safe. Elg deletes any leftovers the next time it opens.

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
  the box away again. The line shows a real checkbox, in the notes and in a
  saved meeting: click it to tick or untick, and press Backspace right
  after it to take it away. The note itself stays plain Markdown.
- Enter after an item starts the next one; Enter on an empty item ends the list.
- In a saved meeting Tab goes on to the buttons and Shift+Tab comes back (on Linux).
  In a meeting's notes Tab moves an item in, so there Ctrl+Tab is the way out.
- On Mac and Windows, if the app's core stops, the window says so and keeps
  what you type in `unsaved-notes.md` in the app's data folder.

## Adding what was said

You write down what you want to find out, and when you hear it, one key puts the
words on your page: **Ctrl+Shift+Enter** (⇧⌘Return on a Mac).

**Under a question.** With the cursor on a line that ends in a question mark, or on a
label such as `Budget:`, Elg brings up as many as three things people said that may
answer it:

- While the meeting runs, the last thing said is always one of them, marked *Just now*.
- Ctrl+1, 2, or 3 (⌘1, 2, or 3), or a click, puts the one you pick under the line, word
  for word, with who said it and when. Click the time to read it in the transcript
  (on Linux).
- × or Escape puts the list away, and so does the same key again. It goes by itself
  after a minute.
- Nothing goes on your page until you pick. If none of them is right, read on in the
  transcript: Elg finds the answer often, not always. A whole question finds more
  than a label does.

**On any other line** the last thing said goes in at once. Press again within a minute,
and the thing said before it goes in instead, up to five steps back.

You can press the key while somebody is still talking. Elg waits until they have
finished and the words are written out; meanwhile it says *Listening…* or *Writing it
down…*, and you can type on. The words go under the line where you pressed the key, also
when you have moved on. If that line is gone, nothing is added.

What is added is a quote, `> like this 💬 Kari 12:04`, and it is yours: change it, delete
it, or take it back with Ctrl+Z. A voice nobody has named gets only the time. In the
saved note the time is a link to the line in the transcript, and a name you give
afterwards is put beside the quotes too.

**When the meeting is over**, a chip in the title bar says how many of your questions
are still open. Press it to go to the first one and search the whole meeting, and again
for the next. × leaves the rest, and that note doesn't bring them up again.
The key works there too, on any question or label you put the cursor on.

All of this happens on your own computer.

## The transcript beside your notes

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

## Who said what

Your microphone is always "Me". People on the call are told apart by voice.
Under the meeting title is a row with the people in the meeting: add their
names once with **+** (several at a time, separated by commas). While someone
talks, their name lights up. When a voice the app does not know yet is
talking, click that person's name: their
lines get the name for the rest of the meeting, and Elg remembers the voice. Next
time their name lights up by itself, a second or two after they start talking. Elg
learns a voice from everything that person says in the meeting, so the longer they
talk, the more surely they are recognised. Naming a speaker afterwards, in a saved
meeting, teaches it the voice as well.

A voice without a name asks for one beside the row: **Who's this?** while it talks,
**Who was that?** afterwards. Type the name there. On Linux it opens with what they said,
once that is written down, and the names it may be, each to click, as on a saved meeting.

If Elg takes somebody for a person they are not, put the name right as you would
any other. The voice goes to the right person, and Elg still knows the one it
took them for.

A name is plain words. Give two voices the same name and they are one person
from then on, which is what you want when one person was heard as two. It
cannot be taken apart again, so Elg asks once before it does it. The transcript
and what Elg wrote in the note then say the one name.

On a saved meeting, each voice without a name is a question: **Who is Speaker 2?**
It shows something they said, and the names it may be: first the people in the meeting
who haven't spoken under their name, then the ones you meet most. The name goes into
the transcript and into what Elg wrote in the note, and that person is one of the
meeting's people from then on: on the home screen, and with a link in the note. What you
typed yourself is left as it is.

**Rename a speaker**, under **Actions**, gives any voice in the meeting another name. On
Linux it shows something that voice said too, so you know whose name you are changing;
the Mac shows it for a voice that has no name yet.

Of a voice, Elg keeps a list of numbers that describe it, not audio: speech cannot be
played back from it. It stays on this computer, in `voices.json` in the data folder. To
make Elg forget somebody's voice, remove them under **What Elg remembers** in Settings.

### A word heard wrongly

Names are what speech models get wrong most, and they get them wrong the same way every
time. **Correct a word**, under **Actions**, corrects
one in the whole meeting: write what Elg heard, and what it should be. On Linux you
can select the word first. Elg says how many places it stands in before you change anything.

- It is changed in the transcript, and in what Elg wrote in the note. What you typed, who
  spoke, and links stay as they are.
- Only the whole word counts, in capitals or not: correcting "North" leaves "Northcap"
  alone. "Helgerod's" follows "Helgerod"; the Norwegian "Helgerods" is a word of its own.
- **Do this in later meetings too** is on. Elg then writes the word your way as it hears
  it. Leave it out for a word that is sometimes what was meant.
- **Settings → What Elg remembers** lists these words, each with a **Forget** button. They
  are kept in `heard.json` in the app's data folder.

## Summary

**Summary** (Ctrl M) can be asked for at any time during the meeting, for
instance just before hanging up: key points, decisions, action items and open
questions so far. Every saved meeting gets the same. The key points come from
a built-in summariser that picks the most central lines of the transcript and
quotes them, so it can only say what was said. No language model is involved.

## Written notes

When a meeting is saved, Elg writes it up from your notes and the transcript.
The written notes go into the saved file under **Notes**, and what you typed
moves to **My notes**. The transcript is not in the note: it is saved beside it
as `Meetings/Transcripts/<meeting> transcript.md`, linked from the note, and the
**Transcript** button on a saved meeting shows it (and **Notes** goes back).
Meetings saved by earlier versions, with the transcript in the note, still work.

While the notes are written, the meeting's page says how far they have come and,
once this computer has written notes before, about how long is left: it goes by how
much was said and how long the last ones took. You do not have to wait for them. When
they are ready and Elg is not the window in front, a notification says so, and a click
on it opens the notes.

A meeting whose notes were never written, because Elg was closed while it wrote
them or could not write them then, says so in one line on its page, with **Write them
now**.

**Write the notes again**, under **Actions** on a saved meeting, does it again, for
example after renaming a speaker. Tasks you ticked in the written notes stay
ticked; one the new notes no longer have is kept, ticked, under **Already done**.

**Copy the notes**, under **Actions**, puts the notes on the clipboard to paste into
a mail or a chat. They arrive as the page shows them, with headings, bullets and
ticks, and without the brackets of links or the link to the transcript; where only plain
text can be pasted, the lines keep their list marks. Selecting part of a note and
pressing Ctrl+C copies that part the same way, and as it is written.

The writing is done by `elg-writer`, a helper program next to the app. It runs
the model with [llama.cpp](https://github.com/ggml-org/llama.cpp) and ends when
it is done, so it only uses memory (about 5.5 GB) while it writes. On the test computer
(eight processor threads, no graphics chip) a quarter of an hour of talk takes
about a minute, an hour about three, and an hour and a half about five and a
half; a Mac uses its graphics chip and should be quicker (not yet measured).
It lets everything else on the computer go first. With less than 16 GB of memory
it also waits while another meeting is on, and starts when that one is over.
Before it starts, Elg looks at how much memory is free at that moment, whatever the
computer has: with less than about 6 GB free, as straight after a call with the call
and a browser still open, the notes wait until other programs have given memory
back. The meeting's page says so, with **Write them now** for when you want them
anyway. On an Intel or AMD processor without AVX2 (older than about 2013)
the helper says it cannot run, and a service can write the notes instead.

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
- To give a saved meeting another name, change its heading on the page. The home
  screen and **Search** list it by its heading from then on. The file keeps the name
  it was saved under, so links to it from other notes still lead to it.
- On a computer that cannot spare the memory, the app says so and offers the
  other ways to write the notes: a [service](services.md), or your own
  [assistant](assistant.md). No weaker model stands in. Listening, the
  transcript and **Summary** work as before.
- A small model can get a detail wrong (who said it, or stating something as
  decided that was left open). The transcript is one click from the notes for
  that reason.
- Before the meeting is saved, **Summary** still answers at once: it shows
  lines picked from the transcript, not written text.

## Your editor and Elg on the same note

A saved meeting is a file in your vault, and you may have it open in Obsidian
at the same time. What you change there is never written over from Elg's
copy: when the file changed underneath, Elg reads it in again, and a note you
moved, renamed or deleted elsewhere is not put back. In a saved note, a click
on the time beside an item opens the transcript at that line.

One meeting is one note. If saving is interrupted, by a crash or a full disk,
Elg finishes it later under the same name. It never starts a second note, and
never writes over a file that is already in your folder.

## Finding a person's meetings, and follow-ups

**Search**, on the home screen (Ctrl+Shift+Space), finds the notes in your folder
that hold the words you type and shows the line that holds them; Enter opens the
note. You can also start typing on the home screen: **Search** opens with what
you typed. In a meeting the same key is **Look up**, and Enter puts the line
into your notes.

Every saved meeting lists who was in it (`People: [[Tomas]], [[Lena]]`, so in
Obsidian each person's page links back to their meetings). The home screen
shows everyone you have met; click a person to see only their meetings, and
again to see everyone's. The list is still theirs when you come back from one
of the meetings. The
people on a saved meeting are clickable the same way. **Follow-up** on a saved
meeting starts a new one with the same people already listed and the earlier
decisions and action items copied into the notes.

A meeting can follow several earlier ones: tick them with **+** on the home
screen and press **Follow up**, or, in a meeting, pick one with **Start from a
note** (Ctrl L). Either way only its decisions, action items and people come along,
never its whole transcript.

## Still to do

**Still to do**, on the home screen, lists the action items nobody has ticked in the
notes of the last thirty days: yours first, then the others'. A long list shows its
first four, with "Show 9 more" under them for the rest and "Show fewer" to fold it
again. Ticking one ticks it in
the note, and in earlier notes that have the same item. After a few
seconds it folds away (on Linux) into a count, "3 done". Press the count to see it
again and untick it, until your next meeting. An item carried on from meeting to
meeting is listed once, and the newest note decides whether it is done. Click a
person's name to see only what they said they would do.

## Questions and answers in the meeting

A folder `Q&A` in the vault, next to `Meetings`, holds notes that are questions
with their answers. *Folder for questions and answers* in Settings (under
**More**) names another folder inside the vault. The question is the note's title, and the answer is the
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
than yours often brings up nothing. Then ask for it: **Find the answer to what
was just asked** (Ctrl+Shift+A, ⇧⌘A on a Mac).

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
there while Elg is listening, and it replaces the line if one is up.

After the meeting, **Questions from this meeting**, under **Actions**, lists the
questions that were asked. Add the ones worth keeping to the folder (you can change the
answer first), or add one of your own. Once you have the folder, the saved meeting's page
says how many there were.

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
| Add what was said | `said` | Ctrl+Shift+Enter |
| Open the answer that came up | `answer-open` | Ctrl+Shift+O |
| Link the answer in your notes | `answer-link` | Ctrl+Shift+L |
| Find the answer to what was just asked | `answer-find` | Ctrl+Shift+A |
| Who is speaking? (on Linux) | `voice` | |
| Add people (on Linux) | `people` | |
| Leave the notes (on Linux) | `leave-notes` | Ctrl+Tab, always |
| Write the notes again | `write` | |
| Settings | `settings` | Ctrl+, |
| Change the shortcuts | `keymap` | |
| Show or hide the list of meetings | `sidebar` | F9 |
| Choose the folder for your notes | `vault` | |
| Finish setting up | `models` | |
| Check Elg (on Linux) | `check` | |
| Quit Elg (as the window's close button; while Elg is listening it asks first) | `quit` | Ctrl+Q on Linux |

A saved meeting has a short bar: **All meetings**, **Transcript**, **Actions**
and **Follow-up**. **Actions** is a short menu of what can be done to the note. Each
is also a command you can give a key:

| On a saved meeting | Command | Key |
|---|---|---|
| Write the notes again | `write` | |
| Read the transcript, or go back to the note | `note-transcript` | |
| Rename a speaker | `note-rename` | |
| Correct a word | `note-word` | |
| Copy the notes | `note-copy` | |
| Open the note | `note-open` | |
| Save a copy… | `note-download` | |
| Questions from this meeting | `note-questions` | |
| Start a follow-up meeting | `note-follow-up` | |

To give a command your own key, or to use the keys of VS Code, Vim, or Emacs in
the notes, see [Keys](keys.md).

## Settings

**Settings** (Ctrl , or ⌘ ,) begins, on Linux and the Mac, with what leaves your computer, in at most
three lines that are true of your settings as they stand: what of your meetings goes
where (nothing, unless you chose a service, and then the service is named), that Elg asks
GitHub once a day whether there's a newer version (while that is switched on), and that
your calendar is fetched from its address (if you gave one). Then comes the setting that
matters most: the languages your meetings are held in. After that come how a meeting
starts, your folder, what Elg remembers, who does the work, and Elg itself: its language,
whether it asks for updates, and, on Linux, **Check Elg**. Check Elg is in the list of
commands too. It says in a few lines whether everything Elg needs is in place, from the
download to the microphone, and what to do about what is not: a button where Elg can put
it right, a command to type where the computer lacks something. `elg doctor` prints the
same lines in a terminal. Below it, **Elg's own files** says where Elg keeps the download
and your settings and how much room they take, with a button that opens the folder. On Linux, what few people change is folded under
**More**, the last row: the colours, the keyboard shortcuts in the notes, the folder for
questions and answers, the model Claude writes with, and a command of your own that
writes the notes. On the Mac and Windows **More** is the last group, and holds the first three. Changes are used from the next time you press Start. The folder can be changed only when no meeting is open: a meeting
is finished in the folder it began in.

The same settings, and a few that Elg takes care of by itself, live in `transcriber.json` in the app's data folder, which is
`~/.local/share/elg` on Linux, `~/Library/Application Support/Elg`
on Mac and `%LOCALAPPDATA%\Elg\data` on Windows. Removing Elg from Windows asks whether
what it downloaded should go as well, several gigabytes of it; your notes stay where they are.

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
  written down a second time as you. With headphones it does nothing. Elg does this
  by itself, so it is only here and in `elg config`.
- `noise_removal`: turns down steady background noise on the microphone.
  Off by default: in our tests the speech model was as accurate or better on
  the untouched microphone. Only here and in `elg config`.

## The models

The models are not bundled. The welcome page or **Finish setting up** on the home
screen downloads them (from GitHub, and the notes model from Hugging Face). Nothing
about your meetings leaves the computer. The app goes online to download the models, when
you ask it to, to read a calendar address if you gave one, and once a day to
ask GitHub whether there's a newer version (Settings turns that off). **Update now**
on the home screen installs it, while no meeting is open, and only if it was signed
with Elg's release key: releases are signed by `scripts/sign-release.sh`, with a key
that is kept off GitHub. If you yourself
chose an outside service to transcribe or to write the notes, the speech or
the notes go to that service.

### What the agenda and the answers use

Noting when an agenda item comes up, and finding your answers, use two models,
about 575 MB in all (279 MB each, and a vocabulary they share):
[multilingual-e5-base](https://huggingface.co/intfloat/multilingual-e5-base)
(MIT) and
[paraphrase-multilingual-mpnet-base-v2](https://huggingface.co/sentence-transformers/paraphrase-multilingual-mpnet-base-v2)
(Apache 2.0). They are unchanged apart from being converted to ONNX in 8 bits,
and Elg fits a few weights on top.
[The release that holds them](https://github.com/mmichelli/elg/releases/tag/meaning-1)
says how well they do.

The key that adds what was said uses a third, 119 MB:
[mmarco-mMiniLMv2-L12-H384-v1](https://huggingface.co/cross-encoder/mmarco-mMiniLMv2-L12-H384-v1)
(Apache 2.0), unchanged, in the 8-bit form its makers publish. It reads your
question and each thing said together, and puts the likeliest first. It was
trained on mMARCO, a translation of Microsoft's MS MARCO, which Microsoft
offers for non-commercial research.

The speech models are named under [Settings](#settings), and the one that
writes the notes under [Written notes](#written-notes).

### By hand

You can also download the models by hand, with the script the app uses:

    scripts/get-models.sh            # Linux and Mac
    scripts\get-models.ps1           # Windows

The first downloads with `curl`, or with `wget` where there is no `curl`, and
says what is missing where there is neither.

When the models are present and `elg-engine` sits next to the app, the
app uses it automatically. The engine listens to the microphone ("Me") and to
what the computer plays (the other people, told apart by voice). Audio is held
only until it is transcribed. `elg-engine --devices` lists the
audio sources it can see; `--mic NAME` / `--system NAME` choose others.

When something isn't heard, listen to what comes in: `elg hear` (on a Mac or
Windows, `elg-mcp hear`) listens for five seconds, says how loud the microphone
and the call were, and plays each back. `elg hear 20` listens for longer. The
sound is held in memory, never in a file, and is gone once it has been played.

To try the app without a microphone, use the scripted demo engine:

    ELG_ENGINE=target/release/elg-engine-demo cargo run --release -p elg

## Removing Elg

Your notes are never touched: they are plain files in the folder you chose, and
they stay there. Removing Elg takes the app away. The download stays too, in a
folder of its own with what Elg remembers, until you delete that folder; only
on Windows are you asked whether it should go with the app.

- **Linux.** Run `~/.local/lib/elg/uninstall.sh`. It removes the programs, the
  two commands in `~/.local/bin`, Elg among your applications, and the font its
  titles are set in (`~/.local/share/fonts/elg`). The download
  stays in `~/.local/share/elg`, and your settings in `~/.config/elg`. The Arch
  package is removed with `sudo pacman -R elg-git`.
- **Mac.** Drag Elg from Applications to the Bin. The download stays in
  `~/Library/Application Support/Elg`.
- **Windows.** In Windows' Settings, under Apps, choose Elg and then Uninstall.
  You are asked whether what Elg downloaded should be deleted as well. If you
  answer No, it stays in `%LOCALAPPDATA%\Elg`; your settings and what Elg
  remembers stay there either way.

Delete those folders to get the 4.5 GB back, or keep them, and Elg is ready at
once when you install it again.
