# Live checklist, better turns and languages, durable audio: design

Date: 2026-12-16
Status: approved 2026-12-16 (the user asked for the spec, plan and build to go ahead)

Revised after pulling `main` at `fedecf6`, which added an optional
transcription service, two MCP tools (start and stop a meeting) and a notes
writer on llama.cpp. Earlier revision: `0ae3a73`. The app now exists: a Rust core,
apps for Linux (GTK 4), Mac and Windows, a sherpa-onnx transcription engine,
written notes, a calendar and `notetaker-mcp`. This design changes that app
and its spec. It does not describe a new one.

## Why

Elg (the app's new name) is free, built for fun, and has to be trustworthy.
It is launched by jobs and entry points, not promises (see the brand and
go-to-market design). The first entry point is an agenda that ticks itself
off.

This design adds what nobody else has, a **live checklist that ticks itself
off**. It also tightens three places where the app falls short of what users
need or of its own spec:

- **Transcription models:** the user chose Cohere Transcribe 2.0 for the
  languages it covers, and a small NB-Whisper fine-tune for Norwegian. Mixed
  meetings must work.
- **Turns:** a turn ends when the speaker has finished, not after a fixed 20
  seconds.
- **Audio durability:** spec promise 7 and assumption A2 say captured audio is
  on disk, but the engine holds it only in memory until it is transcribed
  (`crates/engine/src/main.rs`, header comment).

## Goals

1. Markdown task lines in the notepad tick themselves when the meeting covers
   them. Each tick shows when it happened and links to what was said. Ticking
   and unticking by hand stays one click or key press. It works in every
   meeting language, Norwegian included.
2. Turn text is on screen about two seconds after the turn ends.
3. English, Norwegian and mixed English–Norwegian meetings are transcribed with
   the best available model for each turn.
4. A crash never loses captured audio. A power cut loses at most about the
   last second.

## Non-goals

- Words appearing while someone is still speaking.
- Changes to `notetaker-mcp`. It stays as built (see "MCP" below).
- NB-Whisper large.
- An LLM during the meeting. The checklist uses a small judge model only.

## Anti-goals

- A tick nobody can explain: every automatic tick cites the turn it came from.
- The checker overriding the user: a box the user has set or cleared is final.
- The checker moving the editor under the user's cursor or bringing back older
  text (spec promise 16).
- Text in an English turn ending up in Norwegian, or the other way round,
  because a short turn was guessed wrong.

## Decisions

### 1. Live checklist

- **Input:** any Markdown task line in the notepad (`- [ ] ask about the
  enterprise tier`), whether typed, loaded from a vault note, or brought in
  from the previous meeting or the calendar.
- **Step 1, shortlist:** a small multilingual embedding model (Norwegian must
  be covered, for example the multilingual-E5 family) encodes each open item,
  and each finished turn as it arrives. The top few items by cosine
  similarity, above a floor, go on to step 2.
- **Step 2, judge:** a small multilingual cross-encoder or NLI model (not an
  LLM) scores each (turn, item) pair: *does this turn settle this item?* Above
  the threshold, the box ticks. Turns like "We'll ask about that later" and
  "nei, ikke ennå" must score low.
- **The same judge replaces `tag()`** in `crates/core/src/meeting.rs`, which
  is about 20 English phrases, for each turn's kind (decision, action, open
  question, other). That makes kinds multilingual, and it is still one model
  that judges and never writes.
- **Where it runs:** in a helper process of its own, `notetaker-checker`,
  like the notes writer (A6: model runtimes stay out of the app). The engine
  cannot do it: it only takes audio in and has no way to hear about the
  agenda. The checker reads one JSON line per finished turn, with the turn's
  text and the open items' words, and answers with the items that turn
  settled and the turn's kind. It opens no network connection and writes no
  file. It works the same when the transcription service is on, because it
  only sees text.
- **The core decides, the model only judges.** The core picks which open
  items to send, finds each answered item by its words (line numbers move as
  the user types), and applies the tick under the rules below. Without the
  checker installed, nothing ticks and everything else works.
- **Auto tick:** the box is ticked and the line shows `✓ 12:40`, linked to
  that turn in the transcript file.
- **Manual:** clicking the box, or a key on the focused line, toggles it.
  Typing `[x]` or `[ ]` directly also counts. A box the user sets or clears is
  never changed by the checker again.
- **Promise 16 (notes stay put):** a tick is applied like the app's other
  additions. It waits until everything typed has been taken in, and it changes
  only the box character and the appended `✓ time`. It never moves the cursor
  and never puts back older text. If the user is typing on that very line, the
  tick waits until they leave it.
- **Saved format** (Obsidian Tasks style):
  - while recording: `- [x] ask about the enterprise tier ✓ 12:40`
  - saved: `- [x] ask about the enterprise tier ✓ [[<meeting> transcript#^t-1240|12:40]]`,
    and the transcript line ends with the block id `^t-1240` (minutes and
    seconds; `-2`, `-3` if two turns share a second)
  - manual: `- [x] ask about the enterprise tier`
- **Loaded notes are copies,** as now. The original vault note is never ticked.

### 2. Transcription models and mixed meetings

- **Main model:** `CohereLabs/cohere-transcribe-2.0`, **Nano (450M)**,
  replaces Parakeet v3. It covers 14 languages: en, de, fr, it, es, pt, el,
  nl, pl, vi, zh, ar, ja, ko.
- **Norwegian:** a smaller NB-Whisper fine-tune from NbAiLab, **medium** by
  default and **small** for slower machines, chosen by a per-turn speed test
  on a typical laptop. Use the verbatim variant if it exists at that size, so
  hesitations and false starts are kept and nothing is smoothed over.
- **Other languages:** the generic Whisper path stays as it is.
- **The transcription service** (added upstream) stays an alternative to all
  of the above. With it on, no speech model loads locally.
- **Routing:** this is the existing per-turn language check, limited to the
  languages listed in Settings:
  - **Cohere** for its 14 languages
  - **NB-Whisper** for `no`, `nb` and `nn`
  - **Whisper** for anything else
- **Short turns** (under about 1.5 s, such as "ja", "ok" or "mm") keep the
  channel's last language (`last_lang`) instead of being detected.
- **A turn that mixes languages** goes to the model for its dominant language.
  NB-Whisper copes with English loanwords inside Norwegian.
- **Downloads:** the models come through **Get the models** when a listed
  language needs them, as the second notes model does today. Each file is
  pinned by SHA-256.
- Engine models run through sherpa-onnx where it supports them, or through
  another Rust ONNX runtime. The `parakeet-rs` crate has Cohere support.

### 3. Turns

- **Per channel,** as now. The mic and the system audio each have their own
  voice detection.
- **End of turn:** Silero VAD reports silence (0.6 s, as now). Then
  **Smart Turn v3.2** (Pipecat, BSD-2, about 8 MB, roughly 12–65 ms on CPU)
  decides whether the speaker has finished or is only pausing. The turn is cut
  only when they have finished.
- **No fixed cap:** the VAD's `max_speech_duration` goes from 20 s to the
  model's own window. A long monologue waits for a real pause. Only its own
  channel waits.
- **A remote speaker change** inside the system channel ends a turn too. The
  existing voiceprint extractor marks the switch.
- **Order:** a turn enters the transcript when it ends, as the engine does
  today, so a short mic "mm-hm" can come before a long remote turn that
  started earlier.

### 4. Durable audio (bringing the code in line with A2)

- Each channel's audio is appended to a WAV file in the app's data folder as
  it is captured, and fsynced about once a second.
- A turn's audio range is marked transcribed once its segment is stored.
- On startup, an interrupted meeting's untranscribed audio is repaired (the
  WAV header is fixed) and transcribed before the meeting is saved.
- The WAV files are deleted when the meeting is saved (promise 10).
- The engine stays a process with no file access (A6). The core writes the
  audio and hands the engine its samples.

### 5. Resource budget: the app must stay light during a call

A meeting app runs next to a video call, on a laptop. If Elg makes the fan
spin, stutters the call or drains the battery, people will stop using it,
however good the notes are. So these are requirements, not targets:

- **While recording**, the defaults below are measured on a mid-range laptop
  (4 performance cores, 16 GB, no GPU):
  - all models together, in the engine and the core, use **at most about
    1.5 GB of memory**
  - average CPU stays **under about 1.5 cores**, with no sustained spikes that
    make the call stutter
  - the UI never drops frames while typing
- **Model sizes follow from the budget:**
  - Cohere Nano, int8 quantised
  - NB-Whisper **small** by default; medium is opt-in where a benchmark shows
    it keeps up. (This reverses the "medium default" call above.)
  - the embedding and judge models at the smallest size that is accurate
    enough
  - Smart Turn and Silero, which are tiny
- **Load only what the meeting needs.** NB-Whisper loads only if Norwegian is
  among the meeting languages. The generic Whisper loads only for other
  unlisted languages. No model is loaded twice.
- **Run models on finished turns only,** never continuously. Transcription,
  the checklist and kinds all run once per turn. The engine runs at a lower
  CPU priority than the call (`nice`, or a background QoS class on Mac and
  Windows).
- **The notes writer stays after the meeting,** as it is today. It runs only
  after saving, in its own process, and exits when done. If a call is in
  progress (the microphone is in use by another app), it waits.
- **Idle means idle.** With no meeting open, the engine is not running and the
  app uses close to no CPU.
- **On Mac (Apple Silicon), use the chip.** The user wants the Mac version to
  be the best one. Models run through Core ML on the Neural Engine and GPU,
  not the CPU. That is both faster and lighter, so the Mac gets the better
  models within the same "smooth during a call" rule:
  - **Transcription:** Cohere Transcribe 2.0 through FluidAudio's Core ML
    build (Biscotti ships Cohere Nano this way). The 2B model can be
    offered once a test shows it keeps up within budget.
  - **Norwegian:** NB-Whisper **medium** through WhisperKit (Core ML), as the
    Mac default.
  - **Speakers, voice activity, Smart Turn, embeddings and the judge:** Core ML
    conversions, or FluidAudio's diarization, on the Neural Engine.
  - **Written notes:** llama.cpp with Metal on the GPU, after the meeting,
    as upstream now does.
  - **On Mac the budget is energy, not cores:** Activity Monitor's Energy
    Impact stays "low" during a meeting, and fans stay off on a MacBook Air.
  - **Same rules as elsewhere:** a separate helper process (a Swift engine
    speaking the same `EngineEvent` JSON lines, so the core and spec are
    unchanged), and models run once per finished turn.
- **Measured, not assumed.** A benchmark script records CPU, memory and turn
  latency over a recorded 30-minute meeting on each platform. It runs before
  each release, and a release that breaks the budget is not shipped.

**Measured on 25 December 2026**, on Linux, with the engine and the checker that
0.5.0 has (`docs/research/speech.md`). What all models together typically hold:

| The meeting | Memory |
|---|---|
| In Norwegian, or in English | 0.9 to 1.1 GB |
| In one of them, set to both | 1.2 to 1.3 GB |
| Back and forth between the two | 1.8 GB |

Somebody who keeps a folder of questions and answers has 0.1 GB on top, for a second
model that knows a question from the talk around it.

So the budget holds for a meeting in one language, with that folder and without. It does not
for one that goes back and forth between two, because that one needs a model for each.
Either could be let go at every change of language, and the next line would then wait
for it to be read from the disk again. Elg keeps both, and lets go of the one that has
not been needed for ten minutes. 0.4.7 was further over: its engine alone held 1.8 GB in such a meeting,
where it holds 1.6 GB now. The requirement stands as it was written, and whether a
release may go out with this one over it is the owner's to say.

### 6. MCP

`notetaker-mcp` stays as built, now 11 tools with `start_meeting` and
`stop_meeting`, by the user's decision.

**Known risk, recorded and not changed:** an assistant reads transcripts.
Words spoken in a meeting could therefore steer it into calling `write_notes`
or `change_settings` in a way that sends a meeting to a provider the user has
already set up, or switches speech to a transcription service already set up. The spec does not model the MCP. This is listed under "NOT
MODELLED" so the limits of the checks are stated.

## Spec changes (`spec/MeetingNotes.tla`)

1. **Promise 6** becomes "only the user changes the *words* of notepad
   lines. The checker may only tick an open box, citing a segment, and never
   a box the user has set or cleared."
   - Add `box` and `tick` fields to `Typed`, an app action
     `AutoTick(i, j)` and a user action `ToggleBox(i)` (the editor's version
     is `EdToggle(i)`, which goes through `inflight` like typing).
   - Add the properties `TickGrounded` (an action property: the segment exists
     and matches when ticking), `UserTickWins` and `CheckerTouchesOnlyBox`.
   - `NotesAreUsers` and `TypedStays` are narrowed to the words. Check that
     `AutoTick` respects promise 16 like the other additions.
2. **Kinds** now come from the judge model. This changes nothing in the spec,
   because `Kinds` is already abstract.
3. **A2** names the mechanism: per-channel WAVs, fsynced about once a second,
   with startup repair. A power cut may lose that last second.
   **A5** adds the target: about two seconds from the end of a turn to its text.
4. **NOT MODELLED** gains `notetaker-mcp` and the risk recorded above.
5. **New mutants:**
   - the checker ticks a box the user cleared
   - an auto tick cites no segment
   - the checker rewrites a line's words
   - a tick lands while unread typing is in flight
6. **Housekeeping:** remove the committed TLC trace files
   `spec/MeetingNotes_TTrace_1797401296.{tla,bin}`.

## Design screen updates

- The meeting screen: checklist lines with auto ticks (`✓ 12:40`), and a
  keyboard hint on the box.
- The saved meeting: ticks linking into the transcript file.
- Settings: languages with the model each one uses, and a download size per
  model.

## Approaches considered

| Question | Options | Chosen | Why |
|---|---|---|---|
| Checker | similarity only; similarity, then a judge; small LLM | **similarity, then a judge** | Similarity alone ticks on a mere mention. A small LLM is slow and generative. |
| Who ticks | model ticks; model suggests | **model ticks**, user can untick | Suggestions go unconfirmed during a busy meeting. |
| Norwegian | generic Whisper; NB-Whisper large; smaller NB-Whisper fine-tune | **smaller fine-tune** | It is trained on Norwegian, and large is too slow on a CPU. |
| Long turns | 20 s cap; wait for a pause | **wait** | More context gives better text. |
| MCP | as built; close egress paths; read-only | **as built** | The user's decision. The risk is recorded. |

## Calls made (author's, can be overridden)

- **Parakeet is dropped** when Cohere becomes the main model, to keep one main
  model and a smaller download. Languages only Parakeet covered (Danish,
  Swedish, Finnish, Czech and others) go to Whisper. The alternative is to
  keep Parakeet as a third model for them.
- **The checklist runs in its own helper process,** not the engine (see
  "Where it runs").
- **A tick is found by the item's words,** not its line number.
- **Editing a ticked line keeps the tick,** and typing `[x]` or `[ ]` counts
  as the user's own.
- **Items added mid-meeting** are scored against every turn so far, using
  embeddings cached and rebuilt from the transcript after a crash.
- **A dropped line** stays struck out in the transcript file (as now), so a
  tick that cites it still links.

## Left to the builder

- The exact embedding and judge models and their thresholds, measured on
  recorded English, Norwegian and mixed meetings. Whether to fine-tune the
  judge.
- The runtime for Cohere Nano and NB-Whisper on Linux, Mac and Windows, and
  the sherpa-onnx conversion of NB-Whisper (a spike).
- Smart Turn's behaviour on meeting audio. It was trained on turns spoken to
  voice assistants, so verify it on real meetings.
- The Mac engine: which models FluidAudio and WhisperKit already convert
  (Cohere Nano, NB-Whisper medium), and converting the rest to Core ML.
  Whether Windows gets DirectML for the GPU and NPU later.
- Whether NB-Whisper medium fits within the resource budget on typical
  machines, which would make it a safe opt-in. Small is the default.
- The exact budget numbers once measured. The ones above are starting
  requirements and may be tightened, not loosened, without the user's say.
