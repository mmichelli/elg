------------------------------- MODULE Trouble -------------------------------
(***************************************************************************)
(* One meeting, and everything around the app going wrong while it is      *)
(* held and saved: the app dies at any moment, the folder with the app's   *)
(* own files or the vault stops taking writes and starts again, the file   *)
(* the open meeting is kept in is damaged, the part that listens stops by  *)
(* itself, and other notes appear in the vault under the name a save had   *)
(* picked.                                                                 *)
(*                                                                         *)
(* WHAT THE APP PROMISES                                                   *)
(*  22. ONE MEETING, ONE NOTE - a save writes two files and then forgets   *)
(*      the meeting.  Cut short anywhere, it is finished later under the   *)
(*      name it had chosen, not started over under another:                *)
(*      - a meeting never becomes two notes, as long as the name could be  *)
(*        written down when it was chosen;                                 *)
(*      - a note that is already saved is not written again, so what the   *)
(*        user did in it since stays;                                      *)
(*      - a note or a transcript that is not this meeting's is never       *)
(*        written over, whatever name it has;                              *)
(*      - the meeting is forgotten only once its note is in the vault.     *)
(*  23. NOTHING HEARD IS DROPPED - what is kept of the open meeting is     *)
(*      never less than was kept before, the saved note holds all of it,   *)
(*      and a meeting file that cannot be read is put aside, not deleted.  *)
(*  24. A SAVE THAT FAILED IS TRIED AGAIN - once the vault takes writes    *)
(*      and the app is left running, a stopped meeting gets saved.         *)
(*  25. LISTENING THAT STOPS BY ITSELF - is started again, a few times;    *)
(*      after that the user is told.  Nothing listens outside a meeting.   *)
(*                                                                         *)
(* Left out: resuming a stopped meeting, which the main module covers.     *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Names,      \* file names a save can pick, e.g. "Title", "Title (2)"
    MaxLines,   \* bound on what is said                 (model checking only)
    MaxTries,   \* how often listening is started again
    MaxFlips    \* bound on the disks changing their mind (model checking only)

NoName == "no name"

VARIABLES
    \* ---- the app, while it runs ----
    up,        \* whether the app is running
    phase,     \* "idle", "recording", "stopped"
    heard,     \* lines of the meeting in memory
    name,      \* the name a save has chosen, or NoName
    step,      \* how far the save has come: "none", "named", "said", "written"
    engine,    \* the part that listens: "off", "on", "dead"
    tries,     \* how often it has been started again in this meeting
    warned,    \* whether the user has been told it stays off
    \* ---- the app's own folder ----
    cur,       \* the open meeting's file: "none", "meeting", "garbled"
    curLines,  \* lines in it
    curName,   \* the chosen name in it
    aside,     \* whether an unreadable file has been put aside
    dataOk,    \* whether that folder takes writes
    \* ---- the vault ----
    notes,     \* per name: "none", "ours", "edited" (ours, worked in since), "other"
    said,      \* per name, the transcript: "none", "ours", "other"
    noteLines, \* lines in our note
    vaultOk,   \* whether the vault takes writes
    \* ---- for the promises and the bounds only ----
    began,     \* the meeting has been started
    unnamed,   \* a name was chosen that could not be written down
    kept,      \* the most lines the meeting file has held
    flips

app   == <<up, phase, heard, name, step, engine, tries, warned>>
data  == <<cur, curLines, curName, aside, dataOk>>
vlt   == <<notes, said, noteLines, vaultOk>>
ghost == <<began, unnamed, kept, flips>>
vars  == <<app, data, vlt, ghost>>

TypeOK ==
    /\ up \in BOOLEAN /\ phase \in {"idle", "recording", "stopped"}
    /\ heard \in 0..MaxLines /\ name \in Names \cup {NoName}
    /\ step \in {"none", "named", "said", "written"}
    /\ engine \in {"off", "on", "dead"} /\ tries \in 0..MaxTries /\ warned \in BOOLEAN
    /\ cur \in {"none", "meeting", "garbled"} /\ curLines \in 0..MaxLines
    /\ curName \in Names \cup {NoName} /\ aside \in BOOLEAN /\ dataOk \in BOOLEAN
    /\ notes \in [Names -> {"none", "ours", "edited", "other"}]
    /\ said \in [Names -> {"none", "ours", "other"}]
    /\ noteLines \in 0..MaxLines /\ vaultOk \in BOOLEAN
    /\ began \in BOOLEAN /\ unnamed \in BOOLEAN /\ kept \in 0..MaxLines /\ flips \in 0..MaxFlips

Init ==
    /\ up = TRUE /\ phase = "idle" /\ heard = 0 /\ name = NoName /\ step = "none"
    /\ engine = "off" /\ tries = 0 /\ warned = FALSE
    /\ cur = "none" /\ curLines = 0 /\ curName = NoName /\ aside = FALSE /\ dataOk = TRUE
    /\ notes = [n \in Names |-> "none"] /\ said = [n \in Names |-> "none"]
    /\ noteLines = 0 /\ vaultOk = TRUE
    /\ began = FALSE /\ unnamed = FALSE /\ kept = 0 /\ flips = 0

\* The open meeting is written to its file after every change, when the folder takes it.
Persist(lines, chosen) ==
    IF dataOk THEN /\ cur' = "meeting" /\ curLines' = lines /\ curName' = chosen
                   /\ kept' = IF lines > kept THEN lines ELSE kept
              ELSE UNCHANGED <<cur, curLines, curName, kept>>

Ours(n) == notes[n] \in {"ours", "edited"}

(***************************************************************************)
(* Holding the meeting.                                                    *)
(***************************************************************************)

Start ==
    /\ up /\ phase = "idle" /\ ~began /\ cur # "garbled"
    /\ phase' = "recording" /\ heard' = 0 /\ engine' = "on" /\ tries' = 0 /\ warned' = FALSE
    /\ began' = TRUE
    /\ Persist(0, NoName)
    /\ UNCHANGED <<up, name, step, aside, dataOk, vlt, unnamed, flips>>

Hear ==
    /\ up /\ phase = "recording" /\ engine = "on" /\ heard < MaxLines
    /\ heard' = heard + 1
    /\ Persist(heard + 1, name)
    /\ UNCHANGED <<up, phase, name, step, engine, tries, warned, aside, dataOk, vlt, began, unnamed, flips>>

\* The part that listens stops by itself.
EngineDies ==
    /\ engine = "on"
    /\ engine' = "dead"
    /\ UNCHANGED <<up, phase, heard, name, step, tries, warned, data, vlt, ghost>>

EngineAgain ==
    /\ up /\ phase = "recording" /\ engine = "dead" /\ tries < MaxTries
    /\ engine' = "on" /\ tries' = tries + 1
    /\ UNCHANGED <<up, phase, heard, name, step, warned, data, vlt, ghost>>

EngineGivenUp ==
    /\ up /\ phase = "recording" /\ engine = "dead" /\ tries = MaxTries /\ ~warned
    /\ warned' = TRUE
    /\ UNCHANGED <<up, phase, heard, name, step, engine, tries, data, vlt, ghost>>

\* Stop always stops, whether or not it can be written down.
Stop ==
    /\ up /\ phase = "recording"
    /\ phase' = "stopped" /\ engine' = "off"
    /\ Persist(heard, name)
    /\ UNCHANGED <<up, heard, name, step, tries, warned, aside, dataOk, vlt, began, unnamed, flips>>

(***************************************************************************)
(* Saving, a step at a time: anything may happen in between.               *)
(***************************************************************************)

Free(n) == notes[n] = "none" /\ said[n] = "none"

\* What stands under a name is told to be ours by the transcript, which the user does not edit.
ChooseName ==
    /\ up /\ phase = "stopped" /\ step = "none" /\ vaultOk
    /\ IF name # NoName /\ Ours(name) /\ said[name] = "ours"
         THEN \* Already saved: not written again.
              /\ step' = "written"
              /\ UNCHANGED <<name, cur, curLines, curName, kept, unnamed>>
         ELSE IF name # NoName /\ notes[name] = "none" /\ said[name] \in {"none", "ours"}
           THEN \* The save got as far as the name, or the transcript: it goes on.
                /\ step' = "named"
                /\ UNCHANGED <<name, cur, curLines, curName, kept, unnamed>>
           ELSE \E n \in Names :
                /\ Free(n)
                /\ name' = n /\ step' = "named"
                /\ Persist(heard, n)
                /\ unnamed' = (unnamed \/ ~dataOk)
    /\ UNCHANGED <<up, phase, heard, engine, tries, warned, aside, dataOk, vlt, began, flips>>

\* Both files are made as new files.  When another program took the name since it was
\* chosen, theirs stays, and another name is chosen.
BackOff ==
    /\ step' = "none" /\ name' = NoName
    /\ UNCHANGED <<up, phase, heard, engine, tries, warned, data, vlt, ghost>>

WriteSaid ==
    /\ up /\ phase = "stopped" /\ step = "named" /\ vaultOk
    /\ IF notes[name] = "other" \/ said[name] = "other"
         THEN BackOff
         ELSE /\ said' = [said EXCEPT ![name] = "ours"]
              /\ step' = "said"
              /\ UNCHANGED <<up, phase, heard, name, engine, tries, warned, data, notes, noteLines, vaultOk, ghost>>

WriteNote ==
    /\ up /\ phase = "stopped" /\ step = "said" /\ vaultOk
    /\ IF notes[name] = "other"
         THEN \* Our transcript, written a moment ago, is taken away again.
              /\ said' = [said EXCEPT ![name] = "none"]
              /\ step' = "none" /\ name' = NoName
              /\ UNCHANGED <<up, phase, heard, engine, tries, warned, data, notes, noteLines, vaultOk, ghost>>
         ELSE /\ notes' = [notes EXCEPT ![name] = "ours"]
              /\ noteLines' = heard
              /\ step' = "written"
              /\ UNCHANGED <<up, phase, heard, name, engine, tries, warned, data, said, vaultOk, ghost>>

\* The vault said no in the middle: the meeting stays open, and the name with it.
SaveFails ==
    /\ up /\ phase = "stopped" /\ step \in {"named", "said"} /\ ~vaultOk
    /\ step' = "none"
    /\ UNCHANGED <<up, phase, heard, name, engine, tries, warned, data, vlt, ghost>>

\* Saved: the meeting is forgotten, in memory at once and on disk when the folder takes it.
Forget ==
    /\ up /\ phase = "stopped" /\ step = "written"
    /\ phase' = "idle" /\ heard' = 0 /\ name' = NoName /\ step' = "none"
    /\ IF dataOk THEN cur' = "none" /\ curLines' = 0 /\ curName' = NoName
                 ELSE UNCHANGED <<cur, curLines, curName>>
    /\ UNCHANGED <<up, engine, tries, warned, aside, dataOk, vlt, ghost>>

App == Start \/ Hear \/ EngineAgain \/ EngineGivenUp \/ Stop
       \/ ChooseName \/ WriteSaid \/ WriteNote \/ SaveFails \/ Forget

(***************************************************************************)
(* Opening the app again.                                                  *)
(***************************************************************************)

Reopen ==
    /\ ~up
    /\ up' = TRUE /\ step' = "none" /\ engine' = "off" /\ tries' = 0 /\ warned' = FALSE
    /\ IF cur = "meeting"
         THEN \* A meeting that was open comes back stopped, with all that was kept.
              /\ phase' = "stopped" /\ heard' = curLines /\ name' = curName
              /\ UNCHANGED <<cur, curLines, curName, aside>>
         ELSE /\ phase' = "idle" /\ heard' = 0 /\ name' = NoName
              /\ IF cur = "garbled" /\ dataOk
                   THEN cur' = "none" /\ aside' = TRUE /\ UNCHANGED <<curLines, curName>>
                   ELSE UNCHANGED <<cur, curLines, curName, aside>>
    /\ UNCHANGED <<dataOk, vlt, ghost>>

(***************************************************************************)
(* Everything that is not the app.                                         *)
(***************************************************************************)

Crash ==
    /\ up
    /\ up' = FALSE /\ phase' = "idle" /\ heard' = 0 /\ name' = NoName /\ step' = "none"
    /\ engine' = "off" /\ tries' = 0 /\ warned' = FALSE
    /\ UNCHANGED <<data, vlt, ghost>>

Garble ==
    /\ ~up /\ cur = "meeting"
    /\ cur' = "garbled"
    /\ UNCHANGED <<app, curLines, curName, aside, dataOk, vlt, ghost>>

DataFlips ==
    /\ flips < MaxFlips
    /\ dataOk' = ~dataOk /\ flips' = flips + 1
    /\ UNCHANGED <<app, cur, curLines, curName, aside, vlt, began, unnamed, kept>>

VaultFlips ==
    /\ flips < MaxFlips
    /\ vaultOk' = ~vaultOk /\ flips' = flips + 1
    /\ UNCHANGED <<app, data, notes, said, noteLines, began, unnamed, kept>>

\* The user works in the saved note.
UserEdits(n) ==
    /\ notes[n] = "ours"
    /\ notes' = [notes EXCEPT ![n] = "edited"]
    /\ UNCHANGED <<app, data, said, noteLines, vaultOk, ghost>>

\* A note of the user's own, or the transcript of a note they filed elsewhere, under a name.
\* (Names never run out in the app: here one is always left for the meeting.)
OtherAppears(n) ==
    /\ notes[n] = "none"
    /\ Cardinality({m \in Names : notes[m] = "other" \/ said[m] = "other"}) < Cardinality(Names) - 1
    /\ \/ notes' = [notes EXCEPT ![n] = "other"] /\ UNCHANGED said
       \/ said[n] = "none" /\ said' = [said EXCEPT ![n] = "other"] /\ UNCHANGED notes
    /\ UNCHANGED <<app, data, noteLines, vaultOk, ghost>>

World == EngineDies \/ Crash \/ Garble \/ DataFlips \/ VaultFlips
         \/ (\E n \in Names : UserEdits(n) \/ OtherAppears(n))

Next == App \/ Reopen \/ World

Spec == Init /\ [][Next]_vars
        /\ WF_vars(ChooseName) /\ WF_vars(WriteSaid) /\ WF_vars(WriteNote) /\ WF_vars(Forget)
        /\ WF_vars(SaveFails) /\ WF_vars(EngineAgain) /\ WF_vars(EngineGivenUp)

(***************************************************************************)
(* The promises.                                                           *)
(***************************************************************************)

\* 22. One meeting, one note.
OneMeetingOneNote == ~unnamed => Cardinality({n \in Names : Ours(n)}) <= 1

NotOursIsNotTouched ==
    [][\A n \in Names : /\ notes[n] = "other" => notes'[n] = "other"
                        /\ said[n] = "other" => said'[n] = "other"]_vars

SavedIsNotWrittenAgain ==
    [][\A n \in Names : notes[n] = "edited" => notes'[n] = "edited"]_vars

ForgottenOnlyWhenSaved ==
    [][(cur = "meeting" /\ cur' = "none") => \E n \in Names : Ours(n)]_vars

\* 23. Nothing heard is dropped.
KeptOnlyGrows ==
    [][(cur = "meeting" /\ cur' = "meeting") => curLines' >= curLines]_vars

SavedHoldsWhatWasKept ==
    (\E n \in Names : Ours(n)) => noteLines >= kept

UnreadableIsPutAside ==
    [][(cur = "garbled" /\ cur' # "garbled") => aside']_vars

\* 24. A save that failed is tried again.
\* (As long as a name is left to save under, which in the app there always is.)
SavedInTheEnd ==
    <>[](up /\ vaultOk /\ phase # "recording" /\ \E n \in Names : Free(n)) => <>[](phase = "idle")

\* 25. Listening that stops by itself.
ListensOnlyInAMeeting == engine # "off" => (up /\ phase = "recording")

ToldWhenItStaysOff ==
    (engine = "dead" /\ tries = MaxTries) ~> (warned \/ engine # "dead")

=============================================================================
