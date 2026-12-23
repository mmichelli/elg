# The plan

22 December 2026, changed on 23 December. Why: [what people say](research.md), and [the jobs](jobs.md).

**For** people who lead or sit in small meetings, often in Norwegian and English at once,
who keep their own notes as files and will not have a bot in the call.
**Not for** sales teams, whole companies, people who want a recording, phones, or anybody
who wants to skip the meeting and read about it.

**The promise:** *You talk. What you agreed is in your own notes, right, and nobody else's.*

**Where we are.** Elg does more than most rivals, and nobody outside has used it: no stars,
no issues, a handful of downloads. The scarce thing is no longer features. It is people.

## Three bets, in order

**1. The names are right.** (0.5, built on this branch)
- *Why now:* it is the complaint most people could point to, it is worst outside English,
  and Elg had no answer. A wrong name spoils the transcript, the summary, and the links.
- *Smallest version:* correct a word once. It is right in that meeting and in later ones.
- *It worked if* people have a few words under "What Elg remembers", and stop writing about names.

**2. Then do this.** (next, before the ten: decided by the owner on 23 December 2026)
- *The job:* when a meeting's notes are ready, do what I always do with them, so I don't have to.
- *Why:* eleven people elsewhere ask for it, and one who has it says "Saying that I use it
  constantly would be an understatement". Nearly all are developers.
- *What it must get right:* it runs when the notes are finished, not when the call ends. It
  says when it last ran and how it went: a rival's hook failed in silence for weeks. It is off
  until you write it, and an assistant can never set it.
- *It worked if* somebody shows us a script we hadn't thought of.
- It is being designed apart from this plan.

**3. Ten people who aren't you.** (January, after that and before anything else)
- *Why now:* the agenda is our own idea. Nobody asked for it, so only use can show whether
  it is a good one. Every further feature is a guess until then.
- *Smallest version:* release what waits on main. Ask ten people, five of them
  Norwegian, to hold three meetings with it. Sit beside two of them. Fix what stops them.
- *It worked if* five hold a third meeting without being reminded. Ask them; Elg counts nothing.

## This round: from the website to a third meeting

| What | The job | Somebody would notice |
|---|---|---|
| Elg asks what you speak before the download | Be heard in my own language | The first Norwegian meeting reads as Norwegian |
| A meeting is found once, and opens in Elg | Find what we decided | A word or a name is enough |
| A meeting that failed says what to check | Not lose the next one too | They change the microphone, not the app |

**Decided against, this round:** a list of all languages on the first page (three buttons do);
starting to listen by itself; a warning sooner than two minutes, since people are often quiet
while they wait for each other; search by meaning; answers from all meetings at once, which an
assistant connected to Elg does already.

## What we will not do

Join calls. Keep audio. Tick anything for you. Guess at a name. Chat with your meetings
inside Elg, when an assistant does that better. Phones, teams, sharing, or accounts.

## The cuts

**Made on this branch**, each easy to undo:

| Cut | What it cost | Who misses it |
|---|---|---|
| The box about questions above the notes, for those without a folder of answers | It pushed the decisions down the page | Nobody; it is under Actions |
| "Cancel echo" and "Remove background noise" in Settings | Two questions nobody can answer. By our own tests, the second helps nobody | A tinkerer; both are still in `elg config` |
| Settings: nine groups are seven, and languages come first | The setting that matters most was half hidden | Nobody |
| Mac and Windows: four buttons in the bar are one, Actions, as on Linux | A row of seven buttons to read each time | Somebody used to Download being there |
| The guide: 7,500 words are 4,500, and a meeting comes first | Nobody reads four tables of Emacs keys to find Start | Nobody; three pages of their own |

**Proposed**, and yours to decide:

| Cut | What it costs to keep | Who would miss it |
|---|---|---|
| **Vim and Emacs keys in the notes** (keep Standard and VS Code) | A good part of a 926-line file, and three apps to try each change in, for a page where people jot | A few Linux people, and maybe you. Ask the ten first |
| **The look by numbers** (line height, scale, column): keep text size, typeface, and colour | A promise to bring all nine to Mac and Windows | Very few |
| **The + on each meeting at home**: Follow-up on the meeting does it | A button that has to be explained, on every row | Whoever follows two meetings at once |
| **Noise removal, all of it** | Code that our tests say makes nothing better | Nobody we know of |
| **"How it works" on the website**, into the Guide | Two pages with one story, in two languages | Nobody |
| **Languages of your own for the interface**: leave as it is, and stop telling of it | Texts nobody checks | Nobody yet |

## Yours to decide

1. **Once "Then do this" is out, stop building and find the ten?** I say yes. It is the hardest
   advice here, and the most important.
2. **Do Vim and Emacs keys go?** I say yes, unless you use them yourself.
