---------------------------- MODULE MeetingNotes ----------------------------
(***************************************************************************)
(* A super simple meeting-notes app, local unless the user says otherwise. *)
(*                                                                         *)
(* You jot Markdown notes while the meeting is recorded.  Transcription    *)
(* trails the recording.  A small decision model tags every segment        *)
(* (decision, action item, ...).  Afterwards your notes plus the           *)
(* transcript are saved automatically as Markdown in the Obsidian vault.   *)
(* That is the meeting: it can be edited later, in the app or in           *)
(* Obsidian, and there is no second copy to keep in sync.  On disk it is   *)
(* a note and, linked from it, a file with the transcript; the model       *)
(* treats the pair as one export (the note is written last, so there is    *)
(* never a note without its transcript).                                   *)
(*                                                                         *)
(* WHAT THE APP PROMISES                                                   *)
(*   1. WHO SAID WHAT - every captured chunk becomes exactly one segment   *)
(*      with exactly one speaker, in order.  Mic is "me"; system audio is  *)
(*      split into remote speakers by a diarizer that may revise its       *)
(*      labels, but never one the user has set by hand.                    *)
(*   2. LOCAL UNLESS YOU CHOOSE OTHERWISE - nothing leaves the device,     *)
(*      with five exceptions.  The user sets up (a) to (c), and turns on   *)
(*      (e); (d) is on until the user turns it off.                        *)
(*      (a) Having the notes written by a provider of their choice         *)
(*      instead of the model on this device.  Then writing a meeting's     *)
(*      notes sends the provider what the writer is given (14) for that    *)
(*      one meeting - its notes and kept transcript lines.                 *)
(*      (b) Having speech transcribed by a service of their choice.  Then  *)
(*      each piece of audio is sent to it once, when it is transcribed.    *)
(*      (c) Connecting an AI assistant of their own to Elg.  Then a saved  *)
(*      meeting goes to that assistant when it reads it: that one meeting, *)
(*      its notes and kept transcript lines, as the writer is given (14).  *)
(*      (d) Asking whether there is a newer version of Elg.  The app asks  *)
(*      the public page of its releases, at most once a day: the question  *)
(*      carries nothing of the user's.  Only when the user says so is the  *)
(*      new version downloaded, and it is installed only if it was signed *)
(*      with Elg's own key and only while no meeting is open.  Installing  *)
(*      restarts the app and loses nothing.  An install that fails leaves  *)
(*      the version that was there, whole, and that release is then left   *)
(*      to the website: the app does not offer to install it again.        *)
(*      (e) Letting the provider of (a) help find an answer.  Then the key *)
(*      of (21) sends it the one question and a few parts of what was said *)
(*      in that meeting (22; module Page).                                 *)
(*      Nothing else is ever sent: no other meeting, nothing from the      *)
(*      vault, no dropped line, and no audio unless (b) is on.             *)
(*   3. VAULT IS READ-ONLY - only the user changes existing notes.         *)
(*   4. FAST LOOKUP - a key press is answered from the prebuilt index      *)
(*      alone and can never be blocked by anything else the app is doing.  *)
(*      A highlighted excerpt may follow; it never delays the answer.      *)
(*   5. SUMMARY ON DEMAND - asked mid-meeting, it covers everything        *)
(*      captured up to the moment of asking, every line cites the segment  *)
(*      it came from, and the recording carries on.  The user - and only   *)
(*      the user - can drop a line from the summary, or restore it.        *)
(*   6. YOUR NOTES ARE YOURS - only the user changes the words of         *)
(*      notepad lines, and they reach the saved note exactly as typed.     *)
(*      The one thing the app may add is when an item was talked about:    *)
(*      beside an open box the user has not decided about, the checker     *)
(*      may note the segment where it first came up.  That stays as it is. *)
(*      What somebody said goes in only where the user asked for it with a *)
(*      key (21; module Page).                                             *)
(*      Only the user ticks a box.  Ticking keeps the segment cited; a     *)
(*      line whose moment the user deleted gets no other.  A note from the *)
(*      vault can be loaded into the notepad: that is a copy of the note   *)
(*      as it is on disk at that moment.  The original is never changed,   *)
(*      and later changes to either side do not reach the other.           *)
(*   7. NOTHING IS LOST - a crash loses no audio, notes, transcript or     *)
(*      saved meeting; an interrupted meeting is still processed and       *)
(*      saved.  Stopping is not final until the meeting is saved: until    *)
(*      then the user can resume recording.                                *)
(*   8. THE SUMMARY ONLY QUOTES - the summary in the saved note is picked  *)
(*      from lines of the transcript that the user has not dropped.  It    *)
(*      needs no generative model, so saving waits for nothing.            *)
(*   9. SAVED MEETINGS ARE YOURS - a meeting file changes only when the    *)
(*      user edits it; saving a new meeting never touches earlier ones,    *)
(*      and no meeting file ever disappears.                               *)
(*  10. AUDIO IS NOT KEPT - the recording exists only until the meeting    *)
(*      is saved; a saved meeting contains text, never audio.              *)
(*  11. PEOPLE - a meeting has a list of the people in it.  The user      *)
(*      puts names on it, naming a speaker puts that name on it, and a     *)
(*      voice the app recognises puts its name on it; a voice nobody has   *)
(*      named never does.  The saved meeting lists them, so a person's     *)
(*      meetings can be found from the meeting files alone.  The app       *)
(*      remembers a voice only for someone the user has named, and         *)
(*      forgets it when told to.                                           *)
(*  12. FOLLOW-UP - a new meeting can be started from a saved one.  It     *)
(*      begins with the same people and with a copy of what was decided    *)
(*      there (kept lines only).  The earlier meeting is only read.        *)
(*  13. THE TRANSCRIPT CAN BE WATCHED - a panel shows the transcript       *)
(*      while the meeting runs.  It is a view: opening or closing it       *)
(*      changes nothing else, and the recording carries on.                *)
(*  13a. BOTH SIDES ARE HEARD - while a meeting is recorded the app       *)
(*       shows which side it hears: you, and the call.  A side that       *)
(*       has not been heard at all while the other talks is said          *)
(*       once, with what to do about it.                                  *)
(*  13b. A VOICE CAN BE NAMED AFTERWARDS - a saved meeting lists          *)
(*       the voices without a name, each with something it said.          *)
(*       The name given goes where the label stood, in the                *)
(*       transcript and in what the app wrote in the note, and            *)
(*       nowhere else: what the user typed is theirs.                     *)
(*  13c. WHAT IS STILL TO DO - with no meeting open, the action           *)
(*       items of the last thirty days that are not done are              *)
(*       listed, yours first. An item is done when its newest copy        *)
(*       is ticked.  Ticking one here ticks that item in the notes        *)
(*       that have it and changes nothing else in them.  Only the         *)
(*       user ticks, and can take it back.                                *)
(*  13d. A WORD CAN BE CORRECTED - when a word was heard wrongly, the      *)
(*       user says what it should be.  It is changed wherever it stands    *)
(*       as a whole word in what was said and in what the app wrote in     *)
(*       the note, and nowhere else: what the user typed, who spoke and    *)
(*       the links stay as they are.  If the user says so, the same word   *)
(*       is corrected in later meetings as it is heard, until the user     *)
(*       has it forgotten.  The app never corrects a word unasked.         *)
(*  14. WRITTEN NOTES - after a meeting is saved, a model (on this device, *)
(*      or the provider of (2)) may write its notes out in full.  It is given that meeting's own   *)
(*      notes and kept transcript lines and nothing else.  It replaces     *)
(*      the summary only: what the user typed, the transcript and the      *)
(*      list of people stay exactly as they were.  It can run again, and   *)
(*      the meeting is already saved before it starts.  An assistant the   *)
(*      user connected (2c) may write them instead.  The same holds for    *)
(*      it: the summary only, and every decision, action and open matter   *)
(*      in it rests on a quote from that meeting, or it is refused.  It is *)
(*      also refused when a decision rests on words that were only asked,  *)
(*      when a point has a number that the line it quotes does not, and    *)
(*      when an action is for somebody who was not in the meeting.  What   *)
(*      the assistant                                                      *)
(*      knows from elsewhere - what was to be done since the meeting       *)
(*      before, what it found in the vault or its other tools - is kept in *)
(*      a part of its own, marked as not from this meeting.  What was      *)
(*      decided and who does what stand first.  Whoever writes, an item of *)
(*      the agenda is never ticked, and no task is marked as done: that is *)
(*      the user's to do.                                                  *)
(*  15. START FROM THE CALENDAR - a meeting can start with the people the  *)
(*      calendar lists for it, and as a follow-up of the last meeting of   *)
(*      the same name.  It is otherwise a start like any other.            *)
(*  16. THE NOTES STAY PUT WHILE YOU TYPE - what is typed shows at once    *)
(*      and reaches the saved notes in order.  The app changes what the    *)
(*      editor shows only to add to it (a loaded note, an earlier          *)
(*      meeting, a ticked box), and only once everything typed has been    *)
(*      taken in: an older copy never comes back over newer text.  While  *)
(*      a meeting is open the app never opens a dialog: whatever it has   *)
(*      to say is a line in the window, and the keyboard stays with the    *)
(*      notes.                                                             *)
(*                                                                         *)
(*  17. YOU SAY WHEN - a new meeting opens without listening: there is     *)
(*      time to write the agenda, to talk, and for everyone to arrive.     *)
(*      Nothing is captured until the user starts it, not even after a     *)
(*      crash, and a meeting that was not started is never saved by        *)
(*      itself.  Starting at once is the user's choice, in the settings.   *)
(*                                                                         *)
(*  18. A PAUSE IS ON THE RECORD - when recording carries on after a stop, *)
(*      whether the user stopped it or a crash did (A10), the meeting      *)
(*      marks the place: how much had been captured.  The saved meeting   *)
(*      keeps every mark at its place in the transcript, the writer and    *)
(*      the assistant are given the marks with the meeting, and nothing    *)
(*      the app does takes one away.  (The file is the user's: they can    *)
(*      still edit a mark out, as they can edit anything in it.)           *)
(*                                                                         *)
(*  19. ONE WRITER, OR YOURS - the notes are written on this device by one *)
(*      model, in the language the meeting was held in.  On a computer too *)
(*      small for it, nothing on the device writes them: they are written  *)
(*      by the provider of (2a) or the assistant of (2c), whichever the    *)
(*      user sets up, or not at all.  There is no weaker writer standing   *)
(*      in, and choosing one sends no more than (2) allows.  Recording,    *)
(*      the transcript and the summary picked from it work all the same.   *)
(*                                                                         *)
(* WHAT THE SPEC ASSUMES (the implementation must make these true)         *)
(*   A1. The mic channel carries only the local voice: echo of the remote  *)
(*       side is cancelled (or headphones are worn) before capture.        *)
(*   A2. A captured chunk is on disk: Capture is atomic and durable.       *)
(*       The mechanism: each channel is appended to a WAV file, fsynced    *)
(*       about once a second and repaired at startup, so a power cut may   *)
(*       lose that last second.                                            *)
(*   A3. Writing the note is atomic (write a temp file, then rename).      *)
(*   A4. The models are as good as they are.  The spec constrains what     *)
(*       they may touch and cite, not how accurate they are.  For the      *)
(*       written notes (14) that means: the spec fixes what the writer is  *)
(*       given and what it may replace.  It cannot show that every         *)
(*       sentence the writer produces is right.                            *)
(*   A5. "Fast" means "waits for nothing", not a number of milliseconds.   *)
(*       The target for the transcript: a turn's text about two seconds    *)
(*       after the turn ends.                                              *)
(*   A6. Model runtimes that are not memory-safe run in a helper process   *)
(*       with no network and no files beyond the audio it is handed.  If   *)
(*       it dies, the app restarts it and re-sends the chunk: Transcribe   *)
(*       is all-or-nothing, so a dead helper has simply not produced the   *)
(*       segment yet.                                                      *)
(*   A7. An in-app edit of a saved meeting re-reads the file and applies   *)
(*       itself in one atomic step; the app never writes back a stale      *)
(*       copy over changes made in Obsidian.                               *)
(*   A8. What the user does reaches the app's core in the order it was     *)
(*       done.  A crash can lose the key presses the core had not yet      *)
(*       received (a moment's worth), and nothing else.                    *)
(*   A9. A loaded note or an earlier meeting shows in the editor before    *)
(*       the user types on: the window it was chosen in has the keyboard   *)
(*       until then.                                                       *)
(*  A10. A recording the app did not stop itself (a crash) opens again     *)
(*       stopped, and the app says it was cut off there: Resume records    *)
(*       on.  Not a phase of its own.  Closing Elg while recording asks    *)
(*       first; told to close, it does Stop and Save, then closes.         *)
(*  A11. The computer keeps up in the end.  On one that is behind, sound   *)
(*       waits: minutes of it in memory, the rest encrypted on disk with   *)
(*       a key that is only in memory, and gone once it is transcribed.    *)
(*       At most 4 GB waits there (some 17 hours of both sides talking)    *)
(*       and 2 GB of the disk is left free; past that, and two hours       *)
(*       more in memory, a stretch is let go and the transcript says so.   *)
(*       Closing Elg after Stop waits until all of it is transcribed.      *)
(*       When the engine crashes, what waited is lost.                     *)
(*                                                                         *)
(* NOT MODELLED: reading the calendar.  It is a file on this device, the   *)
(* system's own calendar, or an address the user gave that the app         *)
(* downloads from.  Downloading sends nothing about any meeting, so "sent" *)
(* (2) stays empty. Also not modelled: downloading a meeting (a copy       *)
(* written to a place the user picks on this device - it changes nothing   *)
(* here), and the fact that saved meetings, being vault files, are         *)
(* themselves indexed.                                                     *)
(*                                                                         *)
(* Of elg-mcp, the assistant's server (12 tools), only reading a saved     *)
(* meeting and saving its summary are modelled.  NOT MODELLED: the rest.   *)
(* An assistant reads transcripts, so words spoken in a meeting could      *)
(* steer it into having notes written or changing settings in a way that   *)
(* sends a meeting to a provider or speech to a service the user already   *)
(* set up, or into a summary that says what the meeting did not: the quote *)
(* shows each point was said, not that the point is a fair account of it.  *)
(* Nor what the assistant does with a meeting once it has read it.  Nor the rule that a moment waits while the cursor is there.        *)
(*                                                                         *)
(* Abstractions: a chunk of audio is (channel, topic); a vault note is the *)
(* one topic it is about; all model output is reduced to topics, kinds     *)
(* and references to segments.  The language of a line is not modelled.    *)
(* A person is a speaker label; a remembered voice is a label the          *)
(* diarizer may propose with its name already on it.  Not modelled: that   *)
(* naming one line names every line by the same voice, and the exact       *)
(* moment a click lands while somebody is mid-sentence.                    *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Topics,       \* things that can be talked about / written about
    NoteIds,      \* notes that may exist in the Obsidian vault
    Remote,       \* speaker labels the diarizer can assign
    Kinds,        \* tags from the decision model; must include "other"
    MaxChunks,    \* bound on meeting length           (model checking only)
    MaxNotes,     \* bound on notepad lines            (model checking only)
    MaxMeetings,  \* bound on saved meetings           (model checking only)
    Features      \* which optional behaviours to explore (model checking only)

Me       == "me"
Other    == "other"                  \* small talk: never in a summary
NoNote   == "absent"                 \* a NoteId with no file behind it
Auto     == "auto"                   \* speaker chosen by the diarizer, not the user
Keyed    == "typed"                  \* a notepad line the user typed, not loaded
Carried  == "carried"                \* a notepad line carried over from an earlier meeting
NoQuery  == "none"                   \* no lookup waiting / shown
None     == MaxChunks + 1            \* no summary asked / shown
Speakers == {Me} \cup Remote
Channels == {"mic", "system"}
On(f)    == f \in Features

ASSUME /\ Me \notin Remote /\ Remote # {} /\ Auto \notin Remote /\ Keyed \notin NoteIds /\ Carried \notin NoteIds
       /\ NoNote \notin Topics /\ NoQuery \notin Topics
       /\ Other \in Kinds
       /\ MaxChunks \in Nat /\ MaxNotes \in Nat /\ MaxMeetings \in Nat
       /\ Features \subseteq {"lookup", "summary", "facts", "crash", "library", "load",
                         "people", "followup", "transcript",
                         "write", "small", "calendar", "editor", "provider", "speech", "checklist", "edit", "hush",
                         "room", "assistant", "pause", "update"}

VARIABLES
    \* ---- durable: survives a crash ----
    phase,       \* "idle" -> "ready" -> "recording" -> "stopped" -> "idle"
    audio,       \* captured chunks, in order; deleted when the meeting is saved
    notes,       \* the notepad: Markdown lines, each anchored to the audio
    transcript,  \* one segment per chunk that had words in it, in the same order
    heard,       \* how many captured chunks the transcriber has dealt with
    library,     \* saved meetings: Markdown files in the vault, oldest first
    vault,       \* the user's Obsidian vault (changes behind our back).  One vault: the app
                 \* changes to another only when no meeting is open (phase = "idle"), so
                 \* a meeting never meets a second one.
    index,       \* the app's local snapshot of the vault
    people,      \* the people in the meeting that is open
    known,       \* people whose voice the app remembers, across meetings
    gaps,        \* (18) where recording carried on after a stop: how much was captured by then
    \* ---- volatile: gone after a crash ----
    facts,       \* fact cards on screen
    pending,     \* the lookup the user just asked for, or NoQuery
    shown,       \* the lookup answer on screen
    ask,         \* a summary was requested at this audio length, or None
    summary,     \* the summary on screen covers this many segments, or None
    panel,       \* TRUE while the transcript panel is open
    \* ---- must stay empty ----
    sent,        \* everything that has ever left the device
    \* ---- the notes editor (16) ----
    editor,      \* the notepad as the screen shows it
    inflight,    \* what was typed and has not reached the app's core yet
    dialog       \* TRUE while a dialog is open and has the keyboard

durable  == <<phase, audio, notes, transcript, heard, library, vault, index, people, known, gaps>>
volatile == <<facts, pending, shown, ask, summary, panel>>
vars     == <<durable, volatile, sent, editor, inflight, dialog>>

\* A chunk is heard in the meeting's mode: on a call, or with everyone in
\* the room (`room`).  The mode is the meeting's, chosen before it listens.
Chunk   == [chan : Channels, topic : Topics, room : BOOLEAN]
Segment == [chan : Channels, topic : Topics, kind : Kinds,
            speaker : Speakers,
            fixed : Speakers \cup {Auto},    \* the speaker the user chose, if any
            keep : BOOLEAN,                  \* FALSE once the user drops the line
            about : SUBSET Topics,         \* checklist items the checker judged it is about
            from : 1..MaxChunks]             \* the captured chunk it was transcribed from
Typed   == [at : 0..MaxChunks, topic : Topics,
            src : NoteIds \cup {Keyed, Carried},  \* where the line came from
            box : {"none", "open", "done"},     \* a Markdown task box, if any
            tick : 0..MaxChunks,                \* the segment the checker cites for it, or 0
            yours : BOOLEAN]                    \* TRUE once the user set or cleared the box
Line    == [speaker : Speakers, topic : Topics, kind : Kinds, keep : BOOLEAN]
Export  == [mine : Seq(Typed), ai : SUBSET Topics, outside : SUBSET Topics, transcript : Seq(Line),
            people : SUBSET Remote,         \* who was in it, besides the user
            gaps : Seq(0..MaxChunks)]       \* (18) each pause: how many lines came before it
\* A new notepad line.  With the checklist on, every line is a task.
Box == IF On("checklist") THEN "open" ELSE "none"
\* (6) What the checker may judge a turn to be about.  In the model that is
\* only what the turn is about; a recorded run (A9) brings
\* the checker's real judgements instead.
Judged(t) == IF On("checklist") THEN {{}, {t}} ELSE {{}}
NewLine(a, t, s) == [at |-> a, topic |-> t, src |-> s, box |-> Box, tick |-> 0, yours |-> FALSE]
\* A line's words: everything but its box.
Words(n) == [i \in 1..Len(n) |-> [at |-> n[i].at, topic |-> n[i].topic, src |-> n[i].src]]

Fact    == [seg : 1..MaxChunks, note : NoteIds, topic : Topics]
Answer  == [query : Topics \cup {NoQuery}, notes : SUBSET NoteIds, excerpt : BOOLEAN]

NoAnswer == [query |-> NoQuery, notes |-> {}, excerpt |-> FALSE]

Render(t) == [i \in 1..Len(t) |->
                [speaker |-> t[i].speaker, topic |-> t[i].topic, kind |-> t[i].kind,
                 keep |-> t[i].keep]]
Said(k)   == {transcript[i].topic : i \in 1..k}     \* topics in the first k segments
Hits(q)   == {n \in NoteIds : index[n] = q}         \* what the index says about q
\* Every captured chunk has been dealt with: transcribed, or found to hold no words.
AllTranscribed == heard = Len(audio)
\* what was said in lines the user has not dropped
KeptSaid == {transcript[i].topic : i \in {j \in 1..Len(transcript) : transcript[j].keep}}

\* What a summary covering k segments shows: references to the segments the
\* decision model did not tag as small talk and the user has not dropped.  A summary is only ever a view
\* of the transcript, so it cannot say anything that is not in it, and a
\* later speaker correction shows up in it automatically.
\* Remote speakers who have a name: the user chose it, or the voice was
\* recognised.  They are listed in the saved meeting whatever else is.
Named == {transcript[i].speaker : i \in {j \in 1..Len(transcript) :
              /\ transcript[j].chan = "system"
              /\ transcript[j].fixed # Auto \/ transcript[j].speaker \in known}} \cap Remote

\* (11) A person's meetings: read off the meeting files, nothing else.
MeetingsWith(p) == {m \in 1..Len(library) : p \in library[m].people}

\* (12) What a follow-up carries over from saved meeting m: its decisions
\* and action items, kept lines only, in order.  (MaxNotes bounds the model.)
Carry(m) ==
    LET kept == SelectSeq(library[m].transcript, LAMBDA l : l.keep /\ l.kind # Other)
        n    == IF Len(kept) < MaxNotes THEN Len(kept) ELSE MaxNotes
    IN  [i \in 1..n |-> NewLine(0, kept[i].topic, Carried)]

\* (16) The user's notes with what is still on its way to the core.  Saving
\* takes these: what was typed just before is part of the meeting.
Latest == IF inflight = <<>> THEN notes ELSE Head(inflight)

\* (13) What the transcript panel shows: every line so far, dropped or not.
\* While somebody is still talking, the panel may also show their words so
\* far, in grey.  Those are not modelled: they are never saved, never reach
\* the checker, and the turn's finished line takes their place, so no state
\* here depends on them.  The core's tests hold that (meeting.rs).
PanelLines == IF panel THEN 1..Len(transcript) ELSE {}

SummaryLines(k) == {i \in 1..k : transcript[i].kind # Other /\ transcript[i].keep}

-----------------------------------------------------------------------------
Init ==
    /\ phase = "idle"   /\ audio = <<>>  /\ notes = <<>>  /\ transcript = <<>>  /\ heard = 0
    /\ library = <<>>
    /\ vault \in [NoteIds -> Topics \cup {NoNote}]
    /\ index = [n \in NoteIds |-> NoNote]
    /\ facts = {}
    /\ pending = NoQuery  /\ shown = NoAnswer
    /\ ask = None  /\ summary = None
    /\ people = {} /\ known = {} /\ panel = FALSE
    /\ gaps = <<>>
    /\ sent = {}
    /\ editor = <<>> /\ inflight = <<>> /\ dialog = FALSE

(*************************** the user ************************************)
\* (17) Open a meeting without listening.
Prepare ==
    /\ phase = "idle" /\ ~dialog
    /\ Len(library) < MaxMeetings
    /\ phase' = "ready"
    /\ UNCHANGED <<gaps, audio, notes, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* (17) Everyone is here: start listening.
Begin ==
    /\ phase = "ready"
    /\ phase' = "recording"
    /\ UNCHANGED <<gaps, audio, notes, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* (17) Close a meeting that was never started and has nothing of the
\* user's in it: empty, or holding only what a follow-up carried over from
\* a saved meeting, which is still in that meeting.  Nothing is left behind.
\* (With notes of the user's in it, it is stopped and saved like any other;
\* when that save cannot be made, nothing changes: it is still ready.)
OnlyCarried(n) == \A i \in 1..Len(n) : n[i].src = Carried /\ n[i].tick = 0 /\ ~n[i].yours
Discard ==
    /\ phase = "ready" /\ OnlyCarried(Latest) /\ OnlyCarried(notes)
    /\ phase' = "idle" /\ notes' = <<>>
    /\ facts' = {} /\ ask' = None /\ summary' = None /\ panel' = FALSE
    /\ people' = {} /\ editor' = <<>> /\ inflight' = <<>>
    /\ UNCHANGED <<gaps, audio, transcript, heard, library, vault, index, known, pending, shown, sent, dialog>>

\* Open a meeting and listen at once: the user's setting.
Start ==
    /\ phase = "idle" /\ ~dialog
    /\ Len(library) < MaxMeetings
    /\ phase' = "recording"
    /\ UNCHANGED <<gaps, audio, notes, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

Stop ==
    /\ phase \in {"recording", "ready"}
    /\ phase' = "stopped"
    /\ UNCHANGED <<gaps, audio, notes, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Undo the stop: carry on recording the same meeting.  Possible until the
\* meeting is saved (the app waits a few seconds before saving).
\* (18) The place is marked: how much had been captured when it stopped.
\* The app always marks it; the model explores the marks in the
\* configurations with "pause", at most MaxChunks a meeting (model
\* checking only), and elsewhere leaves them out to keep the search small.
Resume ==
    /\ phase = "stopped"
    /\ On("pause") => Len(gaps) < MaxChunks
    /\ phase' = "recording"
    /\ gaps' = IF On("pause") THEN Append(gaps, Len(audio)) ELSE gaps
    /\ UNCHANGED <<audio, notes, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Drop a line from the summary and the saved note, or restore it.
ToggleKeep(i) ==
    /\ On("summary")
    /\ i \in 1..Len(transcript)
    /\ transcript' = [transcript EXCEPT ![i].keep = ~@]
    /\ UNCHANGED <<gaps, heard, phase, audio, notes, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Type a new line into the notepad.
TypeNote(t) ==
    /\ ~On("editor")
    /\ phase # "idle"
    /\ Len(notes) < MaxNotes
    /\ notes' = Append(notes, NewLine(Len(audio), t, Keyed))
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* (16) Type a line.  It shows at once and is on its way to the core.
EdType(t) ==
    /\ On("editor")
    /\ phase # "idle"
    /\ Len(editor) < MaxNotes /\ inflight = <<>> /\ editor = notes
    /\ editor' = Append(editor, NewLine(Len(audio), t, Keyed))
    /\ inflight' = <<editor'>>
    /\ UNCHANGED <<durable, volatile, sent, dialog>>

\* (16) With "edit", the user edits freely, as in a real text editor: a new
\* line anywhere, plain or a task (typed ticked, the box is the user's), a
\* line's words rewritten, a line deleted.  Each shows at once and is on its
\* way to the core, like typing.  Rewriting a task makes a new item: the
\* box keeps its state, a done box is the user's, and the checker's
\* moment beside it no longer cites anything.
Boxes == IF On("checklist") THEN {"none", "open", "done"} ELSE {"none"}
Edited(e) ==
    /\ editor' = e
    /\ inflight' = <<editor'>>
    /\ UNCHANGED <<durable, volatile, sent, dialog>>
EdInsert(i, t, b) ==
    /\ On("editor") /\ On("edit")
    /\ phase # "idle"
    /\ Len(editor) < MaxNotes /\ inflight = <<>> /\ editor = notes
    /\ i \in 1..Len(editor) + 1 /\ b \in Boxes
    /\ Edited(SubSeq(editor, 1, i - 1)
              \o <<[at |-> Len(audio), topic |-> t, src |-> Keyed, box |-> b, tick |-> 0, yours |-> b = "done"]>>
              \o SubSeq(editor, i, Len(editor)))
EdRewrite(i, t) ==
    /\ On("editor") /\ On("edit")
    /\ phase # "idle"
    /\ inflight = <<>> /\ editor = notes
    /\ i \in 1..Len(editor) /\ editor[i].topic # t
    /\ Edited([editor EXCEPT ![i] = [@ EXCEPT !.topic = t, !.tick = 0, !.yours = (editor[i].box = "done")]])
EdDelete(i) ==
    /\ On("editor") /\ On("edit")
    /\ phase # "idle"
    /\ inflight = <<>> /\ editor = notes
    /\ i \in 1..Len(editor)
    /\ Edited(SubSeq(editor, 1, i - 1) \o SubSeq(editor, i + 1, Len(editor)))

\* (16) What was typed reaches the core.
Deliver ==
    /\ inflight # <<>>
    /\ notes' = Head(inflight)
    /\ inflight' = Tail(inflight)
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, dialog>>

\* (16) The editor takes the core's notes: a loaded note, an earlier
\* meeting.  Only when nothing typed is still on its way.
Adopt ==
    /\ On("editor")
    /\ inflight = <<>> /\ editor # notes
    /\ editor' = notes
    /\ UNCHANGED <<durable, volatile, sent, inflight, dialog>>

\* (16) The app has something to say.  Between meetings that may be a
\* dialog.  During one it is a line in the window, which changes nothing here.
Complain ==
    /\ On("editor")
    /\ phase = "idle" /\ ~dialog
    /\ dialog' = TRUE
    /\ UNCHANGED <<durable, volatile, sent, editor, inflight>>

Dismiss ==
    /\ dialog
    /\ dialog' = FALSE
    /\ UNCHANGED <<durable, volatile, sent, editor, inflight>>

\* Load vault note n into the notepad.  The file is read from disk, not
\* from the index, so the copy is what the note says right now.  The line
\* remembers where it came from; after that it is an ordinary notepad line.
LoadNote(n) ==
    /\ On("load")
    /\ phase # "idle" /\ inflight = <<>>
    /\ Len(notes) < MaxNotes
    /\ vault[n] # NoNote
    /\ notes' = Append(notes, NewLine(Len(audio), vault[n], n))
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Rewrite a line already in the notepad.
EditNote(i, t) ==
    /\ ~On("editor")
    /\ i \in 1..Len(notes)
    /\ notes[i].topic # t
    /\ notes' = [notes EXCEPT ![i].topic = t]
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Fix a speaker.  The choice is remembered: the diarizer may never change it.
Relabel(i, s) ==
    /\ i \in 1..Len(transcript)
    /\ transcript[i].speaker # s
    /\ transcript' = [transcript EXCEPT ![i].speaker = s, ![i].fixed = s]
    \* Naming somebody puts them on the list; naming a voice remembers it.
    /\ people' = IF On("people") /\ s \in Remote THEN people \cup {s} ELSE people
    /\ known'  = IF On("people") /\ s \in Remote /\ transcript[i].chan = "system"
                 THEN known \cup {s} ELSE known
    /\ UNCHANGED <<gaps, heard, phase, audio, notes, library, vault, index, volatile, sent, editor, inflight, dialog>>

\* Put a person on the list of the meeting, or take them off.
AddPerson(p) ==
    /\ On("people")
    /\ phase # "idle"
    /\ p \in Remote \ people
    /\ people' = people \cup {p}
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, library, vault, index, known, volatile, sent, editor, inflight, dialog>>

RemovePerson(p) ==
    /\ On("people")
    /\ p \in people
    /\ people' = people \ {p}
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, library, vault, index, known, volatile, sent, editor, inflight, dialog>>

\* Forget somebody's voice.
ForgetVoice(p) ==
    /\ On("people")
    /\ p \in known
    /\ known' = known \ {p}
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, library, vault, index, people, volatile, sent, editor, inflight, dialog>>

\* Start a meeting that follows saved meeting m: same people, and a copy
\* of what was decided there.  Meeting m itself is only read.
FollowUp(m) ==
    /\ On("followup")
    /\ phase = "idle" /\ ~dialog
    /\ m \in 1..Len(library)
    /\ Len(library) < MaxMeetings
    /\ phase' \in {"recording", "ready"}
    /\ notes' = Carry(m)
    /\ people' = library[m].people
    /\ UNCHANGED <<gaps, audio, transcript, heard, library, vault, index, known, volatile, sent, editor, inflight, dialog>>

\* (15) Start from a calendar event: the people it lists, and, when m is
\* not 0, as a follow-up of saved meeting m (the last one of that name).
StartEvent(ps, m) ==
    /\ On("calendar")
    /\ phase = "idle" /\ ~dialog
    /\ m \in 0..Len(library)
    /\ Len(library) < MaxMeetings
    /\ phase' \in {"recording", "ready"}
    /\ notes' = IF m = 0 THEN <<>> ELSE Carry(m)
    /\ people' = ps \cup (IF m = 0 THEN {} ELSE library[m].people)
    /\ UNCHANGED <<gaps, audio, transcript, heard, library, vault, index, known, volatile, sent, editor, inflight, dialog>>

\* Bring another earlier meeting into the one that is open (a meeting can
\* follow several): its decisions and action items go after the notes
\* already there, and its people join the list.
BringIn(m) ==
    /\ On("followup")
    /\ phase # "idle" /\ inflight = <<>>
    /\ m \in 1..Len(library)
    /\ Len(notes) + Len(Carry(m)) <= MaxNotes
    /\ notes' = notes \o Carry(m)
    /\ people' = people \cup library[m].people
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, known, volatile, sent, editor, inflight, dialog>>

\* Open or close the transcript panel.
TogglePanel ==
    /\ On("transcript")
    /\ phase # "idle"
    /\ panel' = ~panel
    /\ UNCHANGED <<durable, facts, pending, shown, ask, summary, sent, editor, inflight, dialog>>

\* (2d) Asking whether there is a newer version: the question is all that goes.
AskVersion ==
    /\ On("update")
    /\ sent' = sent \cup {<<"version">>}
    /\ UNCHANGED <<durable, volatile, editor, inflight, dialog>>

\* (2d) The user installs a newer version: only while no meeting is open, and
\* the app restarts as from a crash, with nothing of the user's changed.  That
\* it was signed with Elg's key is the implementation's check, not modelled.
UpdateNow ==
    /\ On("update")
    /\ phase = "idle"
    /\ facts' = {} /\ pending' = NoQuery /\ shown' = NoAnswer
    /\ ask' = None /\ summary' = None /\ panel' = FALSE
    /\ editor' = notes /\ inflight' = <<>> /\ dialog' = FALSE
    /\ sent' = sent \cup {<<"version">>}
    /\ UNCHANGED <<phase, gaps, audio, notes, transcript, heard, library, vault, index, people, known>>

\* --- the live checklist (6)(16) ---
\* The checker judged that segment j is about open line i, the first time it
\* comes up: that is noted beside the line.  The box stays open.  Never for
\* a box the user decided about, and only once everything typed has been
\* taken in.  (The cursor rule - the note waits while the user is on that
\* line - is not modelled.)
Mention(i, j) ==
    /\ phase # "idle" /\ inflight = <<>> /\ On("checklist")
    /\ i \in 1..Len(notes) /\ j \in 1..Len(transcript)
    /\ notes[i].box = "open" /\ ~notes[i].yours /\ notes[i].tick = 0
    /\ notes[i].topic \in transcript[j].about
    /\ notes' = [notes EXCEPT ![i].tick = j]
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* The user ticks or unticks a box.  From then on it is theirs.  Ticking
\* keeps the moment beside it, and unticking takes it away.
Flip(l) == IF l.box = "done" THEN [l EXCEPT !.box = "open", !.tick = 0, !.yours = TRUE]
                             ELSE [l EXCEPT !.box = "done", !.yours = TRUE]

ToggleBox(i) ==
    /\ On("checklist") /\ ~On("editor")
    /\ phase # "idle"
    /\ i \in 1..Len(notes) /\ notes[i].box # "none"
    /\ notes' = [notes EXCEPT ![i] = Flip(@)]
    /\ UNCHANGED <<gaps, phase, audio, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* (16) The same in the editor: it shows at once and is on its way, like typing.
EdToggle(i) ==
    /\ On("checklist") /\ On("editor")
    /\ phase # "idle"
    /\ inflight = <<>> /\ editor = notes
    /\ i \in 1..Len(editor) /\ editor[i].box # "none"
    /\ editor' = [editor EXCEPT ![i] = Flip(@)]
    /\ inflight' = <<editor'>>
    /\ UNCHANGED <<durable, volatile, sent, dialog>>

\* (16) The user deletes the moment from its line: that line is theirs now.
EdDismiss(i) ==
    /\ On("checklist") /\ On("editor")
    /\ phase # "idle"
    /\ inflight = <<>> /\ editor = notes
    /\ i \in 1..Len(editor) /\ editor[i].tick > 0
    /\ editor' = [editor EXCEPT ![i].tick = 0, ![i].yours = TRUE]
    /\ inflight' = <<editor'>>
    /\ UNCHANGED <<durable, volatile, sent, dialog>>

\* --- editing a saved meeting, in the app or directly in Obsidian ---
\* Add a line to the notes of saved meeting m.
LibAddNote(m, t) ==
    /\ On("library")
    /\ m \in 1..Len(library)
    /\ Len(library[m].mine) < MaxNotes
    /\ library' = [library EXCEPT ![m].mine =
                      Append(@, NewLine(Len(library[m].transcript), t, Keyed))]
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Rewrite a line in the notes of saved meeting m.
LibEditNote(m, i, t) ==
    /\ On("library")
    /\ m \in 1..Len(library)
    /\ i \in 1..Len(library[m].mine)
    /\ library[m].mine[i].topic # t
    /\ library' = [library EXCEPT ![m].mine[i].topic = t]
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Fix a speaker in saved meeting m.
LibRelabel(m, i, s) ==
    /\ On("library")
    /\ m \in 1..Len(library)
    /\ i \in 1..Len(library[m].transcript)
    /\ library[m].transcript[i].speaker # s
    \* The file's list of people follows the rename.
    /\ library' = [library EXCEPT ![m].transcript[i].speaker = s,
                                  ![m].people = IF On("people") /\ s \in Remote THEN @ \cup {s} ELSE @]
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* (14) What the writer is given for a saved meeting: its notes and the
\* transcript lines the user kept.
Given(e) == {e.mine[i].topic : i \in 1..Len(e.mine)}
              \cup {e.transcript[i].topic : i \in {j \in 1..Len(e.transcript) : e.transcript[j].keep}}

\* (14) Write the notes of saved meeting m out in full, replacing its summary.
WriteNotes(m) ==
    /\ On("write")
    \* (19) On a computer too small for the model, only a provider writes.
    /\ On("small") => On("provider")
    /\ m \in 1..Len(library)
    /\ \E w \in SUBSET Given(library[m]) :
          /\ w # library[m].ai
          \* What an assistant brought from elsewhere goes with the summary it was in.
          /\ library' = [library EXCEPT ![m].ai = w, ![m].outside = {}]
    \* (2) With a provider chosen, what the writer is given goes to it.
    /\ sent' = IF On("provider") THEN sent \cup {<<"notes", m, Given(library[m]), library[m].gaps>>} ELSE sent
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, vault, index, volatile, people, known, panel, editor, inflight, dialog>>

\* (2c) The assistant the user connected reads saved meeting m.  That one
\* meeting goes to it, as the writer is given it.
AssistantReads(m) ==
    /\ On("assistant")
    /\ m \in 1..Len(library)
    /\ sent' = sent \cup {<<"read", m, Given(library[m]), library[m].gaps>>}
    /\ UNCHANGED <<durable, volatile, editor, inflight, dialog>>

\* (14) The assistant saves the summary it wrote of saved meeting m.  A
\* point whose quote is not in the meeting is refused, so what is saved
\* comes from the meeting.  Saving sends nothing: the reading did.
\* The model works in topics, so the finer refusals (a decision resting on
\* a question, a number the quoted line lacks, an owner who was not there)
\* are all the same step here: a summary outside Given(library[m]) is not
\* taken.  The writer's tests hold each of them.
\* A template of the user's (a note in the vault's Templates folder) says
\* what the summary covers and how it is laid out.  It changes which w is
\* written, never the bound on it: w is still within Given(library[m]).
AssistantWrites(m) ==
    /\ On("assistant")
    /\ m \in 1..Len(library)
    \* What it knows from elsewhere (the meeting before, the vault, its other
    \* tools) may come along, but in a part of its own, never among the
    \* decisions and actions.
    /\ \E w \in SUBSET Given(library[m]), o \in SUBSET Topics :
          /\ w # library[m].ai \/ o # library[m].outside
          /\ library' = [library EXCEPT ![m].ai = w, ![m].outside = o]
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Edit the vault in Obsidian: create, rewrite or delete a note.
EditVault(n, t) ==
    /\ vault[n] # t
    /\ vault' = [vault EXCEPT ![n] = t]
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, library, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* The hotkey: ask the vault about q.  Allowed in every phase.
KeyPress(q) ==
    /\ On("lookup")
    /\ pending = NoQuery
    /\ pending' = q
    /\ UNCHANGED <<durable, facts, shown, ask, summary, people, known, panel, sent, editor, inflight, dialog>>

\* "Summarise the meeting so far" - asked while it is still running.
AskSummary ==
    /\ On("summary")
    /\ phase = "recording"
    /\ ask = None
    /\ ask' = Len(audio)
    /\ UNCHANGED <<durable, facts, pending, shown, summary, people, known, panel, sent, editor, inflight, dialog>>

(*************************** the world ***********************************)
\* The app dies and restarts (crash, power loss, forced quit).  Everything
\* durable is intact; everything volatile is gone.  A recording that was
\* cut off is treated as stopped, so it still gets processed and saved.
Crash ==
    /\ On("crash")
    \* A recording cut off by the crash comes back stopped, and the app says why (A10).
    /\ phase' = IF phase = "recording" THEN "stopped" ELSE phase
    /\ facts' = {}
    /\ pending' = NoQuery /\ shown' = NoAnswer
    /\ ask' = None /\ summary' = None /\ panel' = FALSE
    \* The app comes back showing the notes the core has; key presses on their way are gone (A8).
    /\ editor' = notes /\ inflight' = <<>> /\ dialog' = FALSE
    /\ UNCHANGED <<gaps, audio, notes, transcript, heard, library, vault, index, people, known, sent>>

(*************************** the app *************************************)
Capture(c) ==
    /\ phase = "recording"
    /\ Len(audio) < MaxChunks
    \* "Everyone is in the room" is a mode of the meeting, chosen before it
    \* listens: every chunk of a meeting is heard in the same one.
    /\ c.room => On("room")
    /\ audio # <<>> => c.room = audio[1].room
    /\ audio' = Append(audio, c)
    /\ UNCHANGED <<gaps, phase, notes, transcript, heard, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Transcribe the next chunk, strictly in order - trailing the recording
\* while it runs, finishing the tail after it stops.  What is written
\* depends on what was captured and on nothing else: not on how fast the
\* computer is, nor on whether the words were shown while they were said.
\* (A recording played to the engine for testing is captured to its end
\* before it stops, so two runs over it write the same lines: capture.rs.)
\* Mic is "me", unless
\* the meeting is held with everyone in the room: then the microphone hears several
\* people and the diarizer labels them too, me among them.  System audio
\* gets whichever remote label the diarizer picks.  The
\* decision model tags the segment in the same step.
Transcribe ==
    /\ phase \in {"recording", "stopped"}
    /\ heard < Len(audio)
    /\ heard' = heard + 1
    /\ LET c == audio[heard + 1] IN
       \E s \in (IF c.chan = "mic" THEN (IF c.room THEN {Me} \cup Remote ELSE {Me}) ELSE Remote), k \in Kinds, st \in Judged(c.topic) :
          /\ transcript' = Append(transcript,
              [chan |-> c.chan, topic |-> c.topic, kind |-> k,
               speaker |-> s, fixed |-> Auto, keep |-> TRUE, about |-> st, from |-> heard + 1])
          \* A voice the app recognises goes on the list by itself.
          /\ people' = IF On("people") /\ s \in known THEN people \cup {s} ELSE people
    \* (2b) With a transcription service chosen, this piece of audio goes to it.
    /\ sent' = IF On("speech") THEN sent \cup {<<"audio", audio[heard + 1]>>} ELSE sent
    /\ UNCHANGED <<gaps, phase, audio, notes, library, vault, index, known, volatile, editor, inflight, dialog>>

\* (A10) The transcriber found no words in the next chunk - noise, or the
\* call heard again through the microphone - and goes on to the next one.
Hush ==
    /\ On("hush")
    /\ phase \in {"recording", "stopped"}
    /\ heard < Len(audio)
    /\ heard' = heard + 1
    /\ sent' = IF On("speech") THEN sent \cup {<<"audio", audio[heard']>>} ELSE sent
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, library, vault, index, people, known, volatile, editor, inflight, dialog>>

\* With more audio the diarizer may re-cluster: a system-audio segment the
\* user has not fixed moves to another remote speaker.
Rediarize(i, s) ==
    /\ phase \in {"recording", "stopped"}
    /\ i \in 1..Len(transcript)
    /\ transcript[i].chan = "system"
    /\ transcript[i].fixed = Auto
    /\ s \in Remote \ {transcript[i].speaker}
    /\ transcript' = [transcript EXCEPT ![i].speaker = s]
    /\ UNCHANGED <<gaps, heard, phase, audio, notes, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>

\* Re-read one note from disk.  Fact cards that the new content no longer
\* supports are withdrawn in the same step.
Reindex(n) ==
    /\ index[n] # vault[n]
    /\ index' = [index EXCEPT ![n] = vault[n]]
    /\ facts' = {f \in facts : f.note # n \/ f.topic = vault[n]}
    /\ UNCHANGED <<gaps, phase, audio, notes, transcript, heard, library, vault,
                   pending, shown, ask, summary, people, known, panel, sent, editor, inflight, dialog>>

\* Show a fact card: segment i mentions what indexed note n is about.
Surface(i, n) ==
    /\ On("facts")
    /\ i \in 1..Len(transcript)
    /\ index[n] = transcript[i].topic
    /\ [seg |-> i, note |-> n, topic |-> index[n]] \notin facts
    /\ facts' = facts \cup {[seg |-> i, note |-> n, topic |-> index[n]]}
    /\ UNCHANGED <<durable, pending, shown, ask, summary, people, known, panel, sent, editor, inflight, dialog>>

\* Answer the hotkey.  Its ONLY precondition is that a question is waiting,
\* and it reads nothing but the index: no model, no disk scan, no transcript.
AnswerLookup ==
    /\ pending # NoQuery
    /\ shown' = [query |-> pending, notes |-> Hits(pending), excerpt |-> FALSE]
    /\ pending' = NoQuery
    /\ UNCHANGED <<durable, facts, ask, summary, people, known, panel, sent, editor, inflight, dialog>>

\* Later, the small model may highlight an excerpt in the notes already on
\* screen - only while that answer is still what the index says.
Highlight ==
    /\ shown.query # NoQuery
    /\ ~shown.excerpt
    /\ shown.notes # {}
    /\ shown.notes = Hits(shown.query)
    /\ shown' = [shown EXCEPT !.excerpt = TRUE]
    /\ UNCHANGED <<durable, facts, pending, ask, summary, people, known, panel, sent, editor, inflight, dialog>>

\* Deliver the summary once the transcript has caught up with the moment of
\* asking.
\* The transcript lines that came from the first n captured chunks.
Covered(n) == Len(SelectSeq(transcript, LAMBDA x : x.from <= n))
\* (18) The marks at their place in the transcript: the lines before each.
Placed == [i \in 1..Len(gaps) |-> Covered(gaps[i])]

Summarize ==
    /\ ask # None
    /\ heard >= ask
    /\ summary' = Covered(ask)
    /\ ask' = None
    /\ UNCHANGED <<durable, facts, pending, shown, people, known, panel, sent, editor, inflight, dialog>>

\* Save the meeting - automatically, once every chunk has been transcribed.
\* The new file is the user's lines, untouched, the tagged transcript, and
\* a summary: some of the things that were said in lines the user has kept,
\* and the people who were in it.
\* In the same step the audio is deleted and the app is ready for the next
\* meeting.
Save ==
    /\ phase = "stopped"
    /\ AllTranscribed
    /\ \E ai \in SUBSET KeptSaid :
          library' = Append(library,
                [mine |-> Latest, ai |-> ai, outside |-> {}, transcript |-> Render(transcript),
                 people |-> people \cup Named, gaps |-> Placed])
    /\ phase' = "idle"
    /\ audio' = <<>> /\ notes' = <<>> /\ transcript' = <<>> /\ heard' = 0
    /\ facts' = {} /\ ask' = None /\ summary' = None
    /\ people' = {} /\ panel' = FALSE
    /\ editor' = <<>> /\ inflight' = <<>>    \* the screen leaves the meeting
    /\ gaps' = <<>>
    /\ UNCHANGED <<vault, index, pending, shown, known, sent, dialog>>

-----------------------------------------------------------------------------
EdTypes      == \/ \E t \in Topics : EdType(t)
                \/ \E i \in 1..MaxNotes + 1, t \in Topics, b \in Boxes : EdInsert(i, t, b)
                \/ \E i \in 1..MaxNotes, t \in Topics : EdRewrite(i, t)
                \/ \E i \in 1..MaxNotes : EdDelete(i)
EdToggles    == \E i \in 1..MaxNotes : EdToggle(i) \/ EdDismiss(i)
UserToggles  == \E i \in 1..MaxNotes : ToggleBox(i)
Mentions    == \E i \in 1..MaxNotes, j \in 1..MaxChunks : Mention(i, j)
UserNotes    == \/ \E t \in Topics : TypeNote(t)
                \/ \E n \in NoteIds : LoadNote(n)
                \/ \E i \in 1..MaxNotes, t \in Topics : EditNote(i, t)
UserDrops    == \E i \in 1..MaxChunks : ToggleKeep(i)
UserRelabels == \E i \in 1..MaxChunks, s \in Speakers : Relabel(i, s)
UserLibEdits == \E m \in 1..MaxMeetings :
                    \/ \E t \in Topics : LibAddNote(m, t)
                    \/ \E i \in 1..MaxNotes, t \in Topics : LibEditNote(m, i, t)
                    \/ \E i \in 1..MaxChunks, s \in Speakers : LibRelabel(m, i, s)
UserPeople   == \E p \in Remote : AddPerson(p) \/ RemovePerson(p)
UserForgets  == \E p \in Remote : ForgetVoice(p)
FollowUps    == \E m \in 1..MaxMeetings : FollowUp(m)
StartEvents  == \E ps \in SUBSET Remote, m \in 0..MaxMeetings : StartEvent(ps, m)
Writes       == \E m \in 1..MaxMeetings : WriteNotes(m) \/ AssistantWrites(m)
Reads        == \E m \in 1..MaxMeetings : AssistantReads(m)
BringIns     == \E m \in 1..MaxMeetings : BringIn(m)
UserEdits    == \E n \in NoteIds, t \in Topics \cup {NoNote} : EditVault(n, t)

Next ==
    \/ UserPeople \/ UserForgets \/ FollowUps \/ BringIns \/ TogglePanel
    \/ StartEvents \/ Writes \/ Reads
    \/ EdTypes \/ Deliver \/ Adopt \/ Complain \/ Dismiss
    \/ EdToggles \/ UserToggles \/ Mentions
    \/ Prepare \/ Begin \/ Discard
    \/ Start \/ Stop \/ Resume \/ UserDrops \/ UserNotes \/ UserRelabels \/ UserLibEdits \/ UserEdits
    \/ \E q \in Topics : KeyPress(q)
    \/ AskSummary \/ Crash \/ AskVersion \/ UpdateNow
    \/ \E c \in Chunk : Capture(c)
    \/ Transcribe \/ Hush
    \/ \E i \in 1..MaxChunks, s \in Remote : Rediarize(i, s)
    \/ \E n \in NoteIds : Reindex(n)
    \/ \E i \in 1..MaxChunks, n \in NoteIds : Surface(i, n)
    \/ AnswerLookup \/ Highlight \/ Summarize \/ Save

\* The app must answer, transcribe, save and keep its index current.  The
\* user owes us nothing.
Spec == /\ Init /\ [][Next]_vars
        /\ WF_vars(AnswerLookup) /\ WF_vars(Summarize)
        /\ WF_vars(Transcribe \/ Hush) /\ WF_vars(Save) /\ WF_vars(Deliver)
        /\ \A n \in NoteIds : WF_vars(Reindex(n))

-----------------------------------------------------------------------------
(****************************** safety ***********************************)
TypeOK ==
    /\ phase \in {"idle", "ready", "recording", "stopped"}
    /\ audio \in Seq(Chunk) /\ Len(audio) <= MaxChunks
    /\ notes \in Seq(Typed) /\ Len(notes) <= MaxNotes
    /\ transcript \in Seq(Segment) /\ heard \in 0..Len(audio)
    /\ library \in Seq(Export) /\ Len(library) <= MaxMeetings
    /\ vault \in [NoteIds -> Topics \cup {NoNote}]
    /\ index \in [NoteIds -> Topics \cup {NoNote}]
    /\ facts \subseteq Fact
    /\ pending \in Topics \cup {NoQuery}
    /\ shown \in Answer
    /\ ask \in 0..MaxChunks \cup {None}
    /\ summary \in 0..MaxChunks \cup {None}
    /\ people \subseteq Remote /\ known \subseteq Remote /\ panel \in BOOLEAN
    /\ gaps \in Seq(0..MaxChunks) /\ Len(gaps) <= MaxChunks
    /\ editor \in Seq(Typed) /\ Len(editor) <= MaxNotes
    /\ inflight \in Seq(Seq(Typed)) /\ Len(inflight) <= 1 /\ dialog \in BOOLEAN

\* (2) Local unless the user chose a provider or a transcription service,
\* or connected an assistant; no audio leaves without the service, no notes
\* without the provider, and nothing is read without the assistant.
NoEgress ==
    /\ ~On("speech") => \A x \in sent : x[1] # "audio"
    /\ ~On("provider") => \A x \in sent : x[1] # "notes"
    /\ ~On("assistant") => \A x \in sent : x[1] # "read"
    /\ ~On("update") => \A x \in sent : x[1] # "version"

\* (2) With a provider, something is sent only when a meeting's notes are
\* written, and it is what the writer is given for that meeting: its notes
\* and kept lines, as they are at that moment.
OnlyWritingSends ==
    [][ sent' # sent =>
          \/ /\ Writes
             /\ \E m \in 1..Len(library) : sent' = sent \cup {<<"notes", m, Given(library[m]), library[m].gaps>>}
          \* (2b) ... or when a piece of audio is transcribed: that piece, nothing more.
          \/ /\ heard' = heard + 1
             /\ sent' = sent \cup {<<"audio", audio[heard']>>}
          \* (2c) ... or when the assistant reads a saved meeting: that meeting, nothing more.
          \/ \E m \in 1..Len(library) : sent' = sent \cup {<<"read", m, Given(library[m]), library[m].gaps>>}
          \* (2d) ... or when it asks about a newer version: the question alone.
          \/ sent' = sent \cup {<<"version">>} ]_vars

\* (2d) An update waits until no meeting is open, and keeps all the user has.
UpdateWaits ==
    [][ UpdateNow => phase = "idle" /\ UNCHANGED <<gaps, audio, notes, transcript, heard, library, vault, people, known>> ]_vars

\* (1) The transcript is a faithful, in-order prefix of the audio: nothing
\* invented, nothing skipped, nothing reordered.
Faithful ==
    /\ Len(transcript) <= heard
    /\ \A i \in 1..Len(transcript) :
          /\ transcript[i].from <= heard
          /\ transcript[i].chan  = audio[transcript[i].from].chan
          /\ transcript[i].topic = audio[transcript[i].from].topic
          /\ i > 1 => transcript[i - 1].from < transcript[i].from

\* (1) Unless the user said otherwise, my microphone is me and system audio
\* is somebody else.  In a meeting held in the room, the microphone is
\* everyone there, me included; system audio is still never me.
ChannelAttribution ==
    \A i \in 1..Len(transcript) :
        transcript[i].fixed = Auto =>
            IF audio[transcript[i].from].room
            THEN transcript[i].chan = "system" => transcript[i].speaker # Me
            ELSE (transcript[i].chan = "mic") = (transcript[i].speaker = Me)

\* (1) A speaker the user chose is the speaker shown.  The diarizer never
\* wins against the user.
UserEditsWin ==
    \A i \in 1..Len(transcript) :
        transcript[i].fixed # Auto => transcript[i].speaker = transcript[i].fixed

\* Every fact card points at a real segment that mentions the topic, and at
\* a note the index currently says is about that topic.
FactsGrounded ==
    \A f \in facts :
        /\ f.seg \in 1..Len(transcript)
        /\ transcript[f.seg].topic = f.topic
        /\ index[f.note] = f.topic

\* (5) A summary only refers to segments that exist.
SummaryGrounded == summary # None => summary <= Len(transcript)

\* (5) A summary request never refers to audio that does not exist.
AskInRange == ask # None => ask <= Len(audio)

\* (4) A waiting lookup can always be answered right now.
LookupNeverBlocked == pending # NoQuery => ENABLED AnswerLookup

\* (4) An excerpt is only ever shown on top of notes that were found.
ExcerptHasNote == shown.excerpt => (shown.notes # {} /\ shown.query # NoQuery)

\* (10) Between meetings there is no leftover state - in particular, no
\* audio.  (A saved meeting has no audio field at all: see Export.)
IdleIsClean ==
    phase = "idle" =>
        /\ audio = <<>> /\ notes = <<>> /\ transcript = <<>>
        /\ facts = {} /\ ask = None /\ summary = None
        /\ people = {} /\ ~panel /\ gaps = <<>>

\* (17) Nothing is heard before the user starts the meeting.
NothingHeardBeforeStart ==
    phase = "ready" => audio = <<>> /\ transcript = <<>> /\ heard = 0

(*********************** safety: what may change *************************)
\* (17) Only the user starts the listening, closes a meeting that was not
\* started, and what they typed while it waited is never thrown away
\* (what a follow-up carried over is still in the meeting it follows).
OnlyYouStart ==
    [][ phase = "ready" /\ phase' # phase =>
          \/ Begin \/ Stop
          \/ Discard /\ OnlyCarried(Latest) ]_vars

\* A meeting is heard in one mode, on a call or in the room, from its first
\* chunk to its last: the mode is chosen before it listens, not changed while it does.
OneModeAMeeting == \A i, j \in 1..Len(audio) : audio[i].room = audio[j].room

\* The meeting only moves forward.
PhaseOrder ==
    [][phase' # phase =>
          <<phase, phase'>> \in {<<"idle", "ready">>, <<"ready", "recording">>,
                                 <<"ready", "stopped">>, <<"ready", "idle">>,
                                 <<"idle", "recording">>, <<"recording", "stopped">>,
                                 <<"stopped", "idle">>, <<"stopped", "recording">>}]_vars

\* (7) Until the meeting is saved, captured audio is never lost or
\* rewritten, and transcribed text and tags never change or disappear.
\* This holds across crashes.
NothingLost ==
    [][ Save \/
        /\ Len(audio') >= Len(audio)
        /\ \A i \in 1..Len(audio) : audio'[i] = audio[i]
        /\ Len(transcript') >= Len(transcript)
        /\ \A i \in 1..Len(transcript) :
              /\ transcript'[i].topic = transcript[i].topic
              /\ transcript'[i].kind  = transcript[i].kind ]_vars

\* (5) Every new line starts out kept, and only the user drops or restores.
NewLinesKept ==
    [][ Len(transcript') > Len(transcript) => transcript'[Len(transcript')].keep ]_vars
KeepIsUsers ==
    [][ Save \/ UserDrops \/
        \A i \in 1..Len(transcript) : transcript'[i].keep = transcript[i].keep ]_vars

\* (6) Only the user changes the notepad, except that the checker may note
\* a segment beside a line - and then no words change.
NotesAreUsers ==
    [][notes' # notes => \/ UserNotes \/ UserToggles \/ FollowUps \/ StartEvents \/ BringIns \/ Save \/ Deliver \/ Discard
                         \/ Mentions /\ Words(notes') = Words(notes)]_vars

\* (16) What is on its way to the core is what the editor shows.
InFlightIsTyped == inflight # <<>> => inflight[Len(inflight)] = editor

\* (16) What reaches the core is exactly what was typed.
DeliverIsTyped == [][Deliver => notes' = Head(inflight)]_vars

\* (16) What reaches the core adds to the notes it holds: typing never
\* wipes a loaded note or lines brought in from an earlier meeting.
\* (With "edit", taking words away is the user's to do; edits start from
\* the notes the core holds, so they cannot wipe what the core added.)
DeliverOnlyAdds ==
    [][ Deliver /\ ~On("edit") => Len(notes') >= Len(notes) /\ Words(SubSeq(notes', 1, Len(notes))) = Words(notes) ]_vars

\* (16) During a meeting the editor only grows: the app never takes typed
\* text away and never puts an older copy back.  (A crash is A8; saving
\* closes the meeting.)
TypedStays ==
    [][ (editor' # editor /\ ~Crash /\ ~Save /\ ~(On("edit") /\ EdTypes)) =>
          /\ Len(editor') >= Len(editor)
          /\ Words(SubSeq(editor', 1, Len(editor))) = Words(editor) ]_vars

\* (16) The editor changes because the user typed, or to show the notes
\* the core holds once it has taken in everything typed.
EditorIsUsers ==
    [][ editor' # editor =>
          EdTypes \/ EdToggles \/ Crash \/ Save \/ (inflight = <<>> /\ editor' = notes) ]_vars

\* (16) No dialog while a meeting is open.
KeyboardStaysWithNotes == phase # "idle" => ~dialog

\* (6) A loaded line is an exact copy of its note as the vault held it at
\* that moment (the vault itself, not the possibly stale index).
LoadIsACopy ==
    [][ Len(notes') > Len(notes) =>
          LET l == notes'[Len(notes')] IN
            l.src \in NoteIds => (vault[l.src] # NoNote /\ l.topic = vault[l.src]) ]_vars

\* (3) Only the user changes the vault.  In particular, loading a note
\* into the notepad leaves the note itself untouched.
VaultReadOnly == [][vault' # vault => UserEdits]_vars

\* (6)(7)(10) A meeting file appears only when a stopped meeting is fully
\* transcribed, and it holds exactly the user's lines and the transcript.
SaveIsComplete ==
    [][ Len(library') > Len(library) =>
          /\ phase = "stopped" /\ AllTranscribed
          /\ Len(library') = Len(library) + 1
          /\ library'[Len(library')].mine = Latest
          /\ library'[Len(library')].transcript = Render(transcript) ]_vars

\* (8) The summary quotes only what was said, and only from lines the user
\* has not dropped.
EnhancementGrounded ==
    [][ Len(library') > Len(library) =>
          library'[Len(library')].ai \subseteq KeptSaid ]_vars

\* (9) No meeting file ever disappears, and saving a new meeting leaves
\* every earlier file exactly as it was.  This holds across crashes.
LibraryIsKept ==
    [][ /\ Len(library') >= Len(library)
        /\ Len(library') > Len(library) =>
              \A m \in 1..Len(library) : library'[m] = library[m] ]_vars

\* (9) An existing meeting file changes only when the user edits it, or
\* when its notes are written out (14).
LibraryIsUsers ==
    [][ (\E m \in 1..Len(library) : library'[m] # library[m]) => UserLibEdits \/ Writes ]_vars

\* (14) Writing the notes leaves what the user typed, the transcript and
\* the people of every meeting as they were.  Only the user changes those.
WritingKeepsYours ==
    [][ (\E m \in 1..Len(library) :
            \/ library'[m].mine # library[m].mine
            \/ library'[m].transcript # library[m].transcript
            \/ library'[m].people # library[m].people) => UserLibEdits ]_vars

\* (14) Written notes draw on that meeting's own notes and kept lines,
\* never on another meeting, the vault or anything else.
WrittenFromTheMeeting ==
    [][ \A m \in 1..Len(library) :
          library'[m].ai # library[m].ai => library'[m].ai \subseteq Given(library[m]) ]_vars

\* (14) Only an assistant the user connected brings anything into a
\* meeting's notes from outside the meeting, and it stays in its own part.
OutsideIsTheAssistants ==
    ~On("assistant") => \A m \in 1..Len(library) : library[m].outside = {}

\* (4) A lookup answer is exactly what the index held at that instant.
LookupFromIndexOnly ==
    [][ (pending # NoQuery /\ pending' = NoQuery /\ ~Crash) =>
          shown' = [query |-> pending, notes |-> Hits(pending), excerpt |-> FALSE] ]_vars

\* (4) The excerpt never changes which notes are shown.
ExcerptKeepsAnswer ==
    [][ (shown'.excerpt /\ ~shown.excerpt) =>
          (shown'.query = shown.query /\ shown'.notes = shown.notes) ]_vars

\* (5) A delivered summary covers everything captured when it was asked for.
SummaryCoversRequest ==
    [][(summary' # summary /\ summary' # None) =>
          \* every chunk up to the request was dealt with, so no line from it can still come
          (ask # None /\ heard >= ask /\ summary' = Covered(ask))]_vars

\* (11) Somebody gets onto the list because the user put them there or
\* named them, because a follow-up brought them, or because the app
\* recognised a voice it remembers.  A voice nobody named never does.
PeopleAreNamed ==
    [][ \A p \in people' \ people :
          UserPeople \/ UserRelabels \/ FollowUps \/ StartEvents \/ BringIns \/ p \in known ]_vars

\* (11) The app remembers a voice only when the user names it, and
\* forgets one only when the user says so.
KnownIsUsers == [][known' # known => UserRelabels \/ UserForgets]_vars

\* (11) The saved meeting lists everyone on the list and every remote
\* speaker who has a name.
SaveListsPeople ==
    [][ Len(library') > Len(library) =>
          library'[Len(library')].people = people \cup Named ]_vars

\* (11) Renaming a speaker in a saved meeting puts that person on its list,
\* so the meeting is found under the new name.
RenameListsPerson ==
    [][ \A m \in 1..Len(library) : \A i \in 1..Len(library[m].transcript) :
          LET new == library'[m].transcript[i].speaker IN
            (new # library[m].transcript[i].speaker /\ new \in Remote /\ On("people"))
                => m \in {x \in 1..Len(library') : new \in library'[x].people} ]_vars

\* (12)(15) A meeting starts empty, with the people of a calendar event,
\* or as a follow-up: the people of one saved
\* meeting, and notes that are copies of lines that meeting kept as
\* decisions.  (LibraryIsUsers shows the earlier meeting is not changed.)
FollowUpIsACopy ==
    [][ (phase = "idle" /\ phase' # "idle") =>
          \/ notes' = <<>> /\ (people' = {} \/ StartEvents)
          \/ \E m \in 1..Len(library) :
                /\ \/ people' = library[m].people
                   \/ StartEvents /\ library[m].people \subseteq people'
                /\ \A i \in 1..Len(notes') :
                      /\ notes'[i].src = Carried
                      /\ \E j \in 1..Len(library[m].transcript) :
                            LET l == library[m].transcript[j] IN
                              l.keep /\ l.kind # Other /\ l.topic = notes'[i].topic ]_vars

\* (12) Bringing an earlier meeting into an open one only adds.  The
\* notes already written stay as they are, what is added are copies of
\* lines that meeting kept as decisions, and nobody leaves the list.
BringInIsACopy ==
    [][ BringIns =>
          \E m \in 1..Len(library) :
            /\ people \subseteq people' /\ people' \ people \subseteq library[m].people
            /\ Len(notes') >= Len(notes) /\ SubSeq(notes', 1, Len(notes)) = notes
            /\ \A i \in (Len(notes) + 1)..Len(notes') :
                  /\ notes'[i].src = Carried
                  /\ \E j \in 1..Len(library[m].transcript) :
                        LET l == library[m].transcript[j] IN
                          l.keep /\ l.kind # Other /\ l.topic = notes'[i].topic ]_vars

\* (13) Opening or closing the transcript panel changes nothing else.  It
\* closes by itself only when the meeting is saved or closed, or the app
\* restarts.
PanelIsAView ==
    [][ panel' # panel =>
          \/ Crash \/ Save \/ Discard
          \/ UNCHANGED <<durable, facts, pending, shown, ask, summary, sent, editor, inflight, dialog>> ]_vars

\* (6) The live checklist.
\* Every moment, ticked or not, cites a segment that exists and that the checker
\* judged to be about the line - also after the line was edited.
TickGrounded ==
    [][ \A i \in 1..Len(notes') :
          notes'[i].tick > 0
            => /\ notes'[i].tick <= Len(transcript')
               /\ notes'[i].topic \in transcript'[notes'[i].tick].about ]_vars

\* A box the user set or cleared changes only when the user changes it.
UserTickWins ==
    [][ \A i \in 1..Len(notes) :
          (notes[i].yours /\ i <= Len(notes') /\ notes'[i].box # notes[i].box)
            => UserToggles \/ Deliver ]_vars

\* Where the user has decided, the checker says nothing more.
DecidedStaysDecided ==
    [][ Mentions => \A i \in 1..Len(notes) : notes[i].yours => notes'[i] = notes[i] ]_vars

\* Ticking a line keeps its moment: the segment stays cited.
ConfirmKeepsCitation ==
    [][ \A i \in 1..Len(editor) :
          (EdToggles /\ editor[i].box = "open" /\ editor'[i].box = "done")
            => editor'[i].tick = editor[i].tick ]_vars

\* Only the user ticks.  The checker notes a segment beside a line and
\* changes nothing else: no box, no words, not the editor, not what is on
\* its way from it.
Boxed(ns) == [i \in DOMAIN ns |-> ns[i].box]
CheckerOnlyNotes ==
    [][ Mentions => /\ Words(notes') = Words(notes) /\ Boxed(notes') = Boxed(notes)
                       /\ editor' = editor /\ inflight' = inflight ]_vars

\* When an item first came up stays beside it until the user decides.  (With "edit" the user may also move or delete the line.)
MentionsKept ==
    [][ (On("edit") /\ Deliver) \/ \A i \in 1..Len(notes) :
          (notes[i].tick > 0 /\ i <= Len(notes'))
            => notes'[i].tick = notes[i].tick \/ notes'[i].yours ]_vars

(***************************** liveness **********************************)
\* (4) Every key press gets its answer.
LookupAnswered == (pending # NoQuery) ~> (pending = NoQuery)

\* (5) Every summary request is settled, even if the meeting goes on.
SummaryDelivered == (ask # None) ~> (ask = None)

\* The index catches up with every vault change.
IndexCatchesUp == \A n \in NoteIds : (index[n] # vault[n]) ~> (index[n] = vault[n])

\* (7)(8) A stopped meeting never stays stopped: it is saved unless the
\* user resumes it first.  (PhaseOrder
\* shows those are the only two ways out.)
EventuallySaved == (phase = "stopped") ~> (phase # "stopped")

\* (18) Carrying on after a stop marks the place, and only that adds a
\* mark; only saving clears them, into the saved meeting.  A crash keeps
\* them, and the Resume after it marks the place the crash cut off.
PauseMarked ==
    [][ /\ On("pause") /\ phase = "stopped" /\ phase' = "recording" => gaps' = Append(gaps, Len(audio))
        /\ gaps' # gaps => (phase = "stopped" /\ phase' = "recording") \/ (Save /\ gaps' = <<>>) ]_vars

\* (18) The saved meeting has every mark, each at its place in the transcript.
SaveKeepsPauses ==
    [][ Len(library') > Len(library) => library'[Len(library')].gaps = Placed ]_vars

\* (18) Nothing the app does takes a mark out of a saved meeting.
\* (That no meeting goes missing is LibraryIsKept's to say.)
PausesStay ==
    [][ \A m \in 1..Len(library) :
          m <= Len(library') => library'[m].gaps = library[m].gaps ]_vars

\* (19) On a computer too small for the model, written notes come only from
\* the provider or the assistant the user set up: with neither, nothing
\* writes them.
SmallWritesNothing ==
    [][ \A m \in 1..Len(library) :
          /\ On("small")
          /\ library'[m].ai # library[m].ai
          => On("provider") \/ On("assistant") ]_vars

\* (18) Whoever writes the notes, and the assistant reading a meeting, is
\* given its marks with it.
PausesGiven ==
    [][ \A x \in sent' \ sent : x[1] \in {"notes", "read"} => x[4] = library[x[2]].gaps ]_vars

\* (16) Everything typed reaches the core.
TypedArrives == (inflight # <<>>) ~> (inflight = <<>>)
=============================================================================
