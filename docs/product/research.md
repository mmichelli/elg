# What people say about meeting-notes apps

Gathered on 22 December 2026. Quotes are copied as they were written, with a
link and a date. "People" counts different names, not messages.

## How far to trust this

- **Read:** five Hacker News threads about such apps (the two longest not quite to the
  end), two threads on the Obsidian forum, the titles of the most wanted issues in six
  open-source projects, and about twenty of those issues with their comments. Two more
  long Hacker News threads I searched for the words that mattered.
- **App Store reviews:** the most recent ones Apple publishes for Granola (36), Otter
  (102), Fireflies (43), and Plaud (50). I read those of three stars or fewer. They
  say why people leave, not how many. Apple gave no reviews for Krisp or MacWhisper.
- **Reddit: I could not get in.** It turns automated readers away, and a public archive
  was down. Nothing here is from Reddit, and that is a real gap.
- **Norwegian: thin.** I found one user with Norwegian meetings, one review in the
  Norwegian App Store, and pages by companies that sell something. I found no guidance from
  Datatilsynet on this exact subject, and no independent test.
- The people on Hacker News and GitHub are mostly developers. They ask for scripts and
  model choices more than others would.
- I marked what I infer. The rest is what they wrote.

## About Elg itself

The repository is a week old. It has no stars, no issues, and no discussions. Each
file of the last releases was downloaded one to six times, and some of those must be
our own. **As far as I can see, nobody outside has used Elg yet.** (Inferred: Elg
counts nothing, and should not.)

## 1. Names are heard wrongly, and then nothing can be trusted: ten people

The most specific complaint I found, about five products, and the one closest to home.

- Somebody with Norwegian meetings, on Meetily: "Whisper struggles with proper nouns, client names, and
  domain jargon — especially in non-English languages (Norwegian dialects in our
  case)." Helgevold became Helgerod, Devinco became Drinkwater, and "user stories"
  became "Juicy Stories". "These mistakes are systematic and persist across
  recordings." Seven people agreed with a thumb.
  [Meetily #474](https://github.com/Zackriya-Solutions/meetily/issues/474), 20 May 2026
- Somebody with Italian ones, on the same: "same systematic issue with Italian business calls". Same
  link, 10 July 2026
- Somebody with Swedish ones, on Yogurt: "misheard names and words end up in the summary too, so right now
  I can't trust it without checking the transcript separately."
  [Yogurt #63](https://github.com/FrigadeHQ/yogurt/issues/63), 22 December 2026
- "Today a wrong line can't be fixed, so it stays wrong in search, Ask, exports and the
  summary." Same issue, 16 November 2026
- "To correct errors, users must export or copy text to an external editor."
  [Meetily #377](https://github.com/Zackriya-Solutions/meetily/issues/377), 2 March 2026
- Asking for a word and what it is "heard as", because a list of right words does not
  help when the name comes out as another word.
  [Yogurt #336](https://github.com/FrigadeHQ/yogurt/issues/336), 11 December 2026.
  It was built three days later.
- "I've saved 100s of calls and they can't even get my name right." Plaud,
  [App Store](https://apps.apple.com/us/app/id6450364080), 21 September 2026
- Also [Muesli #414](https://github.com/Muesli-HQ/muesli/issues/414) (14 August 2026),
  and two makers of such apps on
  [Hacker News](https://news.ycombinator.com/item?id=48535750) (15 June 2026).

**A warning from those who built it.** One dictionary "rewrites everyday words":
"north" became "Northcap", and "Caivex's" lost its ending
([Muesli #772](https://github.com/Muesli-HQ/muesli/issues/772), 16 November 2026).
Another leaked its hints into the transcript
([Minutes #1430](https://github.com/silverstein/minutes/issues/1430), 30 November 2026).

## 2. Why people stop

**It lost a meeting.** Six people, and the angriest.

- "For Granola to say it has lost the transcripts." Granola,
  [App Store](https://apps.apple.com/gb/app/id6739429409), 3 November 2026
- "Will quite often look like it's recording but when you hit the end button, it doesn't
  save anything." Fireflies, [App Store](https://apps.apple.com/us/app/id6463164203),
  19 December 2024. Three more Fireflies reviews tell of crashes or meetings that were
  never recorded (30 January and 7 February 2024, and 29 May 2025).
- "Most of these apps are incredibly buggy and crash all the time, taking the recorded
  audio with them." [Hacker News](https://news.ycombinator.com/item?id=48533220),
  14 June 2026

**The notes are wrong, and checking costs more than writing.** Eight people.

- "They fabricate things that were never said [...] and they emphasize the totally wrong
  thing." [Hacker News](https://news.ycombinator.com/item?id=48095379), 11 May 2026
- "I've even had the note taker say essentially the opposite of what we decided on
  because we flip-flopped multiple times."
  [Hacker News](https://news.ycombinator.com/item?id=43775373), 23 April 2025
- "After you spend twice as long editing out the errors, figuring out which of the two
  Daves was talking each time." [Hacker News](https://news.ycombinator.com/item?id=46148354),
  4 December 2025

**Nobody reads them.** Three people. "The AI was producing summaries, which they would
then never read." [Hacker News](https://news.ycombinator.com/item?id=48094223),
11 May 2026

**The app grew, or shrank under them.** "The app went from simple
intuitive and easy to use to complex confusing [...] Make a simple mode. Sometimes less
is a lot more." Plaud,
([App Store](https://apps.apple.com/us/app/id6450364080), 22 October 2026). Two others that month
are angry that naming the speakers was taken away.

**It pushed itself in.** "The service added itself to a meeting in my calendar without my
knowledge or consent." Otter, in the Norwegian
[App Store](https://apps.apple.com/no/app/id1276437113), 13 April 2025

**Price, sign-in, and cancelling** fill most of the other low reviews. Elg has none of the
three.

## 3. I forgot to start it: four people

- "I'd forget to start it and walk out of an hour-long meeting with nothing written
  down." The reason somebody built an app of their own.
  [Hacker News](https://news.ycombinator.com/item?id=48521236), 13 June 2026
- "It's easy to forget to start recording, especially for ad-hoc calls."
  [Meetily #387](https://github.com/Zackriya-Solutions/meetily/issues/387), 5 March 2026,
  and the same wish in [#218](https://github.com/Zackriya-Solutions/meetily/issues/218)

Elg offers to take notes when a call starts, and does not start by itself.

## 4. Languages other than English, and two at once: ten people

- "I want to be able to get my meeting summaries in the language spoken in the
  meeting." Sixteen thumbs and six voices.
  [Meetily #233](https://github.com/Zackriya-Solutions/meetily/issues/233), 2 November 2025
- "Meetings conducted in two languages (e.g. French and English) produce summaries that
  inconsistently mix languages. The output is unreliable enough that users fall back to
  raw VTT transcripts."
  [Anarlog #4436](https://github.com/fastrepl/anarlog/issues/4436), 6 March 2026
- "We have meetings that switch between languages [...] Would be great if it can listen
  for two or three languages at one time." Otter,
  [App Store](https://apps.apple.com/us/app/id1276437113), 10 December 2026
- A Norwegian company that sells a rival says that Google Meet's notes do not come in
  Norwegian, that Zoom's summaries do not either, and that Teams varies "særlig med
  dialekter, bransjeterminologi og veksling mellom norsk og engelsk".
  [Dara](https://www.meetdara.no/blog/transkribere-videomoler-norsk-guide), updated
  19 October 2026. A seller's claim; I did not check it with Google or Zoom.

## 5. Plain files in my own folder: six people

- "Yours appears to fit my 'I just want markdown' case better." Why somebody left
  Hyprnote for Trace.
  [Hacker News](https://news.ycombinator.com/item?id=48545225), 15 June 2026
- "I would like a setting that automatically saves/exports as MD all meeting notes to a
  specific folder." [Muesli #248](https://github.com/Muesli-HQ/muesli/issues/248),
  25 June 2026
- "Getting data in has consistently been the point of failure."
  [Hacker News](https://news.ycombinator.com/item?id=44728215), 29 July 2025

## 6. Linux: the most wanted thing in two projects

[Anarlog #67](https://github.com/fastrepl/anarlog/issues/67) has 94 thumbs, and
[Meetily #32](https://github.com/Zackriya-Solutions/meetily/issues/32) has 49. In both,
it is the issue with the most. Yogurt has since come to Linux, so the field is not empty.

## 7. Run something when the notes are ready: six people

- "You can set it to trigger a custom script when it completes a meeting transcription,
  which I use to move the transcript to my obsidian vault and trigger some more work."
  Praise, for Muesli. [Hacker News](https://news.ycombinator.com/item?id=50462673),
  12 November 2026
- A webhook when a summary is done:
  [Meetily #595](https://github.com/Zackriya-Solutions/meetily/issues/595), 10 July 2026,
  and three people under Hyprnote's launch, July 2025
- One who had it: "My script logs show zero hook invocations across weeks of usage."
  [Anarlog #4256](https://github.com/fastrepl/anarlog/issues/4256), 26 February 2026

Half of what they use it for, Elg does already: the notes are in the folder. **I found
nobody asking for a model that proposes what to do.** The nearest is a note by one of
Anarlog's own makers.

## 8. Agendas: praised everywhere, asked for nowhere

People love agendas. "No agenda, no attenda"
([Hacker News](https://news.ycombinator.com/item?id=44447408), 2 July 2025), and at
least six others in that thread agree. But I found **nobody** asking a notes app to follow
one, and no issue with "agenda" in its title at Meetily or Anarlog. The nearest is one
person whose own script is given the agenda to help the transcription.

That can mean nobody has thought of it, or that nobody needs it. The research cannot tell
which; ten people using it can.

## What changed my mind

1. I expected better notes to be the first bet. Wrong *names* are what people can point
   to, and they spoil the rest.
2. The agenda is Elg's own idea. It is not an answer to a request, so it has to be shown,
   not explained.
3. Not losing a meeting matters more than any feature. Elg is strong here, and says so
   only in passing.
4. A script that runs afterwards is a real wish of a few. A model on top of it is ours.
