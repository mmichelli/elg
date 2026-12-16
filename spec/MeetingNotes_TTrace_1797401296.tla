---- MODULE MeetingNotes_TTrace_1797401296 ----
EXTENDS Sequences, TLCExt, MeetingNotes_TEConstants, MeetingNotes, Toolbox, Naturals, TLC

_expression ==
    LET MeetingNotes_TEExpression == INSTANCE MeetingNotes_TEExpression
    IN MeetingNotes_TEExpression!expression
----

_trace ==
    LET MeetingNotes_TETrace == INSTANCE MeetingNotes_TETrace
    IN MeetingNotes_TETrace!trace
----

_prop ==
    ~(([]<>(
            phase = ("stopped")
            /\
            summary = (2)
            /\
            editor = (<<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>)
            /\
            notes = (<<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>)
            /\
            pending = ("none")
            /\
            index = ([n1 |-> "pricing"])
            /\
            people = ({})
            /\
            sent = ({})
            /\
            facts = ({})
            /\
            inflight = (<<>>)
            /\
            dialog = (FALSE)
            /\
            transcript = (<<>>)
            /\
            library = (<<>>)
            /\
            shown = ([notes |-> {}, query |-> "none", excerpt |-> FALSE])
            /\
            known = ({})
            /\
            ask = (2)
            /\
            audio = (<<>>)
            /\
            panel = (FALSE)
            /\
            vault = ([n1 |-> "pricing"])
    ))/\([]<>(
            phase = ("stopped")
            /\
            summary = (2)
            /\
            editor = (<<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>)
            /\
            notes = (<<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>)
            /\
            pending = ("none")
            /\
            index = ([n1 |-> "pricing"])
            /\
            people = ({})
            /\
            sent = ({})
            /\
            facts = ({})
            /\
            inflight = (<<>>)
            /\
            dialog = (FALSE)
            /\
            transcript = (<<>>)
            /\
            library = (<<>>)
            /\
            shown = ([notes |-> {}, query |-> "none", excerpt |-> FALSE])
            /\
            known = ({})
            /\
            ask = (2)
            /\
            audio = (<<>>)
            /\
            panel = (FALSE)
            /\
            vault = ([n1 |-> "absent"])
    )))
----

_init ==
    /\ phase = _TETrace[1].phase
    /\ panel = _TETrace[1].panel
    /\ dialog = _TETrace[1].dialog
    /\ transcript = _TETrace[1].transcript
    /\ index = _TETrace[1].index
    /\ library = _TETrace[1].library
    /\ shown = _TETrace[1].shown
    /\ pending = _TETrace[1].pending
    /\ notes = _TETrace[1].notes
    /\ inflight = _TETrace[1].inflight
    /\ summary = _TETrace[1].summary
    /\ people = _TETrace[1].people
    /\ audio = _TETrace[1].audio
    /\ sent = _TETrace[1].sent
    /\ editor = _TETrace[1].editor
    /\ known = _TETrace[1].known
    /\ facts = _TETrace[1].facts
    /\ vault = _TETrace[1].vault
    /\ ask = _TETrace[1].ask
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
           \/ /\ i = _TTraceLassoEnd
              /\ j = _TTraceLassoStart
        /\ phase  = _TETrace[i].phase
        /\ phase' = _TETrace[j].phase
        /\ panel  = _TETrace[i].panel
        /\ panel' = _TETrace[j].panel
        /\ dialog  = _TETrace[i].dialog
        /\ dialog' = _TETrace[j].dialog
        /\ transcript  = _TETrace[i].transcript
        /\ transcript' = _TETrace[j].transcript
        /\ index  = _TETrace[i].index
        /\ index' = _TETrace[j].index
        /\ library  = _TETrace[i].library
        /\ library' = _TETrace[j].library
        /\ shown  = _TETrace[i].shown
        /\ shown' = _TETrace[j].shown
        /\ pending  = _TETrace[i].pending
        /\ pending' = _TETrace[j].pending
        /\ notes  = _TETrace[i].notes
        /\ notes' = _TETrace[j].notes
        /\ inflight  = _TETrace[i].inflight
        /\ inflight' = _TETrace[j].inflight
        /\ summary  = _TETrace[i].summary
        /\ summary' = _TETrace[j].summary
        /\ people  = _TETrace[i].people
        /\ people' = _TETrace[j].people
        /\ audio  = _TETrace[i].audio
        /\ audio' = _TETrace[j].audio
        /\ sent  = _TETrace[i].sent
        /\ sent' = _TETrace[j].sent
        /\ editor  = _TETrace[i].editor
        /\ editor' = _TETrace[j].editor
        /\ known  = _TETrace[i].known
        /\ known' = _TETrace[j].known
        /\ facts  = _TETrace[i].facts
        /\ facts' = _TETrace[j].facts
        /\ vault  = _TETrace[i].vault
        /\ vault' = _TETrace[j].vault
        /\ ask  = _TETrace[i].ask
        /\ ask' = _TETrace[j].ask

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("MeetingNotes_TTrace_1797401296.json", _TETrace)


_view ==
    <<phase, panel, dialog, transcript, index, library, shown, pending, notes, inflight, summary, people, audio, sent, editor, known, facts, vault, ask, IF TLCGet("level") = _TTraceLassoEnd + 1 THEN _TTraceLassoStart ELSE TLCGet("level")>>
=============================================================================

 Note that you can extract this module `MeetingNotes_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `MeetingNotes_TEExpression.tla` file takes precedence 
  over the module `MeetingNotes_TEExpression` below).

---- MODULE MeetingNotes_TEExpression ----
EXTENDS Sequences, TLCExt, MeetingNotes_TEConstants, MeetingNotes, Toolbox, Naturals, TLC

expression == 
    [
        \* To hide variables of the `MeetingNotes` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        phase |-> phase
        ,panel |-> panel
        ,dialog |-> dialog
        ,transcript |-> transcript
        ,index |-> index
        ,library |-> library
        ,shown |-> shown
        ,pending |-> pending
        ,notes |-> notes
        ,inflight |-> inflight
        ,summary |-> summary
        ,people |-> people
        ,audio |-> audio
        ,sent |-> sent
        ,editor |-> editor
        ,known |-> known
        ,facts |-> facts
        ,vault |-> vault
        ,ask |-> ask
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_phaseUnchanged |-> phase = phase'
        
        \* Format the `phase` variable as Json value.
        \* ,_phaseJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(phase)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_phaseModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].phase # _TETrace[s-1].phase
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE MeetingNotes_TETrace ----
\*EXTENDS IOUtils, MeetingNotes_TEConstants, MeetingNotes, TLC
\*
\*trace == IODeserialize("MeetingNotes_TTrace_1797401296.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE MeetingNotes_TETrace ----
EXTENDS MeetingNotes_TEConstants, MeetingNotes, TLC

trace == 
    <<
    ([phase |-> "idle",summary |-> 2,editor |-> <<>>,notes |-> <<>>,pending |-> "none",index |-> [n1 |-> "absent"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "pricing"]]),
    ([phase |-> "idle",summary |-> 2,editor |-> <<>>,notes |-> <<>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "pricing"]]),
    ([phase |-> "idle",summary |-> 2,editor |-> <<>>,notes |-> <<>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "absent"]]),
    ([phase |-> "recording",summary |-> 2,editor |-> <<>>,notes |-> <<>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "absent"]]),
    ([phase |-> "stopped",summary |-> 2,editor |-> <<>>,notes |-> <<>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "absent"]]),
    ([phase |-> "stopped",summary |-> 2,editor |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,notes |-> <<>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<<<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "absent"]]),
    ([phase |-> "stopped",summary |-> 2,editor |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,notes |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "absent"]]),
    ([phase |-> "stopped",summary |-> 2,editor |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,notes |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "pricing"]]),
    ([phase |-> "stopped",summary |-> 2,editor |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"], [topic |-> "pricing", at |-> 0, src |-> "typed"]>>,notes |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<<<[topic |-> "roadmap", at |-> 0, src |-> "typed"], [topic |-> "pricing", at |-> 0, src |-> "typed"]>>>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "pricing"]]),
    ([phase |-> "stopped",summary |-> 2,editor |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,notes |-> <<[topic |-> "roadmap", at |-> 0, src |-> "typed"]>>,pending |-> "none",index |-> [n1 |-> "pricing"],people |-> {},sent |-> {},facts |-> {},inflight |-> <<>>,dialog |-> FALSE,transcript |-> <<>>,library |-> <<>>,shown |-> [notes |-> {}, query |-> "none", excerpt |-> FALSE],known |-> {},ask |-> 2,audio |-> <<>>,panel |-> FALSE,vault |-> [n1 |-> "pricing"]])
    >>
----


=============================================================================

---- MODULE MeetingNotes_TEConstants ----
EXTENDS MeetingNotes

CONSTANTS _TTraceLassoStart, _TTraceLassoEnd

=============================================================================

---- CONFIG MeetingNotes_TTrace_1797401296 ----
CONSTANTS
    Topics = { "pricing" , "roadmap" }
    NoteIds = { "n1" }
    Remote = { "speaker1" }
    Kinds = { "other" }
    MaxChunks = 1
    MaxNotes = 2
    MaxMeetings = 1
    Features = { "editor" , "load" , "crash" }
_TTraceLassoStart = 7
_TTraceLassoEnd = 10

PROPERTY
    _prop

CHECK_DEADLOCK
    \* CHECK_DEADLOCK off because of PROPERTY or INVARIANT above.
    FALSE

INIT
    _init

NEXT
    _next

VIEW
    _view

CONSTANT
    _TETrace <- _trace

ALIAS
    _expression
=============================================================================
\* Generated on Wed Dec 16 06:08:20 UTC 2026