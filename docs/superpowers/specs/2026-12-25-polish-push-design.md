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
  agenda before the call. Its first line is "Press Start when the meeting begins." While
  Elg listens, the word "Listening" is there to be read.
- **The offer is also made on a waiting page.** When a call app takes the microphone while
  a page waits, Elg asks on that page, with **Start**, and as a notification when its
  window is not in front.
- **A question that was not answered is asked once more**, after a minute, while the call
  app still has the microphone. Never more than twice. The notification stays until it is
  answered, where the system allows that.
- A double click on **New meeting** cannot start listening.
- Without its download Elg cannot listen. It says so before a meeting starts, and afterwards
  gives that as the reason, not the microphone.
- **A meeting closed by mistake can be had back.** Close stands beside Start. For a meeting that was closed
  before it was started, **Resume the meeting** on its page gives it back as it was, waiting for Start.
  It began to listen at once, and the transcript said that it had been paused.

## 2. During

- **A silent side is not a tip.** The remark that one side is not heard stays until that
  side is heard or the remark is put away; it is shown whatever the tips setting says; and
  when Elg's window is not in front it is also a notification.
- **A side that falls silent gets its dotted ring back, and no remark.** Decided on
  25 December by the product and design review, in place of the remark after a minute that
  this plan had. By sound, a fault is the same as the two most ordinary moments of a call:
  you talk while the others are muted, and you listen with your microphone muted at the
  headset or the computer. A remark would be wrong in every talk and at every such mute,
  and as a notification it would lie over a shared screen. So a side that was heard and has
  given no sound at all for a minute (every sample at zero, or none arriving) shows the
  dotted ring of a side not heard yet beside the red dot, and says "{side}: no sound for
  {n} min" on hover and to a screen reader; at its first sound the ring is whole again.
  Each side by itself, as often as it is true, and it brings no line, tip, notification, or
  sound. A side not heard yet stays "not heard yet", and the remark for a side never heard
  and the ten-minute question stay as they are. Ten seconds in place of sixty would turn
  the call's ring dotted at every long sentence of yours. Parked, as better than any
  remark: listening where the call app plays, opening again a side that stays silent, and
  letting the ten-minute question name a silent microphone.
- **The computer stays awake while Elg listens**, and until the transcript has caught up.
- Enter after the key that adds what was said opens the next line below the quote. A second
  press of the key followed by one undo leaves the first quote.
- The look-up shows the line that holds the words typed. Until a word is typed it lists the
  newest notes, as the note looked for in a meeting is most often one of the last.
- **What you read or press stays where it is.** While people talk, something changes at every
  turn, and on Windows the page and its bar were made anew each time: the summary jumped back
  to its top, a click under way on the bar could be lost, and the keyboard went to the title
  bar's first button. They are made anew only when they say something else, and keep the
  keyboard and the place read to. On the Mac the notes have the keyboard again after the
  summary, with the cursor where it was left. On Linux a line left out of the summary changes
  where it stands.
- **Escape answers the question before two voices become one**, on the Mac too.
- **"Who was that?" helps you remember.** It opens with what that voice said and the names it
  may be, on all three systems, as on a saved meeting; the Mac and Windows had only a field.
  It is as wide whichever way it asks, so that nothing beside it moves.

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
- **Notes are written only while somebody waits for them.** The writer takes every processor it is
  given and about 5.5 GB. When Elg is killed or crashes, the writer ends within seconds. It went on
  for as long as it took to read the meeting, which for a long one is minutes.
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
- What a meeting has no use for isn't offered. Where nothing was said, because it was closed before it
  was started or nothing was heard, there are no notes to write, nobody to name, and no transcript to
  read, in the menu or in the list of commands.
- Home scrolls as one page, and a long list folds again.
- Typing at home searches.
- Settings begins with the languages your meetings are held in. Each choice stands where
  one would look for it: who transcribes under **Transcription**, who writes the notes under
  **Your notes**. (It began with what leaves this computer for a few hours: see section 9.)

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
- **A name and its time go to the next line together**, on Linux and the Mac. Windows' text box
  has no means for it. Where they stand over a line of the transcript there is room between them:
  after a thin space "Speaker 2" and "1:59:24" read as "Speaker 21:59:24".
- **No line is cut through the middle.** Where a text goes on beyond what is seen, it runs under the
  bar, or, in Windows' text box, passes into the page over the last 24 pixels, at the top as well. The
  end of the text and the line being written on are always seen in full. A contrast theme keeps the
  plain edge.
- **A thing to do keeps its words, its meeting, and its day**, on all three systems. A long meeting's name is
  cut at 22 letters, and a little shorter where that keeps the words on one line. The day is never cut. The
  box and the meeting stand on the first line of the words.
- **The main button in a bar is round as the bar is**, and as far from its end as from its edges.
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
  writes the turn instead; if it reads as English it is kept. A turn whose words do not say
  keeps its speaker's language.
- **A model is loaded when a meeting first needs it and let go after ten minutes of talk
  without it.** A meeting set to Norwegian and English that turns out to be Norwegian does
  not keep the main model, and the other way round.

Added on 25 December, after the rule was built and run on recordings held back from the
ones it was tuned on (an English, a Norwegian, and a mixed conversation of 25 minutes
each):

- **Where a turn's words say nothing, its sound may.** In a meeting in Norwegian and
  English a Norwegian speaker's turn that does not sound Norwegian is taken to be English,
  and an English speaker's turn is taken to be Norwegian only when it sounds like nothing
  else. The detector knows Norwegian when it hears it and little else: a Norwegian turn
  sounds like another language once in 300, and it gives Norwegian nine tenths of the
  chance for four Norwegian turns in five of two seconds and more, and for one English turn
  in 400.
- **A Norwegian speaker's turn that surely sounds Scandinavian is not in doubt.** Where any
  language may be spoken, one Norwegian turn in thirteen is in doubt, most of them because
  the detector takes them for Swedish or Danish, and a doubt loads the main model: in the
  Norwegian recording nine times, and half of the speech was read twice. The chance that a
  turn is Norwegian, Danish, or Swedish, whichever of them, is counted together, and at
  nine tenths a Norwegian speaker's turn stays theirs. On what the detector made of the
  same recording that leaves 7 turns in doubt of 19, five loads of nine, and 319 seconds
  read twice of 585; of the English turns in doubt it loses none in the held recordings and
  one of 73 in a tuning recording.
- **A model loaded on a guess is let go after a minute of talk without being needed**, and
  so is one that only wrote a turn another model made nothing of. Ten minutes stands for a
  model the meeting has needed.
- **What a Whisper writes.** It may write twelve tokens for a second of speech (six cut a
  quarter of the Norwegian turns short, and cost 1.5 points of words wrong). A round of
  words that it repeats is kept once. The small model for other languages chooses among the
  meeting's languages, where the meeting names any. The Norwegian model writes by Whisper's
  rules for times, which have it begin a turn with the moment its first words are said:
  without them it returned nothing for one turn in twenty-five (8 of 199, 100 of 1,214
  seconds of speech), and the smaller model that stood in wrote those as nonsense. With
  them it writes six of the eight and the rest as it did (36.0% of words wrong against
  35.8%), for an eighth more processor time. A shorter padding after the turn was cheaper
  and worse (38.0% at three seconds), and reading an empty turn again from a moment later
  gave text for 3 of 16 tries: neither was built.
- **Memory is given back.** On Linux the engine starts itself once more with the C library
  told to hand large blocks back to the system when they are freed. A setting the user has
  made themselves stands.

Added on the evening of 25 December. The figures for all of section 8 are in
`docs/research/speech.md`.

- **Between Norwegian and English, one word can tell.** English spoken by a Norwegian right after
  Norwegian was the worst that was left: in 0.4.7 two fifths of it was taken for Norwegian and
  lost. In a meeting in these two and nothing else, one word that only Scandinavian has makes a
  turn of two words or more Norwegian, unless English words weigh against it, and one everyday
  English word makes a turn of six words or more English where no word is Scandinavian. With
  other languages in the meeting the stricter rule stands, because German, Dutch, and Slovak
  share words with both.
  Where the words say nothing, a turn that surely sounds Scandinavian is Norwegian, even when
  the speaker was speaking English: one English turn in 150 sounds so.
- **Norwegian after Norwegian is not read twice.** While the main model is in memory it
  read every turn first, whoever spoke. A Norwegian speaker's turn that surely sounds
  Norwegian (nine tenths of the chance, among all the languages the detector knows) goes
  straight to the Norwegian model. The same words are right in the mixed recording, for
  a seventh less work. The detector is not asked about an English speaker's turn, which the
  main model reads either way: asking cost an English meeting an eighth more work, and took
  four turns of English with a Dutch accent for Norwegian where one had been.
- **A turn too short to tell its language keeps no model in memory.** Under a second of
  speech says nothing, so the model it goes to is let go after a minute without a longer
  turn. One "yes" at the start of an English meeting had kept the Norwegian model for ten
  minutes.
- **A turn is read with a little of the sound around it**: 0.3 seconds before it and 0.1
  after. The detector of voices begins a turn where the voice is at its full strength, and a
  model makes nothing of some turns that begin with their first word. A voice counts after a
  tenth of a second, where it took a quarter, so a short "yes" is heard. The price is
  that a sneeze may become a "Yeah."
- **A voice is known by everything it has said.** In a meeting it was known by the first turn
  that was long enough, whoever else spoke in it, and one person got several names. Its
  print is now added up over the meeting, each turn by its length and ten seconds of a turn
  at the most. Two voices are the same from 0.40 on, and a new one is taken in after
  two seconds. In a later meeting a friend is recognised from 0.60 on: at 0.55 strangers got
  a friend's name now and then, and at 0.60 none did, through three kinds of microphone.
- **Each meeting teaches Elg the voices it knows.** Somebody recognised who was heard for longer
  than ever before is known by that from now on, if it is surely the same person (0.65).
  A name put right goes to the voice it belongs to, and a friend who was mistaken for
  somebody keeps their own.
- **What only describes a sound is not written**, "[Music]" or "(coughs)", and neither is a text in
  an alphabet that none of the meeting's languages has.
- **The two Whispers do the same work without the copying.** As sherpa-onnx exports a Whisper, it copies
  all that each layer keeps for every piece of a word, with room for 448 pieces however few there are, and
  cuts all that was heard into heads again in every layer. That was most of what Norwegian cost. The
  engine now carries the steps of the Norwegian model and of the small one for other languages said
  again without it (`scripts/lean-whisper.py`, 300 kB for both). They refer to the tables in the files
  that people have downloaded, so there is nothing new to download. **The numbers are the same to the
  last bit**, and with them every line of a meeting: that was the condition, and it is why the steps are
  the runtime's own, in the runtime's order.
  - The runtime takes tables only from the folder of the file that names them, so the engine writes the
    steps beside the model when it opens one, and again when a newer Elg brings others.
  - It knows a model by its name, its length, and a number made of 64 pieces of it. Another model, a
    folder where nothing can be written, and steps that don't open are no error: the model runs
    as it was downloaded, and the log says why.
  - On Apple's runtime (`--provider coreml`, to try it) the model runs as it was downloaded.
- **Two threads for the speech models**, where there were four on a computer with four cores or more. The
  last two save a tenth or two of a second on a line and cost a fifth to a quarter of the processor's
  time, for as long as somebody talks. Two are enough on a much slower computer than the one this was
  measured on, where a single core reads a meeting in both languages in a quarter of the meeting's time.
- **The budget in section 5 of the design of 16 December holds**, just, for a meeting that goes back and
  forth between Norwegian and English as well. Such a meeting is 0.1 GB over it for somebody who keeps a
  folder of questions and answers. The figures are there.

## 9. Say less

The user, on 25 December, of "Nothing from your meetings. Once a day Elg asks GitHub whether
there's a newer version.": "Texts like [these] are not needed, you say too much." So every
text in the three apps was held up against one question: what would go wrong if it were not
there? Where the answer is nothing, it goes.

- **No reassurance.** The app does not say that nothing leaves, that files are plain, that
  sound is not kept, or that a setting is safe. It is so, and the guide and the website say
  it. The welcome page says it once, in its first sentence.
- **A switch says what it does in its name.** No line under it repeats the name, or tells
  what happens when it is off.
- **A limit is said when it matters.** "Used from the next time you press Start" stands in
  Settings only while Elg listens, and what waits for the next start of Elg is said when it
  is chosen.
- **A hint belongs to a button without a word.** A button that has a word shows its key and
  nothing more.
- **A dialog's title and its buttons are the question.** There is no line between them that
  says the same.
- **An empty part is not there.** What Elg remembers is listed once there is something.
- **What went wrong is still said**, and what to do about it, in one sentence where one will
  do.
- **What is already seen is not counted.** Look up and Search say when nothing was found, and
  otherwise let the list speak. A meeting is listed by its name, with its day beside it as on the
  home screen ("Board meeting, Monday"), and any other note with its folder. Under the name stands
  a line of the notes, not who wrote them. **Check Elg** lists what needs fixing, or says that everything is in
  place.
- **A note says who wrote it in three words**, "Written by Elg.", where it said that it was
  written on this computer from your notes and the transcript. With a service it is "Written by
  Elg with", and the model's name. The line stays, because whoever is sent the note should know that a
  person didn't write it, and because Elg tells its own notes from yours by it. Notes from before
  are read as they were.
- **The website is held to the same question.** A thing is said once, on the page it belongs to.
  No page names the models or tells how they are used, except the credits, and none says that the
  ticking is yours. "How it works" told the same meeting as the guide: it is gone, and its address
  leads there. What leaves the computer, where Elg falls short, how to get it past the warnings of a
  Mac and of Windows, and what the law says all stay.
- **The website is about the app people can download.** It leads with the key that adds what was
  said, which no release before 0.5.0 has: until 0.5.0 is the newest release, the first page, the
  download page, and the page about your questions say that it comes with the next version, and the
  guide says which version it is for. What else is new waits its turn (`since` in `web/build.py`).
  All of it changes by itself when the site is built for that release.

## Not decided here: the owner's steps

- Signing: an Apple Developer ID (99 USD a year) and a Windows certificate or the Microsoft
  Store. Until then the download page says plainly what each system will show.
- A second place to fetch the notes model from, the repository's description on GitHub, and
  fewer, larger releases.
- A sound check that also proves the call's side, and everything in the reviews' lists of
  new features: after five outside people have tried the app.
