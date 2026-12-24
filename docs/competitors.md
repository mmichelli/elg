# Elg and its competitors: features, jobs to be done, gaps

Reviewed 15 December 2026. Meetily, Anarlog, and Yogurt looked up again on 24 December, at their own pages.

**How far to trust this.** Competitor facts come from web search summaries dated late 2026. I could not open vendor pages directly (granola.ai and tldv.io are outside this session's allowed network), and many sources are competitor blogs. Prices conflict between sources and are marked "unverified" where they do. I found no primary Reddit threads, so the jobs lean on review sites, surveys and vendor pages. Nothing in the repository was edited.

### 1. Competitors

| Product | What it is | Praised for | Recurring complaints | Price | Privacy and platforms |
|---|---|---|---|---|---|
| **Granola** | Notepad that merges your typed notes with the transcript | No bot; notes that read like yours; agentic chat across meetings with citations; Recipes; pre-meeting briefs; People and Companies views; MCP to Claude/ChatGPT | "If you don't type, it does little"; no audio to re-listen; others can't see it recording; review time | Free (30-day history per recent reviews), Business $14, Enterprise from $35; one source mentions a "Pro" tier (unverified) | Cloud processing; no EU hosting found by one reviewer. Mac, Windows, iOS, Android, Apple Watch |
| **Asana AI Meetings** (Nov 2026) | Transcripts, summaries and suggested tasks inside Asana | Accepting a draft turns it into a task; feeds Asana's AI | Advanced plan only; metered (reported 5 per user per month); no independent accuracy reviews found | $24.99 per user per month | Cloud; calendar connection required |
| **Otter / Fireflies** | Bot recorders with searchable archives | Search, CRM sync, cheap entry tier | Bot joins uninvited; consent and biometric class actions; Otter cap changes | Otter about $8–17 Pro; Fireflies $10–18 | Cloud; web and mobile |
| **Fathom / tl;dv** | Bot recorders with video, sales-oriented | Fathom's free unlimited recording; clips | Visible bot; AI summaries capped on free | Fathom free+; tl;dv EUR 18–39 | Cloud |
| **Notion AI Meeting Notes** | Bot-free capture inside Notion | Notes land where the work is; accurate summaries | Needs $20 Business plan; shallow transcript tools | $20 per user per month | Cloud |
| **Jamie** | Bot-free, also for in-person meetings | Ease of use | No live transcript; inconsistent speaker labels; a wrong-language report; notes locked over the cap | About EUR 21–47 (unverified) | Cloud |
| **Krisp** | Noise cancelling plus a bot-free notetaker | Noise cancelling rated 5/5 | Notetaker mediocre (3.5/5); starts by itself; no folders | About $8–16 (unverified) | Cloud |
| **Meetily** | Open-source local notetaker (Whisper/Parakeet plus a local LLM) | Free, private, self-hosted | Diarization and auto-detect are Pro-only | Free; Pro about $10 per month | Local; Mac, Windows, and Linux installers. Its pages disagree on whether telling speakers apart costs extra |
| **Anarlog / Char** (was Hyprnote) | Open-source local Granola clone | Local-first, Granola-like notepad | Young | Free; hosted AI paid | Local; version 2.0 is a new native app, with Windows and Linux in beta. Notes are in a database, with export |
| **[Yogurt](https://github.com/FrigadeHQ/yogurt)** | Open-source local notetaker | Free, local, names speakers | ["Different meetings need different notes"](https://github.com/FrigadeHQ/yogurt/issues/249) | Free | Local; Mac, Windows, and Linux. It says it doesn't keep voices from one meeting to the next |
| **MacWhisper / Superwhisper** | Local transcription and dictation | One-time price, offline | Not real meeting tools; meeting recording is beta | About EUR 59–69 once; Superwhisper $8.49 per month | Local; Mac |
| **Obsidian plugins** | Meeting Copilot, Meeting Transcriber, Echostrata, Granola Sync | Notes land in the vault | Fiddly setup (uv, ffmpeg, Ollama); mostly Mac; Granola sync has broken before | Free | Local, do-it-yourself |

### 2. Jobs to be done

1. **Presence.** When I'm in a conversation, I want something else to capture it, so I can listen instead of typing. This is Granola's core pitch.
2. **Trustworthy record.** When I later doubt what was said, I want an accurate who-said-what record, so I can settle it. Complaints centre on lost nuance and having no audio to re-check.
3. **Outcomes.** When the meeting ends, I want the decisions and action items with owners, so nothing is dropped. Asana's whole product is this job.
4. **Shareable write-up.** When I owe others a recap, I want notes that are ready to send, so I don't spend 15 minutes rewriting. Reviewers cite 10–15 minutes saved per meeting; "review time is the real cost".
5. **Recall.** When I prepare for a person or topic, I want to ask across past meetings, so I walk in informed. Granola's chat, briefs and MCP serve this.
6. **Not being the creepy one (social).** When I record, I don't want a bot or a consent mess. About a third of users found they had been transcribed unknowingly; 42% guard their words.
7. **Confidentiality (emotional).** When the talk is sensitive, I want it to stay on my machine. Half of non-users cite privacy as the reason.
8. **Zero friction.** When a meeting starts, I want capture to just begin. Krisp users complain when this misfires.
9. **Into my system.** When notes are done, I want them where I already work. The number of Granola-to-Obsidian plugins is the evidence.

### 3. Scorecard

| Job | Elg | Granola | Best alternative | Evidence |
|---|---|---|---|---|
| 1 Presence | Adequate | Strong | Granola | Capture works, but with no generated notes the user still has to write the real ones |
| 2 Record | Adequate to strong | Adequate | Fathom (has audio) | Named, remembered voices and per-line language beat Granola's speaker handling; no audio to verify against, same as Granola. Accuracy not measured by me |
| 3 Outcomes | Weak | Strong | Asana | `tag()` in `crates/core/src/meeting.rs` is about 20 English phrases in a multilingual app; no owners or due dates |
| 4 Write-up | Weak | Strong | Granola | `crates/core/src/summarize.rs` quotes the most word-overlapping lines; it is honest but reads as excerpts, not notes |
| 5 Recall | Adequate | Strong | Granola | Vault keyword search, people filter and follow-up carry-over are good; no question answering, no pre-meeting brief |
| 6 Social | Strong | Strong | — | No bot; neither tool shows others it is recording |
| 7 Confidentiality | Strong, best in class | Weak | Meetily | Nothing leaves the machine and no audio is kept; the spec has a `NoEgress` invariant |
| 8 Friction | Weak | Strong | Granola | No calendar, no meeting detection; manual start and manual people entry |
| 9 Into my system | Strong | Adequate | — | Native Markdown into the vault with `[[person]]` links; Granola needs third-party sync |

**Since this review** (the table above is as reviewed, before the changes): job 4 now has notes written by a small model on the computer, English only, with the quoting summary as the instant fallback; job 3 gets action items as `- [ ]` tasks in those written notes, still without owners or dates as fields; job 8 has a calendar (.ics file or address, and the Mac's own calendar), a "Start notes?" offer when a call app takes the microphone, and a "Has the call ended?" offer. Gaps 1, 3 and 4 below are closed in a first version; 2 is partly closed; 5 is covered only by the automatic follow-up of the last meeting with the same title.

Blunt summary: Elg wins on privacy and Obsidian fit and loses on the two things people pay Granola for, which are finished notes and effortless start.

### 4. Gaps, ranked

1. **Notes that read as notes (job 4). Worth closing, large.** This is the biggest gap. The only route inside the constraints is a small local language model that rewrites only from the transcript and the user's notes. It conflicts with "no LLM" and adds a download. Decide explicitly: without it, the product is a transcript tool with a notepad, not a Granola equivalent. Meetily and Anarlog already do this locally.
2. **Multilingual decision and action tagging with owners (job 3). Worth closing, medium.** The planned classifier is the right step. Add the owner from the speaker label and write items as Obsidian tasks (`- [ ]`).
3. **Meeting detection and prompt (job 8). Worth closing, small to medium.** Detect a call app taking the microphone and offer "Start notes?". It is fully local. Avoid silent auto-start, which is Krisp's complaint.
4. **Local calendar for title and attendees (job 8). Worth closing, medium.** Read the OS calendar or an .ics file, with no cloud sign-in. It pre-fills the people row.
5. **Pre-meeting brief (job 5). Worth closing, small.** Follow-up carry-over is most of it already. Show the last decisions and open actions for these people automatically when a meeting starts.
6. **Ask across meetings (job 5). Defer, large.** It needs the same local model as item 1. Keyword lookup plus Obsidian's own search is an adequate stand-in.
7. **Consent helper (job 6). Worth closing, small.** A one-click "I'm taking notes with a local transcriber, nothing is recorded" line to paste in chat. It turns the lawsuits against Otter and Fireflies into a selling point.
8. **Out of scope by design, and say so in the pitch.** Saved audio, sharing links, team workspaces, CRM/Slack, mobile and the bot. "No audio, no cloud, no account, plain Markdown in your vault" is the pitch. Being local, on three systems, and knowing who spoke no longer sets Elg apart: Yogurt does all three, and Anarlog and Meetily are close. Remembering a voice from one meeting to the next still may.

### Sources

- Granola: [pricing (tl;dv)](https://tldv.io/blog/granola-pricing/), [review (tl;dv)](https://tldv.io/blog/granola-review/), [limitations-first review](https://medium.com/@trelvek/granola-review-2026-a-limitations-first-look-at-ai-meeting-notes-0bcd97d68bc4), [updates](https://granola.ai/updates), [why no bot](https://www.granola.ai/blog/why-granola-doesnt-use-a-bot), [Reddit summary (vendor blog)](https://www.remio.ai/post/reddit-users-are-turning-granola-into-the-new-meeting-attention-debate)
- Asana: [announcement](https://asana.com/id/inside-asana/introducing-ai-meetings-and-tables), [forum post](https://forum.asana.com/t/ai-meetings-is-here-what-s-said-becomes-what-s-done/1159154), [third-party guide](https://workmanagementhub.com/asana-ai-meetings-tables-2026/)
- Bot recorders and lawsuits: [lawsuit tracker](https://tooldirectory.ai/blog/ai-notetaker-lawsuits-2026), [UC Today on Otter](https://uctoday.com/otter-ai-on-trial-and-the-ai-notetaker-industry-with-it), [Otter pricing](https://prospeo.io/s/otterai-pricing-reviews-pros-and-cons)
- Notion: [product page](https://www.notion.com/product/ai-meeting-notes), [review](https://www.eesel.ai/blog/notion-ai-review)
- Jamie and Krisp: [Jamie review](https://www.bluedothq.com/blog/jamie-ai-review), [Jamie on G2](https://www.g2.com/products/jamie), [Krisp on G2](https://www.g2.com/products/krisp), [Krisp review](https://thebusinessdive.com/krisp-review)
- Local tools: [Meetily review](https://dev.to/andrew-ooo/meetily-review-2026-privacy-first-ai-meeting-assistant-29h3), [Meetily pricing](https://toolradar.com/tools/meetily/pricing), [Anarlog review](https://www.promptquorum.com/power-local-llm/anarlog-review), [Char install docs](https://char.com/docs/getting-started/installation), [MacWhisper review](https://sonix.ai/resources/macwhisper-review/), [Superwhisper meetings](https://superwhisper.com/meeting-transcription)
- Obsidian plugins: [Meeting Copilot](https://community.obsidian.md/plugins/meeting-copilot), [Meeting Transcriber](https://community.obsidian.md/plugins/meeting-transcriber), [Granola Sync](https://community.obsidian.md/plugins/granola-sync)
- Surveys: [Software Finder backfire report](https://softwarefinder.com/resources/ai-meeting-notes-backfire-report), [Fellow survey (vendor-funded)](https://fellow.ai/blog/ai-notetaker-statistics/), [Nylas survey](https://www.nylas.com/blog/state-of-meeting-recordings/)

