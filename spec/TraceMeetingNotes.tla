------------------------- MODULE TraceMeetingNotes -------------------------
(***************************************************************************)
(* Checks a recorded run of the real app against MeetingNotes.             *)
(*                                                                         *)
(* The app's core writes what the spec can see after every change          *)
(* (ELG_TRACE, crates/core/src/trace.rs): the phase, each notepad    *)
(* line's words, box, tick and owner, and each transcript segment.         *)
(* trace.py turns that file into TraceData.tla.  A run is accepted when    *)
(* steps of MeetingNotes - and only those, each kind of recorded change    *)
(* allowing only the spec actions that could have made it - lead from each *)
(* recorded state to the next.  The spec's properties are checked on every *)
(* step on the way, so a run the spec forbids is caught twice over.        *)
(*                                                                         *)
(* What the record does not show (the editor, what is on its way to the    *)
(* core, the vault, the speakers) is left for TLC to choose; whatever it   *)
(* chooses has to be possible in the spec.                                 *)
(***************************************************************************)
EXTENDS MeetingNotes, TraceData, TLC

CONSTANTS
    Silent,   \* the most spec steps one recorded change may take
    Goal      \* how many log entries trace.py asks TLC to match

VARIABLES
    l,      \* how many entries of the log have been matched
    k       \* spec steps taken since the last match (bounded by Silent)

\* What the recorder writes of the spec's state.
Seen == [phase |-> phase, captured |-> Len(audio), answered |-> heard,
         notes |-> [i \in 1..Len(notes) |->
                      [w |-> notes[i].topic, box |-> notes[i].box,
                       tick |-> notes[i].tick, yours |-> notes[i].yours]],
         transcript |-> [i \in 1..Len(transcript) |->
                      [w |-> transcript[i].topic, chan |-> transcript[i].chan,
                       keep |-> transcript[i].keep]]]
State(e) == [phase |-> e.phase, captured |-> e.captured, answered |-> e.answered,
             notes |-> e.notes, transcript |-> e.transcript]

\* The checker's real judgements stand in for the model's (A9): a segment
\* may be about what the checker said it is about.
TraceJudged(t) == IF \E j \in DOMAIN Judgements : Judgements[j].w = t
                  THEN {Judgements[j].about : j \in {i \in DOMAIN Judgements : Judgements[i].w = t}}
                  ELSE {{}}

\* The words a notes entry ends with: the only words typing could have
\* been heading for.
Target(e) == {e.notes[i].w : i \in DOMAIN e.notes}

\* Typing is searched for only along the way to the recorded notes: the
\* editor's lines stay in the recorded order (a subsequence of them), a line
\* is deleted only while they are not, and a box is flipped only to a value
\* the record shows for that line.  This prunes the search, not the spec:
\* every step taken is still a step of MeetingNotes.
RECURSIVE Sub(_, _)
Sub(a, b) == IF a = <<>> THEN TRUE ELSE IF b = <<>> THEN FALSE
             ELSE IF Head(a) = Head(b) THEN Sub(Tail(a), Tail(b)) ELSE Sub(a, Tail(b))
Lines(ed) == [i \in DOMAIN ed |-> ed[i].topic]
Fits(ed, e) == Sub(Lines(ed), [i \in DOMAIN e.notes |-> e.notes[i].w])
BoxesOf(t, e) == {e.notes[i].box : i \in {j \in DOMAIN e.notes : e.notes[j].w = t}}

\* Capture the next chunk of the meeting.  e.audio is every chunk the
\* meeting captured, each as its answer later in the record shows it
\* (answers come in the order the pieces were announced).  The core counts a
\* chunk when the engine announces it, or at the stop for speech that had
\* begun and was not announced yet: "captured" is the spec's Len(audio).
Captures(e) == Len(audio) < e.captured /\ Capture(e.audio[Len(audio) + 1])

\* The spec actions each kind of recorded change may consist of.
Typing(e) ==
    \/ Adopt \/ Deliver
    \/ \E i \in 1..MaxNotes + 1, t \in Target(e), b \in Boxes :
          b \in BoxesOf(t, e) /\ EdInsert(i, t, b) /\ Fits(editor', e)
    \/ \E i \in 1..MaxNotes, t \in Target(e) : EdRewrite(i, t) /\ Fits(editor', e)
    \/ \E i \in 1..MaxNotes : ~Fits(editor, e) /\ EdDelete(i)
    \/ \E i \in 1..MaxNotes : EdToggle(i) /\ editor'[i].box \in BoxesOf(editor[i].topic, e)
    \/ \E i \in 1..MaxNotes : EdDismiss(i)

Allowed(e) ==
    CASE e.ev = "start"   -> Start
      [] e.ev = "prepare" -> Prepare
      [] e.ev = "begin"   -> Begin
      [] e.ev = "discard" -> Discard
      \* speech in progress at the stop was captured before it
      [] e.ev = "stop"    -> Stop \/ Mentions \/ Captures(e)
      [] e.ev = "resume"  -> Resume
      [] e.ev = "heard"   -> Captures(e)
      [] e.ev = "segment" -> Transcribe
      [] e.ev = "nothing" -> Hush
      [] e.ev = "notes"   -> Typing(e)
      [] e.ev = "tick"    -> Mentions
      [] e.ev = "line"    -> Mentions
      [] e.ev = "keep"    -> UserDrops
      [] e.ev = "save"    -> Save
      [] e.ev \in {"crash", "init"} -> Crash
      [] OTHER            -> FALSE      \* a change the spec has no action for

TraceInit ==
    /\ Init
    /\ Log[1].ev = "init" /\ Seen = State(Log[1])
    /\ l = 1 /\ k = 0

TraceNext ==
    /\ l < Len(Log)
    /\ LET e == Log[l + 1] IN
         \/ \* a record that changed nothing the spec sees: a judgement, who is
            \* talking, the announcement of a piece already counted at the stop,
            \* the meeting's mode chosen while it waits (its chunks carry it)
            /\ State(e) = Seen /\ e.ev \in {"tick", "talking", "heard"} \cup (IF e.phase = "ready" THEN {"room"} ELSE {})
            /\ l' = l + 1 /\ k' = 0 /\ UNCHANGED vars
         \/ /\ Allowed(e)
            /\ IF Seen' = State(e) THEN l' = l + 1 /\ k' = 0
                                   ELSE l' = l /\ k' = k + 1

TraceSpec == TraceInit /\ [][TraceNext]_<<vars, l, k>>

\* A search no deeper than Silent spec steps per recorded change.
Bounded == k <= Silent

\* trace.py asks: can the first Goal entries be matched?  A violation of
\* this invariant is the answer yes.
NotYet == l < Goal
=============================================================================
