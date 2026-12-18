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
(*  20. AN ANSWER WHEN YOU ASK FOR ONE - a key brings up the answers the   *)
(*      folder has to what was just said, however it was worded, as a      *)
(*      short list to pick from.                                           *)
(*      - It takes the whole question: if somebody is talking when the     *)
(*        key is pressed, it waits until they have finished, and only      *)
(*        gives up waiting after a while.                                  *)
(*      - It is never filled before all the talk up to that point is       *)
(*        written out, and nothing said later gets into it.                *)
(*      - It always ends: with a list, which may be empty, or put away.    *)
(*      - Only answers from the folder, only from the last few turns, only *)
(*        while the meeting is recorded, and only when the user asks.      *)
(*      - It and an answer that came up by itself are never up together.   *)
(*      - It changes nothing else: not the notes, not what has come up.    *)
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
(* a link to the answer put in the notes by a key, which is typing (16);   *)
(* which answers of those that fit are listed, and in what order (the app  *)
(* lists a few, best first); that two people can talk at once (the app     *)
(* waits for everybody who was talking when the key was pressed); that a   *)
(* crash loses the list, which here is the same as putting it away; that   *)
(* the key, pressed while a list with answers is up, goes to its next      *)
(* answer and does not look again (the app does less than Seek allows).    *)
(***************************************************************************)
EXTENDS MeetingNotes

VARIABLES
    qa,        \* the folder: what it holds about each question
    hint,      \* the question whose answer has come up, or NoQuery
    offered,   \* the questions whose answers came up in this meeting
    speaking,  \* TRUE while somebody is in the middle of a turn
    seek,      \* the user asked for answers: up to which piece of sound to look, Waiting, or None
    list       \* the answers found for the user, while they are up

CONSTANT Recent   \* how many turns back "just said" reaches
ASSUME Recent \in Nat \ {0}

qvars == <<vars, qa, hint, offered, speaking, seek, list>>

Waiting == None + 1      \* asked for while somebody was talking: the point is not fixed yet
Closed  == [open |-> FALSE, upto |-> 0, found |-> {}]
\* A piece of sound was captured in this step: a turn has ended.
TurnEnds == Len(audio') > Len(audio)
\* What the folder answers of what was said in the last turns up to piece n.
JustSaid(n) == {transcript[i].topic : i \in {j \in 1..Len(transcript) :
                   transcript[j].from <= n /\ transcript[j].from + Recent > n}}
Fits(n) == {t \in JustSaid(n) : qa[t] \in {"written", "quoted"}}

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
    /\ speaking = FALSE /\ seek = None /\ list = Closed

\* Everything the app did before.  An answer that is up goes away when the
\* recording stops; a new meeting starts afresh.
Before ==
    /\ Next
    /\ hint' = IF phase' = phase THEN hint ELSE NoQuery
    /\ offered' = IF phase' = "idle" THEN {} ELSE offered
    /\ UNCHANGED qa
    \* A piece of sound is the turn somebody has just finished.
    /\ TurnEnds => speaking
    /\ speaking' = IF TurnEnds \/ phase' # phase THEN FALSE ELSE speaking
    \* (20) The turn the user was waiting for has ended: look up to there.
    /\ seek' = IF phase' # phase THEN None
               ELSE IF seek = Waiting /\ TurnEnds THEN Len(audio') ELSE seek
    /\ list' = IF phase' # phase THEN Closed ELSE list

(*************************** the app *************************************)
\* (18) The line just transcribed is a question the folder answers.
Offer ==
    /\ phase = "recording" /\ transcript # <<>>
    /\ LET l == transcript[Len(transcript)] IN
         /\ l.kind = Question
         /\ Answered(l.topic)
         /\ l.topic \notin offered
         /\ seek = None /\ ~list.open
         /\ hint' = l.topic
         /\ offered' = offered \cup {l.topic}
    /\ UNCHANGED <<vars, qa, speaking, seek, list>>

\* (18) It has been up long enough, or the user closed it.
PutAway ==
    /\ hint # NoQuery
    /\ hint' = NoQuery
    /\ UNCHANGED <<vars, qa, offered, speaking, seek, list>>

\* (20) All the talk up to the point is written out: show what the folder
\* answers of it.  The app lists a few of those that fit, or none.
Find ==
    /\ seek \in 0..MaxChunks /\ heard >= seek
    /\ \E f \in SUBSET Fits(seek) : list' = [open |-> TRUE, upto |-> seek, found |-> f]
    /\ seek' = None
    /\ UNCHANGED <<vars, qa, hint, offered, speaking>>

\* (20) Nobody finished in the time allowed: look at what there is.
GiveUp ==
    /\ seek = Waiting
    /\ seek' = Len(audio)
    /\ UNCHANGED <<vars, qa, hint, offered, speaking, list>>

(*************************** the world ***********************************)
\* Somebody starts to talk.
Speak ==
    /\ phase = "recording" /\ ~speaking
    /\ speaking' = TRUE
    /\ UNCHANGED <<vars, qa, hint, offered, seek, list>>

\* They stop and it was nothing: a cough, a noise.  No piece of sound comes.
Quiet ==
    /\ speaking
    /\ speaking' = FALSE
    /\ seek' = IF seek = Waiting THEN Len(audio) ELSE seek
    /\ UNCHANGED <<vars, qa, hint, offered, list>>

(*************************** the user ************************************)
\* (20) The key: find me the answer to that.  An answer that came up by
\* itself, or an earlier list, makes way.
Seek ==
    /\ phase = "recording" /\ seek = None
    /\ seek' = IF speaking THEN Waiting ELSE Len(audio)
    /\ list' = Closed /\ hint' = NoQuery
    /\ UNCHANGED <<vars, qa, offered, speaking>>

\* (20) Put it away: while it is still looking, or the list.
Leave ==
    /\ seek # None \/ list.open
    /\ seek' = None /\ list' = Closed
    /\ UNCHANGED <<vars, qa, hint, offered, speaking>>

\* (19) Write, change or remove an entry, in the app or in Obsidian.
EditQa(t, e) ==
    /\ e # qa[t]
    /\ qa' = [qa EXCEPT ![t] = e]
    /\ hint' = IF hint = t /\ e \notin {Written, Quoted} THEN NoQuery ELSE hint
    /\ list' = IF e \in {Written, Quoted} THEN list ELSE [list EXCEPT !.found = @ \ {t}]
    /\ UNCHANGED <<vars, offered, speaking, seek>>

\* (19) Add a question from a saved meeting without an answer.
AddOpen(m, t) ==
    /\ AskedIn(m, t) /\ qa[t] = Missing
    /\ qa' = [qa EXCEPT ![t] = Open]
    /\ UNCHANGED <<vars, hint, offered, speaking, seek, list>>

\* (19) Add one with what was said, also to a question left open earlier.
AddQuoted(m, t) ==
    /\ SaidIn(m, t) /\ ~Answered(t)
    /\ qa' = [qa EXCEPT ![t] = Quoted]
    /\ UNCHANGED <<vars, hint, offered, speaking, seek, list>>

UserQa == \E t \in Topics :
    \/ \E e \in {Missing, Open, Written} : EditQa(t, e)
    \/ \E m \in 1..MaxMeetings : AddOpen(m, t) \/ AddQuoted(m, t)

QNext == Before \/ Offer \/ PutAway \/ UserQa \/ Seek \/ Leave \/ Find \/ GiveUp \/ Speak \/ Quiet
QSpec == QInit /\ [][QNext]_qvars
\* The app must look once it can, stop waiting after a while, and transcribe.
QLive == QSpec /\ WF_qvars(Find) /\ WF_qvars(GiveUp) /\ WF_vars(Transcribe \/ Hush)

-----------------------------------------------------------------------------
QTypeOK ==
    /\ qa \in [Topics -> {Missing, Open, Written, Quoted}]
    /\ hint \in Topics \cup {NoQuery}
    /\ offered \subseteq Topics
    /\ speaking \in BOOLEAN
    /\ seek \in 0..MaxChunks \cup {None, Waiting}
    /\ list \in [open : BOOLEAN, upto : 0..MaxChunks, found : SUBSET Topics]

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

\* (20) The list holds answers from the folder to what was said in the last
\* turns before its point, all of it written out, while the meeting is recorded.
ListIsAnswers ==
    list.open => /\ phase = "recording"
                 /\ list.upto <= heard
                 /\ list.found \subseteq Fits(list.upto)
ListClosedIsEmpty == ~list.open => list = Closed

\* (20) Looking happens only while the meeting is recorded, and the point
\* is never past what was captured.
SeekInRange ==
    seek # None => phase = "recording" /\ (seek = Waiting \/ seek <= Len(audio))

\* (20) The list and an answer that came up by itself are never up together.
OneAtATime == hint # NoQuery => seek = None /\ ~list.open

ListOpens == list'.open /\ ~list.open
\* (20) The list is filled only once the talk up to its point is written
\* out, and for exactly the point that was being looked for.
ListWaitsForTheTalk ==
    [][ ListOpens => seek \in 0..MaxChunks /\ heard >= seek /\ list'.upto = seek /\ seek' = None ]_qvars

\* (20) The point is the end of a turn: where nobody is talking, or where
\* the one who was has just finished.  Only giving up may cut a turn short.
WholeQuestion ==
    [][ (seek' \in 0..MaxChunks /\ seek' # seek) =>
            seek' = Len(audio') /\ (~speaking' \/ GiveUp) ]_qvars

\* (20) Once fixed, the point does not move: what is said later stays out.
PointStays == [][ (seek \in 0..MaxChunks) => (seek' = seek \/ seek' = None) ]_qvars

\* (20) Only the user's key starts it.
SeekIsUsers == [][ seek = None /\ seek' # None => Seek ]_qvars

\* (20) Looking and listing touch nothing else, and never what has come up.
ListIsQuiet ==
    [][ (list' # list \/ (seek' # seek /\ ~TurnEnds)) => UNCHANGED <<vars, offered>> \/ phase' # phase ]_qvars

\* (20) It always ends: a list, or put away.
SeekEnds == (seek # None) ~> (seek = None)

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
