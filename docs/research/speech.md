# What was measured of the speech engine

How much of what is said Elg writes down right, in which language, under whose name, and
what that costs the computer. Measured in December 2026 on recordings whose words, speakers,
and languages are known. Scripts counted all of it against the transcripts that came with
the recordings; nobody judged a line by eye. "Before" is Elg 0.4.7, on the same recordings.

How far to trust it: these are other people's conversations, played to the engine from a
file. No call app has squeezed the sound, and the English is spoken around a table at three
universities, mostly by Europeans. The Norwegian is Bokmål, Nynorsk, and dialects. No other
language has been measured. All of it ran on one laptop with an i9-12900H, on one of its
cores, while the laptop was busy with other things.

## The recordings

| | What it is | Words |
|---|---|---|
| Whole meetings | Ten meetings of the AMI corpus (CC BY 4.0), 3 hours and 13 minutes: four people around a table, their headsets mixed into one | 24,960 |
| Short turns | 319 turns by 16 people in AMI meetings, one after the other: 20 minutes of speech in 25 | 3,445 |
| Norwegian | 167 turns by 62 people in NB Samtale (CC0): 22 minutes of speech in 25 | 3,745 |
| Norwegian and English | 112 turns of the one and 92 of the other, mixed: 74 people, 25 minutes | 3,705 |
| Accents | The same English text read by 7 Norwegians, and by 8 Swedes and 8 Danes (Speech Accent Archive, CC BY-NC-SA), each piece of it between two turns of Norwegian: 6 and 13 minutes | |
| Voices | Thirteen whole AMI meetings; of nine of them the group's second and third meeting too | |
| Noise | 24 minutes of keyboards, coughs, dogs, and clocks (ESC-50, CC BY-NC) | none |

The rules for languages were chosen on other recordings than the first four, and the last of
them, for accents, on the accents themselves too. The voices were split in two: the rules were
chosen on six meetings and tried on the other seven.

**Right** is the share of the words in the transcript that Elg wrote, in their place.
**Errors** counts the words that are missing, changed, or added, against the words that were
said, so the two do not add up to a hundred.

## Words

| | Before: right | errors | Now: right | errors |
|---|---|---|---|---|
| Whole meetings, set to English | 79.1% | 23.1% | 80.6% | 21.9% |
| Short turns, set to English | 71.5% | 30.2% | 79.9% | 21.9% |
| Norwegian, set to Norwegian | 59.9% | 42.3% | 68.4% | 32.9% |
| Norwegian and English, set to both | 59.9% | 41.9% | 68.2% | 32.9% |
| One of the English meetings, set to both | 68.7% | 33.0% | 82.3% | 19.9% |

Of the ten meetings nine are better, by up to three points in a hundred, and one is worse, by
three tenths of a point.

**A turn is read with a little of the sound around it.** The detector of voices begins a turn
where the voice has its full strength and ends it where the voice drops. A soft first sound
falls outside, and of words that begin at the very first moment a model now and then makes
nothing at all. Tried on the short turns, before the change that comes next, in tenths of a second
before and after:

| Before and after | Right | Errors |
|---|---|---|
| none | 71.5% | 30.2% |
| 1 and 1 | 73.4% | 28.2% |
| 2 and 1 | 74.9% | 26.9% |
| 2 and 2 | 75.1% | 26.7% |
| 3 and none | 74.7% | 27.1% |
| 3 and 3 | 75.0% | 26.7% |
| 5 and 3 | 76.0% | 26.0% |

On five whole meetings and the short turns together, 0.1 s after a turn read as well as 0.3 s or better
(12,781 words right of 15,563, against 12,731) for 2 to 4% less work. With 0.2 s before a turn the
meetings came out the same and the short turns worse: 77.3% right where 0.3 s gave 79.9%. So a turn is
read with 0.3 s before it and 0.1 s after it.

**A voice counts after a tenth of a second**, where it took a quarter, so "yes" and "no" are
heard. On the headsets of six people that raised the words right by up to 4.5 points and
lowered them for nobody. Listening for fainter voices as well (a bar of 0.35 for the detector,
where it has 0.5) wrote many words that nobody said: on one headset the errors went from 68%
to 132%.

**The Norwegian model says when each word was spoken.** Without the times it returned nothing for 8
of 199 turns, which were 100 of 1,214 seconds of speech, and the small model that stood in wrote
nonsense. It now reads six of the eight. It may also write twelve tokens for a second of speech, where
six cut a quarter of the turns short and cost 1.5 points.

## Languages

A meeting that may be in Norwegian and in English is written by two models, and a turn given
to the wrong one is lost: the Norwegian model translates English into Norwegian, and the main
one writes Norwegian as nonsense. This is how much of the speech ended up in a line of the other
language, in a meeting set to Norwegian and English:

| | Before | Now |
|---|---|---|
| English, short turns | 9.7% | none |
| Norwegian | none | none |
| The mixed recording: its English | 19.2% | 13.7% |
| The mixed recording: its Norwegian | 4.4% | 3.5% |
| English read by Norwegians, right after Norwegian | 39.8% | 0.9% |
| the Norwegian around it | 1.2% | 7.5% |
| English read by Swedes and Danes, right after Norwegian | 20.5% | 6.7% |
| the Norwegian around it | 2.1% | 3.2% |

Most of what is left in the mixed recording is in turns that hold both languages, because the one
speaker began before the other had stopped: 20 of the 24 seconds of English that the Norwegian model
wrote, and 22 of the 36 seconds of Norwegian that the main one did. The Norwegian that is lost around
the Norwegians' English is 8 seconds of 105, in four places.

**The words decide first.** The main model writes Norwegian as if it were Swedish or Danish, so its text
gives Norwegian away. Of the turns of six words or more, the rules knew 880 of 881 English ones and
289 of 301 Norwegian ones, and took 7 Norwegian ones for English. Of turns of two to five words they know
33 of 65 Norwegian ones, and none was wrong. Those are the turns the rules were chosen on. In the mixed
recording, which they were not, they knew all 51 English turns and 107 of 110 Norwegian ones of six words
or more, were wrong for one, which holds both languages, and knew 13 of 37 shorter Norwegian ones.

**The sound decides where the words say nothing.** The detector that listens to it is not enough alone.
Of its 107 languages it names English as the likeliest for 17% of English turns of one to two seconds and
52% of those over five; it hears Welsh and Dutch in British and European English. It knows Norwegian for
92% of turns of two to five seconds and 99% of longer ones. Norwegian, Swedish, and Danish together have
nine tenths of the chance for 28 of 4,279 English clips (0.7%), and for 46% of Norwegian ones of 1 to
1.5 seconds, 75% of those of two to three, and 96% of those over five.

Section 8 of `docs/superpowers/specs/2026-12-25-polish-push-design.md` says how the two are put
together.

## Voices

**In a meeting.** Elg goes by everything a voice has said so far. It went by the first turn of a
voice, and gave somebody a new number each time they sounded a little different.

| Thirteen meetings of four people | Before | Now |
|---|---|---|
| Names given | 7.2 | 4.5 |
| Talk that has the right name | 61% | 70% |

A turn gets one name, and people speak at the same time: with every turn under the name of whoever
says most in it, 74.5% would be right.

**In the next meeting.** Everybody in the first meetings was known, 47 people, and five of the
groups met again.

| Turns of two seconds and more | Before | Now |
|---|---|---|
| Recognised | 55% | 92% |
| Given somebody else's name | 25% | 4% |
| Not recognised | 20% | 1% |

- **A little is enough.** One clean turn of three seconds, and somebody is recognised in 83% of
  their longer turns; ten seconds do as well as a whole meeting. An earlier Elg kept a voice's first
  turn, whoever else spoke in it, and somebody known by that is recognised in 51%. Each meeting in
  which they are recognised, and each time you name them, makes that better.
- **The bar is 0.60.** At 0.50 somebody who is not known was given the name of somebody who is in
  up to 16% of their turns, at 0.55 in 0.5%, and at 0.60 in none.

**Through another microphone.** Four of the groups' second meetings were also recorded through
microphones clipped to their clothes and one lying on the table. People known by their headsets, heard
through:

| | Recognised | Given somebody else's name | Not recognised |
|---|---|---|---|
| The same headsets | 94% | 4% | 2% |
| Microphones on their clothes | 95% | 3% | 2% |
| One microphone on the table | 94% | 2% | 4% |

Known by ten seconds, somebody at the table is recognised in 81%. No stranger was given a name through any
of them; at a bar of 0.55 they were in up to 8% of their turns.

**One person or two.** When a name is put right, Elg asks itself whether the voice was the friend's
after all. Twenty pairs of prints of one person, learned in two meetings, are alike by 0.76 to 0.98,
and 2,326 pairs of two people by 0.73 at the most. From four seconds of speech on, a bar of 0.65
splits a person in two once in 104 times and takes two people for one 7 times in 13,612.

## What nobody said

A model for speech writes something for almost any sound. Twelve kinds of sound, 24 clips of five seconds of
each, in a meeting set to Norwegian and English:

| Sound | Lines written for 24 clips |
|---|---|
| Knocks, mouse clicks, keyboards, footsteps, a vacuum cleaner | none |
| Coughs, somebody drinking, an alarm | 1 each |
| Breathing | 3 |
| Laughter | 5 |
| A dog | 6 |
| Sneezes | 16 |

Most of the lines are "Yeah." There were two thirds as many before a voice counted after a tenth of a second:
that is the price of hearing a short "yes". A text that only describes a sound, "[Music]" or "(coughs)", is
not written, nor is one in an alphabet that none of the meeting's languages has.

## Memory and processor

The engine's own memory, looked at four times a second. "Most" is the highest it reached.

| | Before: typical | most | Now: typical | most |
|---|---|---|---|---|
| Whole meetings, set to English | 1,270 MB | 1,515 MB | 892 MB | 1,133 MB |
| One of them, set to Norwegian and English | 1,680 MB | 1,991 MB | 1,100 MB | 1,336 MB |
| Norwegian, set to Norwegian | 1,694 MB | 1,907 MB | 485 MB | 571 MB |
| Norwegian, set to both | 1,853 MB | 2,117 MB | 701 MB | 1,411 MB |
| Norwegian and English, set to both | 1,803 MB | 2,045 MB | 1,327 MB | 1,517 MB |

A model is loaded when it is first needed and let go again: after ten minutes of talk without it, or
after one if it was loaded on a guess. On Linux, memory that is freed goes back to the system at once.

**The Norwegian model, and the small one for other languages, do the same work without the copying.**
Both are Whispers, in the form sherpa-onnx exports them. For every piece of a word that form copies all
that each layer keeps, with room for 448 pieces however few there are, and in every layer it cuts the
whole of what was heard into heads again. Over four minutes of Norwegian that came to 276 GB of memory
asked for and given back, and most of the processor's time. The engine now carries the steps of the two
models said again without it (`scripts/lean-whisper.py`), and the tables stay in the files that people
have downloaded. A piece of a word takes 11 thousandths of a second where it took 60 to 77. The numbers
that come out are the same to the last bit, and so are all 1,141 lines of the six recordings it was tried on.

What follows the agenda and finds the answers is a program of its own. It holds 160 MB through a meeting,
and 255 MB for somebody who keeps a folder of questions and answers. It was 373 and 673 MB while each model
was read whole: most of one is a table of a quarter of a million pieces of words, and a meeting uses a few
thousand of them. The large tables now stay in the model's file, and every one of 342 answers is the same.
Three points on the agenda cost it 0.15 seconds of processor a turn.

The work, in thousand millions of instructions. Unlike seconds, they do not depend on what else the
computer is doing.

| | Before | Now | |
|---|---|---|---|
| Whole meetings, set to English | 14,719 | 16,549 | +12% |
| One of them, set to Norwegian and English | 2,129 | 1,990 | −7% |
| Short turns, set to English | 1,819 | 2,218 | +22% |
| Short turns, set to Norwegian and English | 2,386 | 2,280 | −4% |
| Norwegian, set to Norwegian | 4,131 | 3,563 | −14% |
| Norwegian, set to both | 4,485 | 3,951 | −12% |
| Norwegian and English, set to both | 3,846 | 3,992 | +4% |

More is read than before: the sound around each turn, the short turns that went unheard, and the
Norwegian that the model now writes where it gave up. In English that costs more. In Norwegian the
copying that is gone was worth all of it, and more than this table shows, since copying takes few
instructions and much time.

In seconds, on one performance core of an i9-12900H and with nothing else of weight running, as shares of one
core through 25 minutes of talk:

| | Before | Now | | On average |
|---|---|---|---|---|
| English | 224 s | 276 s | +23% | 0.2 cores |
| Short turns in English | 233 s | 297 s | +27% | 0.2 cores |
| Norwegian and English by turns | 791 s | 640 s | −19% | 0.4 cores |
| Norwegian | 943 s | 653 s | −31% | 0.4 cores |

All that is read now, with the copying still in it, was 1,171 s for the two by turns and 1,613 s for
Norwegian. The budget is about 1.5 cores on average.

Each speech model runs on two threads. With four a line came 0.1 seconds sooner in English and 0.2 in
Norwegian, for a fifth to a quarter more of the processor's time.

## Tried and left

- **A shorter silence after a Norwegian turn.** The Norwegian model reads every turn with ten seconds
  of silence after it. Three seconds were cheaper, and 38.0% of the words were wrong where it was 35.8%.
- **Reading an empty turn again** from a moment later gave text for 3 of 16.
- **The voice's print from the first ten seconds of a turn** in place of all of it: the right name for
  68% where it is 70%.
- **Keeping freed memory in larger pieces**, 1 MB for 128 KB: the same.
- **Leaving the speech models' tables in their files**, as those that follow the agenda are: no gain.
  Every table is used for every piece of a word, so all of them are in memory anyway.
- **A cheap first look at which piece of a word comes next**, with a proof that the choice is the same:
  mostly four or five of the 51,865 were left to compare in full, but in one case out of eleven nearly
  all of them were.
- **Adding up what two meetings taught of a voice**, where Elg keeps the longer: the same.

## Known limits

- A turn gets one name and one language. When two people speak at once, or somebody changes language in
  the middle of a sentence, part of it is wrong.
- Names of people, places, and products are written as they sound. "Correct a word" is for those.

## To measure again

`ELG_EXPLAIN_LANGUAGES=1` has the engine say for each turn which language it was taken for and why.
`DEVELOPERS.md` says how to run it on a recording. The recordings are not kept here: AMI, NB Samtale,
and ESC-50 are free to download, under the terms named above.
