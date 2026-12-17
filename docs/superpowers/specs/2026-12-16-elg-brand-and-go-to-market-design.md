# Elg: brand and go-to-market design

Date: 2026-12-16
Status: draft, awaiting approval
Depends on: `2026-12-16-live-checklist-and-local-promises-design.md`. The live
checklist is the hero of launch step 1.

## Why

note-taker is a free app, made for fun, that has to feel trustworthy. It has
no revenue target. Success means real people using it every week and telling
others about it.

The market is crowded:
- Granola and the cloud tools are polished and paid.
- Yogurt, Anarlog, Meetily, Minutes, OpenWhispr and others are already free
  and local.

So the launch does not compete on "local" or "private". It leads with **jobs
that nobody else does well** and meets people at **the moment they need
them**. Privacy is supporting evidence, not the headline. The user explicitly
does not want "we make promises" marketing.

## Name and mascot

- **Name: Elg** (Norwegian for moose). It is short and easy to say in English
  and Norwegian. The user lives in Norway.
- **Mascot:** Elg, a young moose calf with navy over-ear headphones and a
  clipboard, drawn as a flat vector with soft shading. Concept art is on the
  canvas: https://claude.ai/artifact/BPc8MuYGgpKD6hWLzfW83L
- **Tagline:** "All ears. Nothing missed." / "Alle ører. Ingenting går tapt."
- **Assets so far:**
  - app icon
  - hero pose: Elg in a video call, ticking the agenda
  - "all done" pose
- **Assets to redo or make:**
  - a "listening" pose for the recording state (the current one reads as a
    headache)
  - an empty state for no meetings yet
  - a small mark for the menu bar or tray
  - a 1024 px icon set for each platform

## Colour scheme

Taken from the mascot. Every text pair passes 4.5:1.

| Token | Light | Dark |
|---|---|---|
| ground | `#F7F4EC` | `#1C1815` |
| side | `#EFE7D8` | `#221D19` |
| surface | `#FFFFFF` | `#2A241F` |
| ink | `#2B1E16` | `#F3EBDD` |
| muted | `#6B5646` | `#B5A493` |
| accent (headphone navy) | `#2E4A7D` | `#9DB8E8` |
| on-accent | `#FFFFFF` | `#14213A` |
| tick | `#2F63B0` | `#9DB8E8` |
| recording | `#B8392A` | `#F08A74` |
| heading brown | `#8A4F2E` | `#D9A27A` |

**Where the scheme applies:**
- **Mac and Windows:** the apps use Elg's accent (`AccentColor` on Mac;
  `SystemAccentColor` resources overridden on Windows).
- **Linux:** the app keeps following the libadwaita, Omarchy or system theme.
  Omarchy users choose their themes, and an app that ignores them looks out of
  place. Elg still shows on Linux through the icon and the mascot.
- **The design screens in `design/`, the website and all launch material** use
  the scheme.
- **Headings and display type:** Space Grotesk. **Body:** Inter.

## Positioning: jobs and entry points

Each entry point is a moment and a place where someone meets Elg, and the job
they hire it for then. The jobs come from `docs/competitors.md`.

| # | Entry point | Moment | Job | What Elg does |
|---|---|---|---|---|
| 1 | **An agenda** | "I have five things to cover." | Outcomes, being present | The agenda ticks itself off as you talk, each tick linked to when it was said. |
| 2 | **A Norwegian or mixed meeting** | "These tools are bad at Norwegian." | A trustworthy record | Norwegian-trained transcription, English and Norwegian in one meeting. |
| 3 | **Obsidian** | "I want my meetings in my vault." | Into my system | The meeting *is* a note in the vault. Search the vault mid-meeting. |
| – | **The same questions every time** | "Let me get back to you on that." | An answer while they are still asking | A folder of questions and answers in the vault. The answer comes up when the question is asked, and new ones are added after the meeting. |
| – | AI assistant (MCP) | "What did we decide with Anna?" | Recall | Supporting: mentioned in step 3. |
| – | A call starts | Zoom opens the mic | Zero friction | Supporting: shown in every demo. |
| – | A sensitive meeting | HR, legal, a client | Confidentiality | Supporting proof line: on your machine, no bot, no audio kept. |

**Messaging rule:** lead with the job, in the user's words. Show it, then give
one line of proof. No "we promise", no feature lists in headlines.

## Launch in three steps

Each step has one job, one demo and one community first. A step starts when
its feature works in a release build.

### Step 1: "Your agenda ticks itself off"

- **Requires:** the live checklist from the companion design.
- **Hero demo:** a 20–30 s screen recording of a real call (English). The
  agenda is typed or loaded from Obsidian, the boxes tick with timestamps as
  people talk, and it ends on Elg's "all done" pose. Exported as video and GIF.
- **Website:** one page. The hero is the demo, with the line
  *"Your agenda ticks itself off while you talk."* Then three short sections by
  job, with a download for each platform.
- **First community:**
  - Omarchy and Linux: the Omarchy GitHub discussions and Discord, and the AUR
    package
  - then Show HN
- **Message to that crowd:** a native Linux app (GTK, Arch package) that
  follows your Omarchy theme, and stays light while your call runs. The demo
  shows the keyboard shortcuts and, in a corner, a system monitor with flat
  CPU and memory. This is only shown once the resource budget in the product
  design is met and measured.

### Step 2: "Meetings in Norwegian, or both"

- **Requires:** the NB-Whisper fine-tune and mixed-language routing.
- **Demo:** the same as step 1, with a mixed Norwegian–English meeting and a
  Norwegian agenda ticking.
- **Website:** a Norwegian version of the page (`/no`), with the tagline in
  Norwegian.
- **Communities:**
  - Norwegian tech media and communities: kode24, Norwegian developer Slack and
    Discord groups, LinkedIn in Norwegian
  - A thank-you and a link to NbAiLab, whose model it builds on
- **Message:** made in Norway, understands how Norwegian workplaces actually
  talk.

### Step 3: "It's already in your vault"

- **Demo:** the saved meeting opening in Obsidian, then the lookup key pulling
  a vault note into the live notepad, then asking Claude (through
  `notetaker-mcp`) "what did we decide with Anna?".
- **Communities:**
  - the Obsidian forum (Share & showcase), r/ObsidianMD and the Obsidian
    Discord
  - MCP server directories and the Claude Code community, for the AI crowd
- **Message:** no sync plugin. The meeting is a Markdown note in your vault
  from the start.

## Channels and assets, by step

| Asset | Step 1 | Step 2 | Step 3 |
|---|---|---|---|
| Hero video and GIF | agenda ticking (EN) | mixed NO/EN | vault and MCP |
| Website | EN page | `/no` page | Obsidian section |
| Packaging | AUR, tarball, Mac DMG, Windows installer (exist) | same | same |
| Mascot | icon, hero, all done | the same, with Norwegian copy | Elg next to the Obsidian logo area (no use of Obsidian's mark) |
| Posts | Omarchy, Show HN | kode24, LinkedIn NO | Obsidian forum, Reddit, MCP lists |

## How we know it is working (for a fun project)

- Weekly active installs, counted without telemetry: GitHub release downloads
  and AUR votes, as a proxy.
- Issues and discussions opened by people outside the project.
- For each step: did the target community talk back (comments, stars in the
  week after the post)?
- Anti-goal: growth that needs telemetry, accounts or a mailing list. None of
  those are added for marketing.

## Approaches considered

| Question | Options | Chosen | Why |
|---|---|---|---|
| Framing | "makes promises, and checks them"; jobs and entry points | **jobs and entry points** | The user's preference. Several competitors already claim "local". |
| Lead entry point | agenda; Norwegian; Obsidian | **agenda, then Norwegian, then Obsidian** | The user's order. The agenda is the most original and the easiest to show. |
| Mascot | mole, parrot, crab, woodpecker, puffin, moose, tick | **moose (Elg)** | The user's pick. Norwegian, warm, "all ears". |
| App colours | Elg everywhere; system accent everywhere; Elg on Mac and Windows, Linux follows the theme | **Elg on Mac and Windows, Linux follows the theme** | Respects Omarchy users' themes and keeps the brand elsewhere. |

## Calls made (author's, can be overridden)

- The Linux Omarchy community comes before Show HN in step 1, because it is
  where the native Linux app has no real competitor.
- English first for the step 1 demo. Norwegian gets its own step.
- No telemetry for marketing metrics. Downloads and AUR votes stand in.
- Obsidian's logo is not used in our material; we name Obsidian in text only.

## Open, for the user

- Whether the repository, binaries and packages are renamed from
  `note-taker` and `notetaker-*` to `elg`. That affects AUR, paths and the
  MCP command.
- A domain for the website, and a quick check that "Elg" does not clash with
  an existing app in the same space.
