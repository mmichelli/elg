----------------------------- MODULE SharedNote -----------------------------
(***************************************************************************)
(* A saved meeting is a file in the user's vault.  The app shows it on a   *)
(* page where it can be edited, and the user's own editor may have the     *)
(* same file open at the same time.                                        *)
(*                                                                         *)
(* WHAT THE APP PROMISES                                                   *)
(*  21. YOUR EDITOR AND THE APP ON THE SAME NOTE - what another program    *)
(*      does to a saved note is never undone from the app's copy:          *)
(*      - the app writes the file only on top of what it last read or      *)
(*        wrote there itself; when the file changed underneath, the page   *)
(*        is filled from the file again and the user is told;              *)
(*      - a note that was moved, renamed or deleted is not put back;       *)
(*      - whatever is on the page beyond what the file held was typed      *)
(*        there by the user;                                               *)
(*      - an edit typed on the page ends up in the file, or the user has   *)
(*        been told that it did not.                                       *)
(*                                                                         *)
(* A file is modelled as the set of edits it holds.  Edits made on the     *)
(* page and edits made elsewhere are told apart only so that the promises  *)
(* can be written down; the app cannot tell them apart and does not try.   *)
(***************************************************************************)
EXTENDS FiniteSets

CONSTANTS
    Mine,     \* edits the user can make on the app's page
    Theirs    \* edits another program can make to the file

VARIABLES
    there,    \* whether there is a file under the note's name
    file,     \* what the file holds (the last it held, when it is not there)
    open,     \* whether the note is on the page
    page,     \* what the page shows
    known,    \* what the file held when the app last read or wrote it
    told      \* edits the user has been told did not go into the file

vars == <<there, file, open, page, known, told>>

Edits == Mine \cup Theirs

TypeOK ==
    /\ there \in BOOLEAN
    /\ open  \in BOOLEAN
    /\ file  \in SUBSET Edits
    /\ page  \in SUBSET Edits
    /\ known \in SUBSET Edits
    /\ told  \in SUBSET Mine

Init ==
    /\ there = TRUE
    /\ file  = {}
    /\ open  = FALSE
    /\ page  = {}
    /\ known = {}
    /\ told  = {}

(***************************************************************************)
(* The app.                                                                *)
(***************************************************************************)

\* The user opens the note: the page is what the file holds.
Open ==
    /\ ~open
    /\ there
    /\ open'  = TRUE
    /\ page'  = file
    /\ known' = file
    /\ UNCHANGED <<there, file, told>>

\* The user types on the page.
Type(e) ==
    /\ open
    /\ e \notin page
    /\ page' = page \cup {e}
    /\ UNCHANGED <<there, file, open, known, told>>

\* Every edit is written straight away, unless the file is no longer what
\* the app last saw there.
Save ==
    /\ open
    /\ page # known
    /\ IF ~there
         THEN \* Not put back.  The page is closed and the user told.
              /\ open' = FALSE
              /\ told' = told \cup (page \ known)
              /\ UNCHANGED <<there, file, page, known>>
         ELSE IF file # known
           THEN \* Somebody changed it: theirs is read in, and the user told.
                /\ page'  = file
                /\ known' = file
                /\ told'  = told \cup ((page \ known) \ file)
                /\ UNCHANGED <<there, file, open>>
           ELSE /\ file'  = page
                /\ known' = page
                /\ UNCHANGED <<there, open, page, told>>

\* The window comes back to the front: what changed meanwhile is shown.
Refocus ==
    /\ open
    /\ page = known
    /\ there
    /\ file # known
    /\ page'  = file
    /\ known' = file
    /\ UNCHANGED <<there, file, open, told>>

\* The user leaves the note.
Close ==
    /\ open
    /\ page = known
    /\ open' = FALSE
    /\ UNCHANGED <<there, file, page, known, told>>

App == Open \/ (\E e \in Mine : Type(e)) \/ Save \/ Refocus \/ Close

(***************************************************************************)
(* Everything else: the user's editor, a sync program, a file manager.     *)
(***************************************************************************)

OutsideAdd(e) ==
    /\ there
    /\ e \notin file
    /\ file' = file \cup {e}
    /\ UNCHANGED <<there, open, page, known, told>>

\* Another program may take out anything, also what was typed in the app.
OutsideErase(e) ==
    /\ there
    /\ e \in file
    /\ file' = file \ {e}
    /\ UNCHANGED <<there, open, page, known, told>>

OutsideRemove ==
    /\ there
    /\ there' = FALSE
    /\ UNCHANGED <<file, open, page, known, told>>

\* A file appears under the name again: moved back, or a new one.
OutsideCreate ==
    /\ ~there
    /\ there' = TRUE
    /\ file' \in SUBSET Theirs
    /\ UNCHANGED <<open, page, known, told>>

Outside ==
    \/ \E e \in Theirs : OutsideAdd(e)
    \/ \E e \in Edits : OutsideErase(e)
    \/ OutsideRemove
    \/ OutsideCreate

Next == App \/ Outside

\* The app does not leave an edit unwritten: saving is not put off for ever.
Spec == Init /\ [][Next]_vars /\ WF_vars(Save)

(***************************************************************************)
(* The promises.                                                           *)
(***************************************************************************)

\* What the page has beyond what the app saw in the file, the user typed there.
PageIsKnownPlusMine ==
    open => /\ known \subseteq page
            /\ (page \ known) \subseteq Mine

\* The app writes only on top of what it has seen, and then only the page.
WritesOnlyOnWhatItSaw ==
    [][(App /\ file' # file) => (there /\ file = known /\ file' = page)]_vars

\* So nothing another program put there is taken out by the app...
TheirsIsKept ==
    [][App => (file \cap Theirs) \subseteq file']_vars

\* ...nothing another program took out is put back from an old copy...
ErasedStaysErased ==
    [][App => file' \subseteq (file \cup Mine)]_vars

\* ...and a note that is gone is not put back, nor one that is there taken away.
NeverPutBack ==
    [][App => there' = there]_vars

\* An edit typed on the page gets into the file, or the user is told it did not.
Unwritten == IF open THEN page \ known ELSE {}
TypedIsWrittenOrTold ==
    \A e \in Mine : (e \in Unwritten) ~> (e \notin Unwritten)
ToldWhenDropped ==
    [][\A e \in Mine : (e \in Unwritten /\ e \notin Unwritten' /\ e \notin file') => e \in told']_vars

=============================================================================
