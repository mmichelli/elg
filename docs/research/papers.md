# Papers worth reading for Elg

Found on alphaXiv on 2026-12-18 and saved there in the folder "Elg". Each
entry says what the paper does and what Elg could take from it. None of this
is built; it is a reading list. I read the first four in full or nearly;
the rest are judged from their abstracts, so check before relying on a line.

## Knowing when the talk comes to an agenda item

This is Elg's weakest part: about two items of three noted on real meetings.

- [ATLAS: agenda tracking in streaming clinical dialogues](https://arxiv.org/abs/2612.16521).
  Keeps an agenda state up to date one utterance at a time, with each item
  unaddressed, addressed or fully addressed. A small entailment model takes
  the clear cases and only the uncertain band goes to a bigger model, which
  cut those calls by about 83% at the same accuracy. **For Elg:** the same
  three-way split, with the uncertain band going nowhere (stay quiet) or, for
  people who have set one up, to their own model. Its "fully addressed" is
  close to the "settled" idea Elg dropped; read how they derive it from
  recorded events before trying that again.
- [Topic-to-timestamp alignment by constrained evidence selection](https://arxiv.org/abs/2606.20890).
  Given a topic and a municipal meeting transcript, find when it was
  discussed. Letting the model pick among retrieved, timestamped chunks beats
  asking it for a time: Recall@5 went from 32% to 50%. **For Elg:** the same
  kind of meetings we test on, and an honest picture of how hard this is.
  The idea of choosing among candidates is what Elg already does; their
  retrieval mix (sparse and dense, fused) is worth trying for the after-meeting
  pass, where there is no hurry.
- [Zero-shot cue-grounded topic segmentation of spoken documents](https://arxiv.org/abs/2609.34425).
  First looks for phrases that say a new topic starts ("next", "moving on
  to"), and only falls back to meaning when there are too few. Holds up on
  noisy transcripts. **For Elg:** a cue such as "next item" just before a
  turn is cheap evidence that an item is starting, and could raise or lower
  the bar for marking it. Code is public.
- [Query-conditioned topic localization reusing speech representations](https://arxiv.org/abs/2609.21844).
  Finds the span of a transcript that a topic title is about, with a light
  model, and adds what the speech recogniser already computed. Clear gains on
  prepared speech, weak or mixed on spontaneous meetings. **For Elg:** mostly
  a warning that the audio adds little for real meetings.
- [CobSeg: coherence boundary modelling for dialogue topic segmentation](https://arxiv.org/abs/2605.30668)
  and [When F1 fails: granularity-aware evaluation](https://arxiv.org/abs/2512.17083).
  **For Elg:** the second one matters for how we measure. Agenda items come
  in different sizes, and a single score hides that.

## Answers from the Q&A folder

- [FAQ retrieval using query-question similarity and query-answer relevance](https://arxiv.org/abs/1905.02851).
  Scores a question against the stored question and against the stored
  answer, and combines the two. **For Elg:** the list behind Ctrl+Shift+A
  compares with the questions only; adding the answer text may fix the
  unrelated third entry.
- [Question-to-question retrieval](https://arxiv.org/abs/2501.11301).
  Writes several questions for each stored passage and matches against
  those. **For Elg:** Elg already lets a note carry several wordings; this is
  the case for generating more of them, once, when a note is added.
- [Faithful query resolution for conversational search](https://arxiv.org/abs/2610.15034).
  Rewriting a question with its context finds more but can add a need the
  person never expressed. **For Elg:** "and with you?" needs the turn before
  it; keep the rewrite minimal and search with both.

## Summaries that can be checked

- [FRAME: fact-based meeting summarization](https://arxiv.org/abs/2509.15901).
  Pulls out facts first, then writes the summary from them. **For Elg:** the
  same shape as `save_summary`'s quotes.
- [SAUCE: summary analysis using conversation entailment](https://arxiv.org/abs/2611.06812)
  and [VeriTrail](https://arxiv.org/abs/2505.21786).
  Check each claim of a summary against the conversation. **For Elg:** the
  quote check shows something was said, not that the point is a fair account
  of it. An entailment check between point and quote would close part of
  that gap, on the computer, with a small model.
- [Evaluation-as-search: grounding failures in meeting assistants](https://arxiv.org/abs/2608.20392).
  Looks for the kinds of question assistants get wrong: who committed to
  what, disagreement, items scattered through the meeting. **For Elg:** a
  list of cases to test an assistant's summary on.
- [OSynth: longitudinal, context-sensitive meeting understanding](https://arxiv.org/abs/2610.29319).
  From Otter.ai. Earlier meetings, calendar and documents make summaries
  better on names and entities. **For Elg:** evidence for "From last time"
  and for checking names against the vault, and 570 hours of synthetic
  meetings to test on if the licence allows.
- [Meeting action item detection with regularized context modelling](https://arxiv.org/abs/2303.16763).
  **For Elg:** the local picker of action items, if it is ever retrained.

## Small models on top of frozen ones

- [SetFit: efficient few-shot learning without prompts](https://arxiv.org/abs/2209.11055).
  **For Elg:** the standard for a small head on a frozen sentence model,
  which is what the checker is.
