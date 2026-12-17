----------------------------- MODULE Questions -----------------------------
(***************************************************************************)
(* Questions and answers, on top of MeetingNotes: everything promised      *)
(* there still holds (StillTheSameApp).                                    *)
(*                                                                         *)
(* A folder in the vault holds questions and their answers.  A file is one *)
(* answer, with the question in its metadata in as many wordings as the    *)
(* user likes; or it holds several, each a heading that ends in "?".       *)
(*                                                                         *)
(* WHAT THE APP PROMISES                                                   *)
(*  18. AN ANSWER WHEN IT IS ASKED FOR - when somebody asks a question in  *)
(*      the meeting that the folder answers, the answer may come up by     *)
(*      itself.  It stays quiet:                                           *)
(*      - only an answer from the folder comes up, never another note;     *)
(*      - only for the question just asked, and one at a time;             *)
(*      - the same one at most once in a meeting, also after a crash;      *)
(*      - only while the meeting is recorded, and it goes away by itself;  *)
(*      - it changes nothing else: not the notes, not the keyboard.        *)
(*      The folder is part of the vault, so a lookup (4) finds every       *)
(*      answer at any time, whether or not it came up.                     *)
(*  19. THE FOLDER IS YOURS - after a meeting, its questions are listed    *)
(*      with what was said in answer.  One goes into the folder only when  *)
(*      the user adds it, with or without an answer.  What was said is a   *)
(*      quote from lines the user has not dropped.  Adding from a meeting  *)
(*      never replaces an answer that is already there; only the user's    *)
(*      own editing does.                                                  *)
(*                                                                         *)
(* ASSUMED, as A4 does for the other models: which questions mean the same *)
(* and what is small talk is a model's judgement.  Here two questions are  *)
(* the same when their topic is.  How often it is wrong is measured, not   *)
(* proved.                                                                 *)
(*                                                                         *)
(* NOT MODELLED: how long an answer stays up; the text of an answer beyond *)
(* where it came from; that the app creates the folder only when asked to; *)
(* a link to the answer put in the notes by a key, which is typing (16).   *)
(***************************************************************************)
EXTENDS MeetingNotes

VARIABLES
    qa,        \* the folder: what it holds about each question
    hint,      \* the question whose answer has come up, or NoQuery
    offered    \* the questions whose answers came up in this meeting

qvars == <<vars, qa, hint, offered>>

Question == "question"
ASSUME Question \in Kinds

Missing == "missing"     \* not in the folder
Open    == "open"        \* a question nobody has answered yet
Written == "written"     \* an answer the user wrote
Quoted  == "quoted"      \* an answer taken from what was said in a meeting
Answered(t) == qa[t] \in {Written, Quoted}

\* What a saved meeting offers to add: the questions asked in it, and what
\* was said about one after it was asked.
AskedIn(m, t) ==
    m \in 1..Len(library) /\ \E i \in 1..Len(library[m].transcript) :
        LET q == library[m].transcript[i] IN q.kind = Question /\ q.topic = t /\ q.keep
SaidIn(m, t) ==
    m \in 1..Len(library) /\ \E i, j \in 1..Len(library[m].transcript) :
        LET q == library[m].transcript[i]
            a == library[m].transcript[j]
        IN  /\ i < j
            /\ q.kind = Question /\ q.topic = t /\ q.keep
            /\ a.kind # Question /\ a.topic = t /\ a.keep

QInit ==
    /\ Init
    /\ qa \in [Topics -> {Missing, Open, Written}]
    /\ hint = NoQuery /\ offered = {}

\* Everything the app did before.  An answer that is up goes away when the
\* recording stops; a new meeting starts afresh.
Before ==
    /\ Next
    /\ hint' = IF phase' = phase THEN hint ELSE NoQuery
    /\ offered' = IF phase' = "idle" THEN {} ELSE offered
    /\ UNCHANGED qa

(*************************** the app *************************************)
\* (18) The line just transcribed is a question the folder answers.
Offer ==
    /\ phase = "recording" /\ transcript # <<>>
    /\ LET l == transcript[Len(transcript)] IN
         /\ l.kind = Question
         /\ Answered(l.topic)
         /\ l.topic \notin offered
         /\ hint' = l.topic
         /\ offered' = offered \cup {l.topic}
    /\ UNCHANGED <<vars, qa>>

\* (18) It has been up long enough, or the user closed it.
PutAway ==
    /\ hint # NoQuery
    /\ hint' = NoQuery
    /\ UNCHANGED <<vars, qa, offered>>

(*************************** the user ************************************)
\* (19) Write, change or remove an entry, in the app or in Obsidian.
EditQa(t, e) ==
    /\ e # qa[t]
    /\ qa' = [qa EXCEPT ![t] = e]
    /\ hint' = IF hint = t /\ e \notin {Written, Quoted} THEN NoQuery ELSE hint
    /\ UNCHANGED <<vars, offered>>

\* (19) Add a question from a saved meeting without an answer.
AddOpen(m, t) ==
    /\ AskedIn(m, t) /\ qa[t] = Missing
    /\ qa' = [qa EXCEPT ![t] = Open]
    /\ UNCHANGED <<vars, hint, offered>>

\* (19) Add one with what was said, also to a question left open earlier.
AddQuoted(m, t) ==
    /\ SaidIn(m, t) /\ ~Answered(t)
    /\ qa' = [qa EXCEPT ![t] = Quoted]
    /\ UNCHANGED <<vars, hint, offered>>

UserQa == \E t \in Topics :
    \/ \E e \in {Missing, Open, Written} : EditQa(t, e)
    \/ \E m \in 1..MaxMeetings : AddOpen(m, t) \/ AddQuoted(m, t)

QNext == Before \/ Offer \/ PutAway \/ UserQa
QSpec == QInit /\ [][QNext]_qvars

-----------------------------------------------------------------------------
QTypeOK ==
    /\ qa \in [Topics -> {Missing, Open, Written, Quoted}]
    /\ hint \in Topics \cup {NoQuery}
    /\ offered \subseteq Topics

\* (18) What is up is an answer the folder holds, to something that was
\* asked in this meeting, while it is recorded.
HintIsAnAnswer ==
    hint # NoQuery =>
        /\ Answered(hint)
        /\ phase = "recording"
        /\ \E i \in 1..Len(transcript) : transcript[i].kind = Question /\ transcript[i].topic = hint

Appears == hint' # hint /\ hint' # NoQuery

\* (18) An answer comes up for the question just asked, not for an old one.
HintIsTimely ==
    [][ Appears => /\ transcript[Len(transcript)].kind = Question
                   /\ transcript[Len(transcript)].topic = hint' ]_qvars

\* (18) At most once in a meeting, whatever happens in between.
HintOnce == [][ Appears => hint' \notin offered /\ hint' \in offered' ]_qvars
OfferedIsKept == [][ offered \subseteq offered' \/ phase' = "idle" ]_qvars

\* (18) Coming up and going away touch nothing else.
HintIsQuiet ==
    [][ hint' # hint => UNCHANGED vars \/ (phase' # phase /\ hint' = NoQuery) ]_qvars

\* (19) The folder changes only when the user does it.
QaIsUsers == [][ qa' # qa => UserQa ]_qvars

\* (19) A quote comes from a saved meeting, and never replaces an answer.
QuotesOnlyFill ==
    [][ \A t \in Topics : (qa'[t] = Quoted /\ qa[t] # Quoted) =>
          ~Answered(t) /\ \E m \in 1..Len(library) : SaidIn(m, t) ]_qvars

\* Nothing here makes the app do what MeetingNotes does not allow.
StillTheSameApp == [][Next]_vars

\* Model checking only: lookups, summaries on request and the panel are
\* checked in the other configurations and left out here.
Focus == pending = NoQuery /\ shown = NoAnswer /\ ask = None /\ summary = None /\ ~panel /\ ~dialog
=============================================================================
