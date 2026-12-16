# Live checklist, foundation: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Markdown task lines in the notepad can be ticked by a checker
helper, citing the turn that settled them. The user's own ticks are final.
Ticks never land under the user's cursor or race typing, and saved ticks
link into the transcript.

**Architecture:** The rules live in the Rust core. `checklist.rs` holds pure
Markdown functions; `Store` holds who-touched-what and the waiting ticks; and
`checker.rs` talks JSON lines to a helper process, `notetaker-checker`. The
service (Mac and Windows) and the GTK app ask the checker after every
finished turn and apply the verdicts through `Store`. The TLA+ spec gains the
boxes first, so the rules are checked before they are coded.

**Tech Stack:** Rust (core, service, GTK 4), TLA+ and TLC, Swift (Mac),
C# and WinUI 3 (Windows).

**Spec:** `docs/superpowers/specs/2026-12-16-live-checklist-and-local-promises-design.md`, section 1 and "Spec changes".

**Not in this plan (each gets its own plan):**
- **Plan 2:** `notetaker-checker` itself, with the embedding shortlist, the
  judge, an English/Norwegian/mixed test set and thresholds. It also covers
  scoring items added mid-meeting against past turns.
- **Plan 3:** Cohere Nano, NB-Whisper small and routing.
- **Plan 4:** Smart Turn and turn cutting.
- **Plan 5:** durable audio.
- **Plan 6:** the resource benchmark and budget gate.
- **Plan 7:** the Mac Core ML engine.

Until Plan 2 lands, no checker is installed and nothing ticks by itself. Manual
ticking, and everything else, works.

## Global Constraints

- The checker only judges. The core decides what is sent and what is applied
  (design, "The core decides, the model only judges").
- A box the user has set or cleared is never changed by the checker again.
- An automatic tick changes only the box character and appends ` ✓ mm:ss`.
  It never moves the cursor and never lands on the line the cursor is on.
- An item is found by its words, never by a stored line number.
- Saved format: `- [x] words ✓ [[<stem> transcript#^t-MMSS|MM:SS]]`. The cited
  transcript line ends with ` ^t-MMSS`, and with `-2`, `-3` for further turns
  in the same second.
- No checker installed: no error and no ticks. Kinds come from `tag()` as
  now.
- No Claude or AI attribution in commits, comments or docs (user rule).
- `spec/check.sh` and `spec/mutants.py` must pass before the spec task is
  done.

## Review Focus

1. **The user edits the words of an auto-ticked line.** The tick stays (text
   ` ✓ 12:40`), but its link is not made at save. Test it in Task 3.
2. **Two identical open items** (`- [ ] pricing` twice). One verdict ticks
   only the first open one. Test it in Task 2.
3. **The user unticks an auto tick and deletes ` ✓ 12:40`.** That box becomes
   the user's, and the same item is never ticked again. Test it in Task 3.
4. **A verdict arrives after the meeting was saved** or a new one started. It
   is ignored, with no error and no tick in the new meeting. Test it in
   Task 3.
5. **The checker dies or prints garbage.** The meeting carries on, and the
   next ask restarts nothing and errors nothing. Test it in Task 4.

---

### Task 1: The spec learns about boxes

**Files:**
- Modify: `spec/MeetingNotes.tla` (header promises 6 and 16, A2, A5, NOT
  MODELLED; `Typed`, the places that build lines (lines 230, 285, 293, 333,
  426), new actions, `Next`, properties)
- Create: `spec/Checklist.cfg`
- Modify: `spec/check.sh` (add `Checklist` to the loop), `spec/mutants.py`
  (4 mutants)
- Delete: `spec/MeetingNotes_TTrace_1797401296.tla`, `.bin`

**Interfaces:**
- Produces: the `Typed` fields `box \in {"none","open","done"}` and
  `tick \in {ByUser} \cup 0..MaxChunks`, with `ByUser == -1`. Here `0` means
  "never touched" and `j > 0` means "ticked by the app, citing segment `j`".
  Also `Box == IF On("checklist") THEN "open" ELSE "none"`, which every place
  that builds a line uses, and `Words(n)`, the lines without `box` and `tick`.

- [ ] **Step 1:** Write `Checklist.cfg`, a copy of `Editor.cfg` with these
  changes:
  - `Features = {"editor", "checklist", "crash"}`, `MaxChunks = 2`
  - the new properties `TickGrounded`, `UserTickWins`,
    `CheckerTouchesOnlyBox` and `TicksKept` added to PROPERTIES
- [ ] **Step 2:** Add those four properties to the spec, as stubs equal to
  `TRUE`. Then write the four mutants into `mutants.py`, each with the
  property it must trip:
  - "checker ticks a box the user cleared": drop the `tick = 0` guard. Must
    trip `UserTickWins`.
  - "auto tick cites no segment": cite `Len(transcript) + 1`. Must trip
    `TickGrounded` or `TypeOK`.
  - "checker rewrites a line's words": also set `topic`. Must trip
    `CheckerTouchesOnlyBox` or `NotesAreUsers`.
  - "a tick lands while typing is in flight": drop the `inflight = <<>>`
    guard. Must trip `TicksKept`.
- [ ] **Step 3:** Run `./mutants.py JAR tick box words flight`. Expected: all
  four are `SURVIVED` or `BROKEN` (the actions do not exist yet).
- [ ] **Step 4:** Implement the actions:
  - `AutoTick(i, j)`. It needs `On("checklist")`, `phase # "idle"`,
    `inflight = <<>>`, `notes[i].box = "open"`, `notes[i].tick = 0`, `j` in
    `1..Len(transcript)`, and `transcript[j].topic = notes[i].topic` (the
    judge's verdict, abstracted). It sets `box` to `"done"` and `tick` to `j`.
  - `ToggleBox(i)`, when `~On("editor")`, and `EdToggle(i)`, when
    `On("editor")`. `EdToggle` follows `EdType`'s guards and goes through
    `inflight`. Each flips `open` and `done` and sets `tick` to `ByUser`.

  Then implement the properties:
  - `TickGrounded`: a tick that appears or changes cites an existing segment
    on the same topic.
  - `UserTickWins`: the box of a line with `tick = ByUser` changes only by
    `ToggleBox`, `EdToggle` or `Deliver`.
  - `CheckerTouchesOnlyBox`: `AutoTick` keeps `Words(notes)`, `editor` and
    `inflight` unchanged.
  - `TicksKept`: an app tick (`tick > 0`) on a line that still exists stays
    the same, or becomes `ByUser`.

  Narrow `NotesAreUsers`, `DeliverOnlyAdds` and `TypedStays` to `Words(...)`,
  and add `EdToggles` to `EditorIsUsers`.
- [ ] **Step 5:** Update the header:
  - promise 6: only the user changes the words; the checker may tick an
    untouched open box, citing a segment
  - promise 16: a tick waits for typing to be taken in
  - A2: per-channel WAVs, fsynced about once a second, repaired at startup
  - A5: about two seconds from a turn's end to its text
  - NOT MODELLED: `notetaker-mcp` (11 tools) and the transcript-steering
    risk; the cursor line rule
- [ ] **Step 6:** Run `./check.sh JAR`. Expected: every config, `Checklist`
  included, says "No error has been found". Then run `./mutants.py JAR`.
  Expected: "all mutants caught".
- [ ] **Step 7:** Delete the TTrace files and commit:
  "Spec: checklist boxes the checker may tick, never the user's".

### Task 2: Checklist Markdown functions

**Files:**
- Create: `crates/core/src/checklist.rs` (and declare it in
  `crates/core/src/lib.rs`)

**Interfaces:**
- Produces:
  - `pub struct Item { pub line: usize, pub words: String, pub done: bool }`
  - `pub fn items(notes: &str) -> Vec<Item>`. A task line is
    `[indent](-|*|+|N.) [ ]|[x]|[X] words`. `words` is trimmed, without a
    trailing ` ✓ MM:SS` or ` ✓ [[...]]`.
  - `pub fn user_changes(before: &str, after: &str) -> Vec<String>`. It
    returns the words of items whose `done` differs from the first item with
    the same words in `before`, and of items new in `after` that are done.
  - `pub fn tick(notes: &str, words: &str, at: &str) -> Option<(usize, String)>`.
    It finds the first open item with `words`, and returns its line index and
    the new full notes, with `[ ]`→`[x]` and ` ✓ {at}` appended.
  - `pub fn link_ticks(notes: &str, links: &BTreeMap<String, String>) -> String`.
    On done items with a plain ` ✓ MM:SS` suffix whose words are in `links`,
    it replaces the suffix with ` ✓ {link}`.

- [ ] **Step 1:** Write the failing tests:
  - `finds_task_lines_in_every_list_style`: dashes, stars, `1.`, indented,
    `[X]`. Plain bullets and `[ ]` inside text are not items.
  - `words_leave_out_the_tick_time_and_link`
  - `ticking_changes_only_the_box_and_adds_the_time`: every other line is
    byte-identical, and CRLF and a missing final newline are kept.
  - `ticking_takes_the_first_open_one_of_two_alike` (Review Focus 2)
  - `a_done_or_missing_item_is_not_ticked`: returns `None`.
  - `a_changed_box_is_the_users`: covers flipped either way, typed new as
    `[x]`, and words edited without changing the box (not the user's box).
  - `saved_ticks_link_to_the_transcript`
- [ ] **Step 2:** Run `cargo test -p notetaker-core checklist`. Expected: it
  fails to compile (no module).
- [ ] **Step 3:** Implement the functions in `checklist.rs` with string
  parsing (no new dependency).
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5:** Commit: "Checklist lines: find, tick and link them".

### Task 3: The store applies verdicts

**Files:**
- Modify: `crates/core/src/meeting.rs`

**Interfaces:**
- Consumes: Task 2's functions, and `checker::Verdict` from Task 4. Write
  Task 4's `Verdict` struct first if you work in order.
- Produces:
  - `Meeting` gains `#[serde(default)]` fields:
    - `user_boxes: Vec<String>`
    - `ticks: BTreeMap<String, usize>` (words to the cited segment)
    - `waiting: Vec<(String, usize)>`
  - `Store` gains `editing_line: Option<usize>` (not persisted).
  - `pub struct Ticked { pub line: usize, pub text: String }`, the new text of
    one notepad line, so an app can patch just that line.
  - `Store::open_items(&self) -> Vec<String>`: open items that are not in
    `user_boxes`, deduplicated.
  - `Store::checked(&mut self, seg: usize, asked: &[String], v: &Verdict) -> Result<Vec<Ticked>>`.
    It sets `segments[seg].kind` if `v.kind` is `Some`. For each settled
    index it either ticks now (the item is not on `editing_line`) or pushes
    to `waiting`.
  - `Store::set_editing_line(&mut self, line: Option<usize>) -> Result<Vec<Ticked>>`.
    It applies the waiting ticks that are no longer under the cursor.
  - `set_notes` adds `checklist::user_changes(old, new)` to `user_boxes`, and
    drops those words from `waiting` and `ticks`.
  - `save` links ticks and anchors the cited transcript lines.

- [ ] **Step 1:** Write the failing tests in `meeting.rs` `tests`:
  - `a_verdict_ticks_the_item_and_cites_the_turn`: the notes line reads
    `- [x] pricing ✓ 00:01`.
  - `the_checker_never_touches_a_box_the_user_set_or_cleared`: the user
    unticks, deleting ` ✓ 00:01` (Review Focus 3). A later verdict for the
    same words changes nothing.
  - `a_tick_waits_while_the_cursor_is_on_its_line`: `checked` returns empty
    and the notes are unchanged. `set_editing_line(Some(other))` returns the
    `Ticked`.
  - `a_verdict_sets_the_turns_kind`
  - `a_late_verdict_is_ignored`: save, start a new meeting, then `checked`
    with a stale seg. Expect `Ok(vec![])` and unchanged notes (Review
    Focus 4).
  - `saving_links_each_tick_to_its_line_in_the_transcript`: the note has
    `✓ [[<stem> transcript#^t-0001|00:01]]` and the transcript line ends
    ` ^t-0001`. Two turns in the same second give `^t-0001-2`.
  - `an_edited_ticked_line_keeps_its_tick_without_a_link` (Review Focus 1)
- [ ] **Step 2:** Run `cargo test -p notetaker-core meeting`. Expected: the
  new tests fail.
- [ ] **Step 3:** Implement as in Interfaces.
  - A verdict counts only if `seg < segments.len()` and the meeting is open.
  - The tick time is `clock(segments[seg].at)`.
  - `render_transcript` appends ` ^{anchor}` to cited lines.
  - `render` runs `link_ticks` on the notes.
- [ ] **Step 4:** Run `cargo test -p notetaker-core`. Expected: all pass,
  including the 18 existing tests.
- [ ] **Step 5:** Commit: "Store: apply the checker's verdicts, keep the user's boxes".

### Task 4: The checker protocol

**Files:**
- Create: `crates/core/src/checker.rs` (declared in `lib.rs`, with
  `Verdict` re-exported)

**Interfaces:**
- Produces:
  - Request line: `{"id": u64, "turn": str, "lang": str, "items": [str]}`
  - Reply line: `{"id": u64, "settled": [usize], "kind": "decision"|"action"|"question"|"other"|null}`
  - `#[derive(Deserialize)] pub struct Verdict { pub settled: Vec<usize>, #[serde(default)] pub kind: Option<Kind> }`
  - `pub struct Asked { pub seg: usize, pub items: Vec<String> }`
  - `pub struct Checker` with these methods:
    - `pub fn start(cmd: std::process::Command, done: impl Fn(Asked, Verdict) + Send + 'static) -> io::Result<Checker>`
    - `pub fn ask(&mut self, seg: usize, turn: &str, lang: &str, items: Vec<String>)`, which never
      blocks on the reply and drops the ask silently if the process is gone
  - `pub fn find() -> Option<std::process::Command>`: `notetaker-checker`
    beside the current executable, as `writer.rs:196` does.

- [ ] **Step 1:** Write the failing tests, unix only. Each one starts the
  fake checker with `sh -c` and a `while read` loop:
  - `a_reply_comes_back_with_its_question`: the fake answers settled `[0]`
    for ids it echoes back with `sed`. Check that `done` gets the right
    `Asked`.
  - `garbage_and_a_dead_checker_are_ignored`: the fake prints `nonsense`,
    then exits. Two `ask`s return, and `done` is never called (Review
    Focus 5).
- [ ] **Step 2:** Run `cargo test -p notetaker-core checker`. Expected: it
  fails to compile.
- [ ] **Step 3:** Implement it with a reader thread and
  `Arc<Mutex<HashMap<u64, Asked>>>`. Write to stdin with errors ignored.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5:** Commit: "Talk to a checklist checker helper over JSON lines".

### Task 5: Mac and Windows path: the service

**Files:**
- Modify: `crates/service/src/main.rs`

**Interfaces:**
- Consumes: `Checker`, `Store::checked`, `Store::set_editing_line`,
  `Store::open_items`.
- Produces, for the apps:
  - `set_notes` accepts an optional `"line": usize|null` (the cursor line)
  - a tick bumps `notes_rev`, so the apps adopt it the way they adopt a
    loaded note

- [ ] **Step 1:** Write the failing test `a_tick_reaches_the_app_through_notes_rev`
  in the service's test module (add one if missing). It starts a meeting,
  sets notes `- [ ] pricing`, and feeds a segment and then a `Checked`
  message. Expect `state().notes` ticked and `notes_rev` increased.
- [ ] **Step 2:** Run `cargo test -p notetaker-service`. Expected: FAIL.
- [ ] **Step 3:** Implement:
  - start `Checker` with `checker::find()` when the engine starts, and drop
    it on stop
  - on every `EngineEvent::Segment` applied, `ask` with the open items
  - a new `Msg::Checked(Asked, Verdict)` calls `checked`; when it returns
    something, `notes_rev += 1`
  - `set_notes` with `line` calls `set_editing_line`, and bumps `notes_rev`
    when ticks were released
- [ ] **Step 4:** Run `cargo test --workspace --exclude notetaker-gtk`.
  Expected: PASS.
- [ ] **Step 5:** Commit: "Service: ask the checker after each turn".

### Task 6: The Linux app

**Files:**
- Modify: `crates/gtk/src/main.rs`

- [ ] **Step 1:** Start and stop the `Checker` with the engine. Its callback
  sends into an `async_channel`, as the engine's lines already do.
- [ ] **Step 2:** On `Segment`, ask. On a verdict, call `store.checked`, then
  replace each `Ticked.line` in the buffer. Do this with the buffer's
  `loading` flag set, so `set_notes` is not called back with it as the
  user's change.
- [ ] **Step 3:** On every cursor move (`notify::cursor-position`), call
  `set_editing_line` and apply what it returns, the same way.
- [ ] **Step 4:** Add the toggles. **Ctrl+Enter** toggles the box on the
  cursor's line, and adds `- [ ] ` if the line has none (Obsidian's key). A
  click on the three characters `[ ]` or `[x]` also toggles. Both go through
  the buffer, so they reach `set_notes` as the user's change.
- [ ] **Step 5:** Run `cargo build -p notetaker-gtk` and
  `cargo clippy -p notetaker-gtk`. Expected: no new warnings. Then try it by
  hand with a fake checker script set as `notetaker-checker`.
- [ ] **Step 6:** Commit: "Linux: ticks land beside you, Ctrl+Enter ticks by hand".

### Task 7: Mac and Windows apps (build on those machines)

**Files:**
- Modify: `apps/mac/Sources/NoteTaker/App.swift`, `Views.swift`;
  `apps/windows/MainWindow.xaml.cs`, `MarkdownBox.cs`

- [ ] **Step 1:** Send `line` (the cursor's line index) with every
  `set_notes`, and on cursor moves.
- [ ] **Step 2:** When adopting notes, keep the cursor at the same line and
  column.
- [ ] **Step 3:** Add **Cmd+Enter** (Mac) or **Ctrl+Enter** (Windows) to
  toggle the box on the cursor's line.
- [ ] **Step 4:** Build both through CI (`mac.yml`, `windows.yml`), and check
  by hand with the fake checker.
- [ ] **Step 5:** Commit: "Mac and Windows: ticks keep your cursor, a key ticks by hand".
