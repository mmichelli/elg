-------------------------------- MODULE Page --------------------------------
(***************************************************************************)
(* The key that puts what was said on the page, on top of Questions:       *)
(* everything promised there still holds (StillAnswers).                   *)
(*                                                                         *)
(* You write down what you need to know.  When you hear it, a key puts it  *)
(* there: what somebody said, word for word, with who and when.            *)
(*                                                                         *)
(* WHAT THE APP PROMISES                                                   *)
(*  21. WHAT WAS SAID, WHERE YOU ASK FOR IT - on a line that asks          *)
(*      something, a key lists a few things people said, to pick from.  On *)
(*      any other line it adds the last thing said, and pressed again it   *)
(*      takes the thing said before that instead.                          *)
(*      - Nothing is added unless the user pressed the key or picked.      *)
(*      - It is always a quote: a line of this meeting's transcript, never *)
(*        one the user has dropped, and never a rewritten answer.          *)
(*      - A question is never offered as its own answer.                    *)
(*      - While the meeting runs, the last thing said is always in the     *)
(*        list: you press the key when you have just heard it.             *)
(*      - It waits until the one who is talking has finished, and until    *)
(*        what they said is written out.  Nothing said later gets in.      *)
(*      - Once the list is up, nothing in it moves or goes, unless the     *)
(*        user drops that line.  More may come below.                      *)
(*      - It always ends: with a list, a quote, or nothing.                *)
(*      - It and the answers of (18) and (20) are never up together.       *)
(*  22. AN AI HELPS ONLY WHEN YOU ASK - this is the fifth exception to     *)
(*      (2), (e).  It is off until the user turns it on.  Then the         *)
(*      key on a question sends the provider of (2a) that question and     *)
(*      some of what was said in this meeting, once.  Never a dropped      *)
(*      line, another meeting, or audio.  What comes back only points at a *)
(*      line that was sent; it can add that line to the list, and nothing  *)
(*      to the page.  Turned off, an answer on its way is thrown away.     *)
(*                                                                         *)
(* NOT MODELLED: that the lines sent are few (the app sends at most five   *)
(* parts of the meeting); which lines fit a question, and in what order (a *)
(* model's judgement, as in A4: how often it is wrong is measured); that   *)
(* the last thing said is called "Just now" only while it is; that a       *)
(* line too short to say anything is passed over; that a long line is cut  *)
(* at the end of a sentence; how long the list stays; undo, which is the   *)
(* editor's; where on the page a quote goes when its line has moved; that  *)
(* the key also works on a saved meeting, by the same rules, on the        *)
(* transcript of that meeting; that the switch goes off when the provider  *)
(* is changed; and that a crash puts a list away.                          *)
(***************************************************************************)
EXTENDS Questions

VARIABLES
    want,    \* what the user pressed the key for, and up to where to look
    rows,    \* the list, while it is up
    kept,    \* the quotes on the page
    ai,      \* TRUE while the user lets the provider help
    asking,  \* what was sent and is not answered yet, or NoAsk
    told     \* everything the provider was ever sent through this key

pvars == <<qvars, want, rows, kept, ai, asking, told>>

Plain    == "plain"      \* the key on a line that asks nothing
NoWant   == [on |-> NoQuery, upto |-> None]
NoRows   == [on |-> NoQuery, upto |-> 0, segs |-> {}]
NoAsk    == [on |-> NoQuery, segs |-> {}]
Up       == rows.on # NoQuery
Wanted   == want.on # NoQuery
ASSUME Plain \notin Topics \cup {NoQuery}

Open2    == phase \in {"recording", "stopped"}
\* What can be quoted: what was said up to piece n, without what was dropped.
Quotable(n) == {i \in 1..Len(transcript) : transcript[i].from <= n /\ transcript[i].keep}
\* For a question, without anybody asking it.
Offered(t, n) == {i \in Quotable(n) : ~(transcript[i].kind = Question /\ transcript[i].topic = t)}
HasLast(s, all) == \A i \in all : (\A j \in all : j <= i) => i \in s

PInit ==
    /\ QInit
    /\ want = NoWant /\ rows = NoRows /\ kept = {}
    /\ ai = FALSE /\ asking = NoAsk /\ told = {}

\* Everything the app did before.  Its own answers make way for nothing here:
\* while this list is up or being filled, they do not come.
Earlier ==
    /\ QNext
    /\ (hint' # hint /\ hint' # NoQuery) => ~Up /\ ~Wanted
    /\ (seek' # None \/ list'.open) => ~Up /\ ~Wanted
    /\ want' = IF phase' = "idle" THEN NoWant
               ELSE IF want.upto = Waiting /\ (TurnEnds \/ phase' # phase) THEN [want EXCEPT !.upto = Len(audio')]
               ELSE want
    \* A line the user drops goes from the list too.
    /\ rows' = IF phase' = "idle" THEN NoRows
               ELSE [rows EXCEPT !.segs = {i \in @ : transcript'[i].keep}]
    /\ kept' = IF phase' = "idle" THEN {} ELSE kept
    /\ asking' = IF phase' = "idle" THEN NoAsk ELSE asking
    /\ UNCHANGED <<ai, told>>

(*************************** the user ************************************)
\* (21) The key, on a question about t or on a plain line.
Press(t) ==
    /\ Open2 /\ ~Wanted
    /\ want' = [on |-> t, upto |-> IF speaking THEN Waiting ELSE Len(audio)]
    /\ rows' = NoRows /\ asking' = NoAsk
    /\ seek' = None /\ list' = Closed /\ hint' = NoQuery
    /\ UNCHANGED <<vars, qa, offered, speaking, kept, ai, told>>

\* (21) Pick a line from the list.
Pick(i) ==
    /\ Up /\ i \in rows.segs
    /\ kept' = kept \cup {[on |-> rows.on, seg |-> i]}
    /\ rows' = NoRows /\ asking' = NoAsk
    /\ UNCHANGED <<qvars, want, ai, told>>

\* (21) The key again: what was said before that, instead.
Back(i, j) ==
    /\ Open2 /\ ~Wanted /\ ~Up
    /\ [on |-> Plain, seg |-> i] \in kept
    /\ j < i /\ j \in Quotable(MaxChunks)
    /\ kept' = (kept \ {[on |-> Plain, seg |-> i]}) \cup {[on |-> Plain, seg |-> j]}
    /\ UNCHANGED <<qvars, want, rows, ai, asking, told>>

\* (21) Put the list away, or stop waiting.  The app does it too when it
\* takes too long, and then adds nothing.
Close ==
    /\ Up \/ Wanted
    /\ want' = NoWant /\ rows' = NoRows /\ asking' = NoAsk
    /\ UNCHANGED <<qvars, kept, ai, told>>

\* Take a quote off the page: it is the user's to delete.
Delete(q) ==
    /\ q \in kept /\ kept' = kept \ {q}
    /\ UNCHANGED <<qvars, want, rows, ai, asking, told>>

\* (22) The switch.
Switch ==
    /\ ai' = ~ai /\ asking' = NoAsk
    /\ UNCHANGED <<qvars, want, rows, kept, told>>

(*************************** the app *************************************)
Written2 == want.upto \in 0..MaxChunks /\ heard >= want.upto

\* (21) All the talk up to there is written out: show what fits.  With the
\* switch on, the provider is asked at the same moment.
Show ==
    /\ want.on \in Topics /\ Written2
    /\ \E s \in SUBSET Offered(want.on, want.upto) :
          /\ phase = "recording" => HasLast(s, Offered(want.on, want.upto))
          /\ rows' = [on |-> want.on, upto |-> want.upto, segs |-> s]
    /\ IF ai /\ Offered(want.on, want.upto) # {}
       THEN \E s \in (SUBSET Offered(want.on, want.upto)) \ {{}} :
               /\ asking' = [on |-> want.on, segs |-> s]
               /\ told' = told \cup {[on |-> want.on, segs |-> s]}
       ELSE UNCHANGED <<asking, told>>
    /\ want' = NoWant
    /\ UNCHANGED <<qvars, kept, ai>>

\* (21) On a plain line: the last thing said goes in, if there is one.
Add ==
    /\ want.on = Plain /\ Written2
    /\ LET q == Quotable(want.upto) IN
          kept' = IF q = {} THEN kept
                  ELSE kept \cup {[on |-> Plain, seg |-> CHOOSE i \in q : \A j \in q : j <= i]}
    /\ want' = NoWant
    /\ UNCHANGED <<qvars, rows, ai, asking, told>>

\* (21) Nobody finished in the time allowed: look at what there is.
Enough ==
    /\ want.upto = Waiting
    /\ want' = [want EXCEPT !.upto = Len(audio)]
    /\ UNCHANGED <<qvars, rows, kept, ai, asking, told>>

\* (22) The provider points at a line it was sent, or at none.  Anything
\* else it says is thrown away, and so is a line dropped in the meantime.
Reply ==
    /\ asking # NoAsk
    /\ asking' = NoAsk
    /\ \E s \in {{}} \cup {{i} : i \in asking.segs} :
          rows' = [rows EXCEPT !.segs = @ \cup {i \in s : transcript[i].keep}]
    /\ UNCHANGED <<qvars, want, kept, ai, told>>

UserPage ==
    \/ \E t \in Topics \cup {Plain} : Press(t)
    \/ \E i, j \in 1..MaxChunks : Pick(i) \/ Back(i, j)
    \/ \E q \in kept : Delete(q)
    \/ Close \/ Switch

PNext == Earlier \/ UserPage \/ Show \/ Add \/ Enough \/ Reply
PSpec == PInit /\ [][PNext]_pvars
PLive == PSpec /\ WF_pvars(Show \/ Add) /\ WF_pvars(Enough) /\ WF_vars(Transcribe \/ Hush)

-----------------------------------------------------------------------------
PTypeOK ==
    /\ want \in [on : Topics \cup {Plain, NoQuery}, upto : 0..MaxChunks \cup {None, Waiting}]
    /\ rows \in [on : Topics \cup {NoQuery}, upto : 0..MaxChunks, segs : SUBSET (1..MaxChunks)]
    /\ kept \subseteq [on : Topics \cup {Plain}, seg : 1..MaxChunks]
    /\ ai \in BOOLEAN
    /\ asking \in [on : Topics \cup {NoQuery}, segs : SUBSET (1..MaxChunks)]

\* (21) The list holds only what was said up to its point, all of it
\* written out, never a dropped line, and never the question itself.
RowsWereSaid == Up => rows.upto <= heard /\ rows.segs \subseteq Offered(rows.on, rows.upto)
NoRowsWhenClosed == ~Up => rows = NoRows

\* (21) In a meeting that runs, the last thing said is among them.
LastIsThere ==
    [][ (phase = "recording" /\ ~Up /\ Up') =>
          HasLast(rows'.segs, Offered(want.on, want.upto)) ]_pvars

\* (21) A quote on the page is a line of the transcript.
KeptWasSaid == \A q \in kept : q.seg \in 1..Len(transcript)

\* (21) This list and the answers from the folder are never up together.
OneList == (Up \/ Wanted) => hint = NoQuery /\ seek = None /\ ~list.open

\* (21) Something is added only when the user picked it, or pressed the key
\* on a plain line; and never a line they had dropped.
KeptIsUsers ==
    [][ \A q \in kept' \ kept :
          /\ transcript[q.seg].keep
          /\ \/ \E i \in rows.segs : q = [on |-> rows.on, seg |-> i] /\ ~Up'
             \/ want.on = Plain /\ q.on = Plain /\ heard >= want.upto
             \/ \E i, j \in 1..MaxChunks : Back(i, j) ]_pvars

\* (21) Only the key starts the looking, and its point is the end of a turn
\* or where the app gave up waiting; once fixed it stays.
KeyStartsIt == [][ (~Wanted /\ want' # want) => \E t \in Topics \cup {Plain} : Press(t) ]_pvars
WantStays == [][ want.upto \in 0..MaxChunks => want' \in {want, NoWant} ]_pvars

\* (21) What is up stays up as it is, until the list closes or the user
\* drops a line.
RowsStay ==
    [][ (Up /\ rows'.on = rows.on /\ rows'.upto = rows.upto) =>
          \A i \in rows.segs : transcript'[i].keep => i \in rows'.segs ]_pvars

\* (22) Something is sent only with the switch on, for a question the user
\* pressed the key on, and it is only what was said and not dropped.
AiOnlyWhenAsked ==
    [][ told' # told =>
          /\ ai /\ want.on \in Topics
          /\ \A m \in told' \ told : m.on = want.on /\ \A i \in m.segs : transcript[i].keep ]_pvars
OffMeansOff == ~ai => asking = NoAsk

\* (22) What comes back adds a line that was sent to the list, and touches
\* nothing else.
ReplyOnlyPoints ==
    [][ Reply => /\ rows'.segs \subseteq rows.segs \cup asking.segs
                 /\ kept' = kept /\ UNCHANGED qvars ]_pvars

\* (21) It always ends.
KeyEnds == Wanted ~> ~Wanted

\* Nothing here makes the app do what Questions does not allow.
StillAnswers == [][QNext]_qvars

\* Model checking only: the folder, its answers and saved meetings are
\* checked with Questions; here they matter only for what is up at once.
PFocus == Focus /\ library = <<>> /\ qa = [t \in Topics |-> Written] /\ Cardinality(kept) <= 1 /\ Cardinality(told) <= 1
=============================================================================
