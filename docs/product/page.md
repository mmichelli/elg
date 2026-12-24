# The page the meeting fills in

You write what you want to find out. When it is said, one key puts it on the page,
with who said it and when.

## The job

*"When I leave a meeting, I want the answers I came for to be on my page, so that I
don't have to go through a transcript to find them."*

Every other app writes a page of its own, and you check it afterwards. Here the page is
yours from the first word, and what people said comes to it.

## Decided

1. **One key.** On a question or a label: a few things to pick from. On any other line:
   the last thing said. No new button, page, or setting. In a saved meeting the same key
   looks through all of it, and a line says how many of your questions are still open.
2. **Quotes, never a rewritten answer.** What stands on the page is what was said, word
   for word, with a way back to the transcript.
3. **Nothing by itself.** Elg offers and you pick. The numbers below say why: a list of
   three that is right six times in ten is a help; a page that fills itself in and is
   wrong four times in ten is not.
4. **On your own computer.** A connected AI may help later, only when asked, with the
   question and a few short parts of the talk.
5. **Nothing is removed** until its replacement is as good.

The rules are promises 21 and 22 in [Page.tla](../../spec/Page.tla).

## How often the answer is in the list

174 questions about 18 real meetings in English (ELITR-Bench), scored automatically and
strictly: the piece itself has to hold the answer. The first two
rows were measured with the program that Elg ships.

| Asked | Words only | Words, then a small model that sorts | The same, with the last thing said as one of the three |
|---|---|---|---|
| Right after it was said | | 66% | 96% |
| Two sentences later | | 64% | 63% |
| A few sentences after it was said | 56% | 63% | 59% |
| Long afterwards | 42% | 58% | |
| Norwegian, long afterwards (written text, not meetings) | 86% | 92% | |

So in a meeting the last thing said is always in the list: the key is for the moment you
hear the answer. It costs up to four in a hundred when you press it later. In a saved
meeting all three are the likeliest.

- The first of the three is right 43% of the time in the meeting, and 38% long afterwards.
- On a fast laptop sorting usually takes 1.0 s in the meeting (1.6 s at most), and 1.3 s
  long afterwards (4.3 s at most). It needs up to 600 MB of memory, and the model is let
  go of afterwards.
- The Norwegian row is older: since then the best eight are read a second time.
- The wait hardly grows with the meeting. For two hours of talk or so (600 pieces), with the model
  loaded first: about a second on four fast cores, under three on two slow ones, under five on one.
- Picking by meaning as well as by words found about 3% more long afterwards, for some
  seconds of work. Left out.
- Local models that write the answer themselves were right about half the times they
  spoke, and too slow for a meeting on most computers.

- A label gives less to go on than a question. With labels made from the same questions by
  rule (their content words), long afterwards: one word 22%, two words 39%, three words
  42%, against 58% for the question. In a meeting the last thing said is in the list too.

Not measured yet: Norwegian meetings, labels people wrote themselves, how often the last thing
said is the one people wanted, and a small laptop.

## What comes next

1. A connected AI marks the row it would pick, if it is right at least three times in
   four.
2. Later: pages to start from, questions that look in earlier meetings, and answers that
   come up by themselves, in grey, once they are right often enough.
