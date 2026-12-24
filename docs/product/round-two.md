# Round two: one plan

24 December 2026. The product manager and the designer each did a full round: research,
positioning, and the app in their hands. This page brings the two together. Their own
reports are longer; this is what follows from them.

Nobody outside has tried any of this yet. That is the main thing still unknown.

## Position

**The meeting notepad for people who write their own notes.** You write what you want to
find out; when you hear the answer, one key keeps it, in the speaker's words, under your
question, with who and when.

The agenda, Norwegian, Obsidian, and no bot in the call support that. They are no longer
the headline.

## What the research says, checked

| Claim | Checked against | Holds? |
|---|---|---|
| Word-for-word pieces are the hardest work for the note-taker, and the most trusted. Short summaries taught most; full automation taught least and was liked best. 30 students, ten-minute lectures. | The paper ([Chen and others, 2025](https://arxiv.org/abs/2509.03392)), sections 5.1 and 5.2.3 | Yes. Lectures, not meetings, and a constant stream, where Elg gives three lines on request. |
| Speak-Y marks the last 15 seconds with a key. A mark holds "its type and time, not text". | Its own page, 1 October 2026 | Yes. Nothing goes into your notes. Marks on Mac only. |
| Nootle highlights "the line that was just said" with a key. | Its pull request 218, merged 26 October 2026 | Yes. That it is Mac only is not stated there. |
| Granola transcribes Norwegian, and several languages in one meeting. | Its help page on languages | Yes, on Mac and Windows. Not on phones. It does not name Bokmål or Nynorsk. |

So: marking what was just said is no longer ours alone. Putting the words under your own
question, in your own note, is still found nowhere else. Mixed Norwegian and English is no
longer ours alone either.

## Where the two agree

- Release the key. It does one whole job on three systems.
- The riskiest assumption is that people write questions down at all. Test that before
  building more.
- Pages never run code. Fixed shapes that Elg draws.
- The connected assistant's pick of the three goes: whoever pressed the key has just heard
  the answer.
- "A page you liked is the template." No gallery, no template settings.

## Where they differ

| | Product manager | Designer | Taken here |
|---|---|---|---|
| A mark on a question by itself | No, not as "answered"; perhaps a test of "this came up", on paper | Yes, as "this came up", if it passes the test | Not in this release. Test on paper first. The owner decides. |
| On a question, the key | Keep the list of three; keep quotes short | The last thing said goes in at once, the others offered | Measure 50 real moments first. Right on the first press in 6 of 10, and the designer's way is built. |
| After the meeting | Not raised | Your page on top, Elg's write-up under "Also from the meeting" | Try on five real notes first. It changes what the guide describes, so the owner decides. |
| The tip in the corner | In the plan | Remove; show the key on the question line | The tip stays for now; the key on the line is tried next. |
| Ctrl+1 to 9 names a person | Not raised | Remove | Kept, and guarded: never just after a list. Removing it is the owner's call. |

The product manager also differs from the first report on the mark: asked aloud, a question
would light up at the asking, and a wrong mark can cost the answer, not just a glance.

## Done from this round

- The key works from the empty line under an open question.
- A pick finds its line after a slip of the keys on it.
- Rows show the whole key (Ctrl 1, ⌘1), and a number pressed just after the list has gone
  names nobody.
- Mac and Windows give the tip after a first question, small and in the corner.
- Windows: bullets and boxes sit on their lines on a scrolled page. Seen in pictures.

## Next, in order

1. **Before release, no decision needed:** quiet text and checkbox edges that are easy
   enough to see; the page that shifts on the first letter; "Who was that?" in Windows
   contrast themes.
2. **Release the key** as 0.5.0 with the sorting model in the download. Without it, "six
   in ten" is untrue. Both need the owner's yes.
3. **The notebook test.** Five people with weekly meetings: "Open the notes from your last
   three meetings. How many lines are a question, or a heading left empty?" Go on if three
   of five have such lines in two of three meetings.
4. **Three meetings of your own**, one in Norwegian, one on the small laptop. Count quotes
   kept, questions written, and times you missed what came next.
5. **The top of the site and the README** to the new position, with the release.
6. **Mark 50 real moments**, then decide one press against the list.
7. **Start one like this.** Before it ships, decide what becomes of the `Templates` folder
   that steers the write-up: two things called templates is one too many.

Not before the five people: any other new feature.

## Not tried

A real call, a whole meeting in Norwegian, VoiceOver and Narrator by ear, the small
laptop, Mac and Windows by hand.
