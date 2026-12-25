# The polish push of 25 December 2026: what was decided

Three reviews were made on 25 December 2026, before 0.5.0 is released: a usability test of
the Linux app on a hidden screen, a design review of the three apps, and a friction
benchmark against the field (help pages, changelogs, issue trackers and about 2,600 App
Store reviews of thirteen other note-takers). A fourth piece of work measured the speech
engine on open recordings. This page lists what was decided from them. It adds no feature:
every line removes a step, a wait, a doubt, or a thing that looks bolted on.

The rules stay as they are. Elg never starts listening unasked and never stops by itself.
No sound is kept. Nothing leaves the computer unless a provider was chosen. No account.

## 1. Starting

- **The answer to an offer listens.** When a call app has the microphone and Elg asks
  "Take notes of this call?", pressing **Take notes** opens the meeting already listening,
  from the notification and from the home screen, on all three systems. The offer is the
  question and the press is the answer. The same goes for **Start a meeting** on the
  welcome page.
- **New meeting still waits.** Ctrl+N opens a page that is not listening, for writing an
  agenda before the call. The page says so in its first line, in words, not only in a
  corner. While Elg listens, the word "Listening" is there to be read.
- **The offer is also made on a waiting page.** When a call app takes the microphone while
  a page waits, Elg asks on that page, with **Start**, and as a notification when its
  window is not in front.
- **A question that was not answered is asked once more**, after a minute, while the call
  app still has the microphone. Never more than twice. The notification stays until it is
  answered, where the system allows that.
- A double click on **New meeting** cannot start listening.
- Without its download Elg cannot listen. It says so before a meeting starts, and afterwards
  gives that as the reason, not the microphone.

## 2. During

- **A silent side is not a tip.** The remark that one side is not heard stays until that
  side is heard or the remark is put away; it is shown whatever the tips setting says; and
  when Elg's window is not in front it is also a notification. A side that was heard and
  then gives no sound for a minute, while the other side talks, is said in the same way,
  and the remark goes by itself when sound returns. It is judged by sound, not by words.
- **The computer stays awake while Elg listens**, and until the transcript has caught up.
- Enter after the key that adds what was said opens the next line below the quote. A second
  press of the key followed by one undo leaves the first quote.
- The look-up shows the line that holds the words typed.

## 3. Ending

- **"Has the call ended?" can be answered where it is asked**: the notification has **Stop
  and save** on all three systems, and stays until answered.
- **It is asked again** when both sides have given no sound for ten minutes, in a room as
  well, and after that at most every half hour. Elg still never stops by itself.
- **Resume** stays under **Actions** for as long as the stopped meeting is on the page.
- A pause of under a minute is left to the transcript and not written into the note.

## 4. After the meeting

- **The notes say when they are ready**: a notification when Elg's window is not in front,
  which opens the note. While they are written the page says about how long, from the
  length of the talk and how fast this computer wrote last time.
- **Whether notes are written here is decided by the memory that is free**, not the memory
  the computer has. When there is not room, Elg waits and says so, with **Write them now**.
- **Copy the notes** on a saved meeting puts them on the clipboard as formatted text for
  mail and chat, and as plain text with its list marks. Copying a selection keeps bullets,
  boxes and quotes.
- A voice named afterwards becomes one of the meeting's people. Two voices given one name
  become one in the written notes too, and Elg asks once before, since it cannot be undone.
- The list at home shows a note's own heading. A meeting whose notes were never written
  says so, with **Write them now**. A task that differs from another only in its case or
  its full stop is one task.

## 5. The saved page, home and Settings

- A click places the cursor; Tab moves on; a note opens at its top.
- Home scrolls as one page, and a long list folds again.
- Typing at home searches.
- Settings begins with what leaves this computer.

## 6. Getting it, on Linux

- The download works where there is no `curl` (it uses `wget`), and the offer works where
  there is no `pactl`. Where something is missing, `install.sh`, the app and `elg doctor`
  say what, and the command that fetches it.
- A download that stopped tries again by itself for as long as Elg is open, and goes easy
  on the line while a meeting listens.
- `uninstall.sh` stays beside the programs, and the guide says how to remove Elg and what
  stays.

## 7. How it looks

- **One scale.** Five sizes (0.833, 1, 1.2, 1.44, 1.728 of 17), reading text 1.5 apart, a
  column of 640, on all three systems. Four weights. One grey for secondary text.
- **One card above the bar**, in one width and one radius, one at a time.
- **Nothing above a saved meeting's title.**
- **The keyboard's place can always be seen.**
- **Windows is the same page as the others**: notes on snow, the bar a pill of words at the
  bottom, chips as pills, the tip in the corner.
- **Headings are set in Space Grotesk in the apps**, as on the website; text stays in the
  system's face. Where the font is missing the system's face stands in.

## 8. Languages and memory (the speech engine)

- **Words decide a turn's language, not the accent.** Measured on 5,341 open clips of
  conversation: the detector that listens to the sound names English as the likeliest of
  its 107 languages for 17% of English turns of one to two seconds and 52% of those over
  five (it hears Welsh and Dutch in British and European English), while it knows Norwegian
  for 92% of turns of two to five seconds and 99% of longer ones. And the Norwegian model,
  given English, writes a Norwegian translation, so its text never gives English away.
  So in a meeting that may be in Norwegian and in a language of the main model, the main
  model reads a turn first; if what it wrote reads as Scandinavian the Norwegian model
  writes the turn instead; if it reads as English it is kept. Of 484 turns of six words or
  more the words were right for 449, said nothing for 33, and were wrong for 2, both of
  them turns that hold both languages. A turn of fewer than six words, or one whose words
  do not say, keeps its speaker's language.
- **A model is loaded when a meeting first needs it and let go after ten minutes of talk
  without it.** A meeting set to Norwegian and English that turns out to be Norwegian does
  not keep the main model, and the other way round.
- Section 5 of the design of 16 December (the budget) stands. The figures measured against
  it are in `DEVELOPERS.md`.

## Not decided here: the owner's steps

- Signing: an Apple Developer ID (99 USD a year) and a Windows certificate or the Microsoft
  Store. Until then the download page says plainly what each system will show.
- A second place to fetch the notes model from, the repository's description on GitHub, and
  fewer, larger releases.
- A sound check that also proves the call's side, and everything in the reviews' lists of
  new features: after five outside people have tried the app.
