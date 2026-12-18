# What the papers say Elg should try

Found on alphaXiv on 2026-12-18 and saved there in the folder "Elg". The
first version of this page was a reading list judged mostly from abstracts.
This version comes from reading the sixteen papers in full and following
about forty of the papers they cite. Several things the first version said
turned out to be wrong, and they are listed below.

How far to trust it: the sixteen were read whole. The cited papers were read
for method and main results, some only in part. The numbers behind each
recommendation were checked against the paper text. Licences are as the
papers state them; read the repository before using any data. Nothing here
is built.

## What to try, in order

1. **Measure differently before building anything.** Our agenda test is
   city council meetings, where the chair announces each item. That is the
   easy end: the same method scores 0.98 there and 0.75 to 0.87 on research
   meetings ([TCR](https://arxiv.org/abs/2411.00038)). TCR has agenda-style
   topics for ordinary meetings and a script that adds items nobody
   discussed, which is our false-note case. Score per item, with false notes
   and timing beside it, and always next to two baselines: a note every N
   turns, and notes at random. On the usual single score those baselines do
   about as well as real methods ([When F1 fails](https://arxiv.org/abs/2512.17083)).
2. **Keep a running estimate of which item the meeting is on, and let
   agenda order steer it.** This came out of our own measurement, not a
   paper; see "Does agenda order help?" below. On 395 meetings it raises
   the right notes from 36% to 46% of the items at the same number of bad
   notes. About half of that comes from letting the items compete with each
   other and with "none of them" in place of a separate bar for each item,
   and half from preferring the next item on the list. Matching against a
   stretch of talk and adding word overlap, which
   [topic-to-timestamp](https://arxiv.org/abs/2606.20890) found worth 18
   points, Elg already does: the head reads the last eight turns and has a
   word-overlap input.
3. **Give each agenda item several spoken-style wordings and take the best
   match.** On real call transcripts, a list of phrasings scored 0.708
   against 0.660 for one description, and six embedding models of different
   sizes all landed in the same place
   ([Dialpad](https://arxiv.org/abs/2609.00330)). A bigger model will not fix
   "worded differently from how people talk"; more wordings might. Elg
   already does this for Q&A notes.
4. **Replace the fixed "80% sure" bar for answers.** An absolute score is
   the weakest signal for deciding whether to show anything; how far the
   best match stands out from the rest is better
   ([Magnitude mirage](https://arxiv.org/abs/2609.15578),
   [abstention in reranking](https://arxiv.org/abs/2402.12997)). That needs
   a background to stand out from, and a folder with five notes has none.
   One way round it, which is our own idea and in no paper: ship a few
   hundred generic meeting questions and compare against those. The same
   measure can drop entries two and three from the Ctrl+Shift+A list when
   they do not stand out.
   [Conformal prediction](https://arxiv.org/abs/2403.18973) is the textbook
   way to size such a list.
5. **Make `save_summary` check more than the quote.** A study of 1,049
   assistant failures on meetings found the commonest kinds are vague talk
   turned into a definite claim (27.3%), invented counts (16.9%), the wrong
   speaker (16.0%), an open matter reported as decided (13.4%) and made-up
   action items (10.4%)
   ([Evaluation-as-search](https://arxiv.org/abs/2608.20392)). Plain rules
   catch a good part: a number or date in a point must be in the quoted
   lines, an owner must be the speaker or named there, "everyone agreed"
   needs more than one speaker, and each point says whether it was decided,
   proposed or left open. The rules are our proposal; the list of failures
   is the paper's, and it doubles as a test set.
6. **For a question that leans on the turn before** ("and with you?"),
   search twice: once with the turn as said, once with a few words added
   from the previous turn, and merge the two lists with the first counting
   double. Never rewrite what was said
   ([faithful query resolution](https://arxiv.org/abs/2610.15034),
   [QuReTeC](https://arxiv.org/abs/2005.11723)).
7. **Try the agenda model for answers too.** Elg ships two embedding
   models. On a [Scandinavian benchmark](https://arxiv.org/abs/2406.02396)
   the one used for the agenda (multilingual-e5-base) averages 57.9 and the
   one used for answers (paraphrase-multilingual-mpnet-base-v2) 53.2. The
   benchmark is general, not question matching, so this is a cheap test and
   not a conclusion. If it holds, the download gets smaller as well.

Lower down, worth a look later:

- An entailment check between a summary point and its quote, as a warning
  and never a refusal. Small models are right about three times in four on
  meeting text ([MiniCheck](https://arxiv.org/abs/2404.10774),
  [SAUCE](https://arxiv.org/abs/2611.06812)) and swap speakers and tenses.
  None has been tested in Norwegian.
- Cue phrases ("next item") as one more input to the checker, never as a
  trigger. See the correction below.
- Using the words to shorten or lengthen the wait for silence before the
  answer key acts. Silence stays the trigger.

## The first measurement on ordinary meetings

Run on 2026-12-18: the shipped model and head, at the shipped bar, on twelve
meetings from each of seven sources in TCR. An item counts as right when
Elg's first note for it falls inside the stretch where that topic was
discussed. As many never-discussed items again were added to each agenda,
taken from other meetings of the same source.

| Meetings | Items | Right | Wrong time | Missed | Never-discussed noted | In order, even steps |
|---|---|---|---|---|---|---|
| City councils (MeetingBank) | 63 | 59% | 8% | 33% | 0% | 67% |
| Planning commission (NCPC) | 70 | 44% | 19% | 37% | 27% | 61% |
| Parliament committees | 86 | 21% | 6% | 73% | 2% | 58% |
| Project meetings (ELITR) | 61 | 46% | 15% | 39% | 7% | 70% |
| Design meetings (AMI) | 58 | 22% | 19% | 59% | 16% | 74% |
| Research meetings (ICSI, QMSum topics) | 65 | 31% | 26% | 43% | 18% | 66% |
| Research meetings (ICSI, own topics) | 44 | 45% | 16% | 39% | 2% | 68% |

Noting at random, as often as Elg does, is right 2% to 7% of the time.

What it says:

- Councils are the easy end, as the papers warned. Elsewhere Elg is right
  for between a fifth and a half of the items.
- The last column is a baseline that reads nothing: it is told the order
  the discussed items came in and the length of the meeting, and notes the
  items at even steps. It lands inside the right stretch more often than
  Elg on every source. We first read that as "order is worth more than the
  matching". The next section tested that, and it does not hold: what the
  baseline really uses is the length of the meeting, which Elg cannot know
  while the meeting is running, and the fact that a few long topics are
  hard to miss when you spread your notes evenly.
- Moving the bar does not fix it. From -0.5 to 1.5 the right column moves a
  few points while wrong notes and misses trade against each other.

Limits: twelve meetings a source, one sample. Topic titles for some sources
were written by a model from the minutes and are longer than what a person
types. A note just before a topic's stretch counts as wrong. The script is
`card.py`, kept with the training files, outside this repository.

## Does agenda order help?

Yes, used softly. Run on 2026-12-18, first on the 84 meetings above, where
nothing was outside chance, and then on all 395 usable TCR meetings (2,100
items). Settings were always picked on four fifths of the meetings and
scored on the rest, with the sessions of one recording kept together. The
agenda was given three ways: in the order the items came up, with one
neighbouring pair swapped, and shuffled. The shuffled agenda is the check:
a gain that comes from order has to vanish there.

Two designs were tried.

- **Order as inputs to the head** ("this item is next on the list", "this
  one skips ahead", "this one is behind"). Worse than the shipped head.
  One early wrong note moves the place on the list and everything after it
  is judged from the wrong place. Refitting the head on these meetings,
  with every turn inside a topic's stretch as a positive, was also worse
  than the shipped head: 26% right against 37% on the 84 meetings.
- **A running estimate of the current item**, on top of the shipped
  scores. Each turn the estimate may stay, move to the next item, jump
  elsewhere, or go off the agenda, and an item is noted once it holds
  enough of the estimate. With the jump as likely as the step to the next
  item, the same machinery has no sense of order, which separates the two
  effects.

Right notes and bad notes (wrong time or never discussed) out of 2,100
items, with the settings picked to give no more bad notes than the shipped
head at that bar:

| Shipped bar | Shipped | Estimate, no order | With order | One pair swapped | Agenda shuffled |
|---|---|---|---|---|---|
| 0 | 827 / 822 | 902 / 793 | 988 / 817 | 965 / 821 | 790 / 807 |
| 0.5 (as shipped) | 759 / 634 | 847 / 623 | 959 / 625 | 936 / 626 | 761 / 640 |
| 1 | 674 / 454 | 776 / 439 | 863 / 451 | 841 / 455 | 691 / 455 |
| 1.5 | 576 / 336 | 676 / 324 | 738 / 330 | 723 / 326 | 597 / 311 |
| 2 | 492 / 237 | 575 / 232 | 617 / 239 | 610 / 240 | 472 / 221 |

What it says:

- Letting the items compete is worth about 90 more right notes at the
  shipped bar. Resampling recordings gives a range of +41 to +158 for right
  minus bad, so it is outside chance.
- Order adds about 110 more on top (range +44 to +176). Together that is
  36% of the items right going to 46%, at the same number of bad notes.
- An agenda with one pair out of order loses about a fifth of the order
  gain. A fully shuffled agenda loses all of it and the gain from
  competing too, and lands where the shipped head is today. So a wrong
  order costs the improvement, and no more than that.
- The first reading of the 84-meeting scorecard ("order is worth more than
  the matching") was still wrong. That baseline leaned on knowing the
  meeting's length. The real gain is ten points, not thirty.

The scripts are `order.py` and `track.py`, beside `card.py`.

### The same estimate on Elg's own test sets

One fixed setting from the TCR runs, tried on the four sets the shipped head
was fitted on, so the shipped head has the home advantage here. A note is
right when it falls within six turns of a labelled turn. Right / bad notes:

| Set | What the items are | Shipped | Running estimate with order |
|---|---|---|---|
| Norwegian (8 meetings) | things to cover, a few turns each | 60 / 9 | 61 / 9 |
| Real (5 meetings) | questions and points, a few turns each | 24 / 5 | 26 / 4 |
| Topics (40 meetings) | agenda topics, long stretches | 22 / 40 | 37 / 47 |
| Items (40 meetings) | single statements, such as a decided price | 137 / 198 | 103 / 212 |

On TCR the right notes also stay timely: 662 of the shipped ones come
within three minutes of the topic starting, 826 of the estimate's.

So the estimate helps when the list is an agenda, one item at a time, and
changes little on the Norwegian and real meetings. It loses a quarter of
the right notes when the list is many small points that are settled in the
same stretch of talk, because it assumes the meeting is on one item at a
time. Letting either rule mark an item wins some of that back and costs
more bad notes everywhere. The scripts are `own.py` and `both.py`.

## Do several wordings per item help?

Not when the wordings are fixed phrasings. Run on 2026-12-18 on the 395
TCR meetings and on Elg's own four sets. Each item was also encoded as a
piece of talk, and inside phrases such as "Let's move on to ..." and "So,
about ..., what do we think?", in English and Norwegian. The closeness
input of the shipped head took the largest or the mean over the wordings,
and the bar was moved to give no more bad notes than today.

No combination was better across the sets. The best single one, the mean
over the item as a question and the two "move on to" phrases, gave 242
right against 234 on project meetings and 145 against 137 on the items
set, and 115 against 118 on councils, 72 against 81 on research meetings
and 59 against 60 on Norwegian. Those bars were picked on the same
meetings, so the variants had the advantage and still did not win.

[Dialpad's result](https://arxiv.org/abs/2609.00330) used wordings written
by a language model for each item, which say what people would say in the
middle of the topic. Elg has no language model to write them. An assistant
connected to Elg could write them before the meeting; that is untested and
would cost money to test. The script is `wordings.py`.

## Answers: the bar, the size of the folder, and the other model

Run on 2026-12-18 on answer sets 1 to 3: 358 things said, 164 of them a
known question in other words. Heads were fitted on two sets and scored on
the third. Set 4 stays sealed. Folders were cut to 5 questions, or filled
to 20 and 100 with questions from other folders.

Reading the code first: the shipped head already uses how far the best
match stands out from the runner-up. So item 4 above came down to whether
a comparison with a fixed background of unrelated questions adds anything.

| Folder | Closest question is the wanted one | Shipped: right / wrong of 164 | With background inputs |
|---|---|---|---|
| 5 questions | 91% | 68 / 4 | 72 / 8 |
| as written, 7 to 12 | 86% | 58 / 3 | 63 / 6 |
| 20 questions | 83% | 54 / 4 | 59 / 6 |
| 100 questions | 64% | 42 / 7 | 46 / 12 |

- The background inputs buy a few right answers and about as many wrong
  ones. A stricter bar gives the same trade. Not worth adding.
- The shipped rule gets more careful as the folder grows, and stays at a
  handful of wrong answers up to 20 questions. At 100 it answers fewer and
  errs more. Part of that is the test: the added questions come from other
  folders, and some of them ask the same thing ("What does it cost?").
- Fitting on a mix of folder sizes made the head more careful and no more
  right.

The agenda model (e5) for answers is clearly worse than the answer model
(mpnet), whatever the Scandinavian benchmark says about them in general:

| Folder | mpnet: closest is the wanted one | e5 |
|---|---|---|
| 5 questions | 91% | 76% |
| as written | 86% | 68% |
| 20 questions | 83% | 61% |
| 100 questions | 64% | 42% |

Elg keeps both models. The script is `answers.py`.

## Questions that lean on the turn before

Run on 2026-12-18. The labelled answer sets have no such questions and no
turn before, so this used 48 cases written for the test, over the same
folders: 26 questions that only make sense with the turn before ("The
frames in my flat are rotten." "Is that mine to pay or the
association's?"), 12 of the same kind with no known question, and 10 full
questions after a turn about a different known question. Cases written by
the person who also wrote the test are weak evidence; the direction is
what to take from it.

| For the 26 that lean | Right question first | Among the three listed |
|---|---|---|
| The said turn alone | 15 | 21 |
| Each turn on its own, best one (the answer list today) | 19 | 26 |
| The two turns joined into one | 24 | 26 |

- The answer list already reads the last turns, each on its own, and had
  the right question among its three every time.
- Joining the two turns puts the right one first more often. It did not
  disturb the 10 full questions, and listed something for 8 of the 12 with
  no known question, the same as today.
- The automatic answer almost never fires on these questions, joined or
  not (1 or 2 of 26), and joining the turns there would stop it firing on
  full questions (1 of 10 against 8). It should stay on the said turn
  alone.

So the one cheap change is to let the answer list also score the last two
turns joined. The script is `follow.py`.

## Could Elg highlight the item the meeting is on?

Not with today's matching. Measured on the same 395 meetings on
2026-12-18, turn by turn, over the time an agenda item was being discussed:

| Highlight rule | Right item | Wrong item | Nothing |
|---|---|---|---|
| Best item of the shipped score, when over the bar | 4% | 2% | 94% |
| Running estimate with order, tuned for marking | 10% | 5% | 86% |
| Running estimate with order, tuned to hold on | 15% | 8% | 77% |
| The last item marked stays lit | 35% | 51% | 14% |

The scores react to talk that sounds like the item's title, which is mostly
near the start of a topic. Ten minutes in, the talk rarely sounds like the
title, so a careful highlight goes dark and a sticky one sits on whatever
was marked last, which is wrong more often than right. City councils, with
real agendas, are no better: 22% right, 76% dark.

A highlight needs matching that recognises the middle of a topic, not only
its start. Several spoken-style wordings per item (item 3) is the first
thing to try for that, and this table is the test to rerun afterwards. The
script is `highlight.py`.

## Not worth trying

- **"Settled" or "decided".** Fine-tuned models reach about 40 F1 on real
  meetings for action items
  ([action item detection](https://arxiv.org/abs/2303.16763)), people agree
  with each other at kappa 0.36 to 0.47, and even ATLAS's "fully addressed"
  only means no question is left hanging. Elg marking "talked about" and
  nothing more is the right call.
- **Telling from the words alone that someone has finished speaking.** On
  real conversation, text-only detectors gave about ten false alarms per
  correct detection ([TurnTurk](https://arxiv.org/abs/2610.42010)), and
  adding text to sound made things worse
  ([Less can be more](https://arxiv.org/abs/2609.11066)).
- **Feeding the checker more context.** Three papers found it hurts or does
  nothing.
- **Sound features for the agenda**
  ([topic localization](https://arxiv.org/abs/2609.21844): nothing on real
  meetings), **a language model on every utterance** (ATLAS: 1.5 seconds
  each, and still only 48% of items found), **a live topic segmenter**, and
  **a bigger embedding model or a small reranker**
  ([benchmark](https://arxiv.org/abs/2603.11991)).

## What the first version got wrong

- **ATLAS.** It said the cascade saved 83% of calls "at the same accuracy".
  That holds for linking answers. For deciding a question went unanswered,
  the extra model did slightly worse than the small one alone (27 of 43
  against 34). And ATLAS finds 193 of 403 agenda items, fewer than Elg.
- **Cue phrases.** It suggested them as cheap evidence. Even a large model
  reading the whole meeting finds about half the topic changes, half of them
  wrong, on ordinary meetings; it does well only on councils
  ([CGS](https://arxiv.org/abs/2609.34425)). No measured cue list for
  meetings exists in what was read, and none for Norwegian.
- **Adding the answer text.** It said this "may fix the unrelated third
  entry". The gains in [the paper](https://arxiv.org/abs/1905.02851) came
  from a trained model paired with word matching, and the paper itself shows
  the answer text pulling in related wrong answers. Unproven for us.
- **Generating more wordings.** The [paper](https://arxiv.org/abs/2501.11301)
  cited for it has no evaluation. Where it was measured, filtering generated
  wordings mattered far more than their number
  ([Doc2Query--](https://arxiv.org/abs/2301.03266)).
- **Earlier meetings as context.** [OSynth](https://arxiv.org/abs/2610.29319)
  found that a system's own earlier summaries add almost nothing (owner
  accuracy 0.485 to 0.504). What helped was a list of names, the agenda and
  documents (0.690). "From last time" passes earlier action items with their
  quotes, not a summary, which is the form that fits.
- **FRAME.** Facts first, then the summary, was never compared with quoting
  afterwards, and it carries no quotes at all, so nothing in it can be
  checked the way Elg's points can.
- **SetFit.** Its gain comes from retraining the sentence model, which Elg
  does not do.

## Data we could test on

| Data | What it gives | Licence as stated |
|---|---|---|
| [TCR](https://arxiv.org/abs/2411.00038) | 1,506 meetings with agenda-style topics, councils and ordinary meetings; adds never-discussed items | CC BY-SA 4.0, code MIT |
| [QMSum](https://arxiv.org/abs/2104.05938) | 232 real meetings with topic spans | MIT; AMI and ICSI underneath are CC BY |
| [MeeQA](https://arxiv.org/abs/2305.08502) | 48,000 questions asked in meetings, answered or not | not stated |
| [Topic-to-timestamp](https://arxiv.org/abs/2606.20890) | 600 topic and start-time pairs on council meetings | not stated |
| [OSynth](https://arxiv.org/abs/2610.29319) | Meeting series with action items opened and closed; written by a model | not stated for the corpus |
| [TofuEval](https://arxiv.org/abs/2402.13249) | Sentences of meeting summaries marked right or wrong by people | not checked |

None of it is Norwegian. No paper was found on matching indirect speech
(not phrased as a question) to stored questions, in any language.

## Not read

Four older papers the readers wanted are not on alphaXiv: Jang et al. 2025
(the ATLAS feasibility study), Liu et al. 2025 (agenda-aware summarisation),
Galley et al. 2003 (cue phrases in meetings) and Mass et al. 2020 (FAQ
retrieval with generated questions).
