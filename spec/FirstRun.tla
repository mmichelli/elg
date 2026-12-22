------------------------------ MODULE FirstRun ------------------------------
(***************************************************************************)
(* The first time Elg is opened: a folder for the notes, the languages you *)
(* speak, the models that listen and write, and a try of the microphone.  The connection comes    *)
(* and goes, and the app may be closed and opened again at any moment.     *)
(*                                                                         *)
(* WHAT THE APP PROMISES                                                   *)
(*  26. YOU ASK FIRST - nothing is downloaded before the user has asked    *)
(*      for it, and the microphone is open only while they try it or a     *)
(*      meeting is on.  A try ends by itself.                              *)
(*  27. SPEECH COMES FIRST - a meeting can be held as soon as there is a   *)
(*      folder and the models for speech are here; the rest arrives        *)
(*      meanwhile.  Without speech, a meeting begins from the welcome page *)
(*      only when the user chose to take notes without listening, which is *)
(*      offered once a download has stopped.                               *)
(*  27a. YOUR LANGUAGES ARE HEARD - Elg asks which languages you speak in  *)
(*      meetings before it downloads anything, with a guess from how the   *)
(*      computer is set up, and the download has speech for them.  Speech  *)
(*      is here only once it is here for all of them.  A language added    *)
(*      later whose speech is missing is said on the home screen, where it *)
(*      can be fetched: Elg never writes nonsense without saying why.      *)
(*  28. NOTES THAT WAIT ARE WRITTEN - a meeting saved while the model that *)
(*      writes the notes is on its way has its notes written when it       *)
(*      arrives, also if the app was closed in between.                    *)
(*  29. A DOWNLOAD IS NEVER STARTED OVER - what has arrived is kept when a *)
(*      download stops.  It goes on from there when the user asks, or when *)
(*      the app is opened again.                                           *)
(*                                                                         *)
(* The welcome page is shown until the user leaves it.  Somebody who has   *)
(* a folder from an earlier version never sees it.                         *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS
    Speech,       \* pieces of the download that speech needs
    All,          \* pieces in the whole download, those for speech first
    MaxMeetings,  \* bound on the meetings held          (model checking only)
    MaxTrouble    \* bound on what goes wrong            (model checking only)

ASSUME Speech \in 1..All

VARIABLES
    up,        \* the app is running
    page,      \* "welcome" or "app"
    folder,    \* a folder for the notes has been chosen
    said,      \* the languages spoken in meetings are known: speech is speech for those
    asked,     \* the user asked for the models; kept on disk until all are here
    fetching,  \* "off", "on", "stopped"
    here,      \* pieces that have arrived, in order
    mic,       \* what has the microphone open: "nobody", "try", "meeting"
    meeting,   \* "none", "heard" (being transcribed) or "typed" (notes only)
    waiting,   \* saved meetings whose notes wait for the model; kept on disk
    written,   \* saved meetings whose notes are written
    heardOnes, \* meetings saved with a transcript       (for the promises only)
    typedOK,   \* the user chose to go without listening (for the promises only)
    trouble

vars == <<up, page, folder, said, asked, fetching, here, mic, meeting, waiting, written, heardOnes, typedOK, trouble>>

TypeOK ==
    /\ up \in BOOLEAN /\ page \in {"welcome", "app"} /\ folder \in BOOLEAN /\ said \in BOOLEAN
    /\ asked \in BOOLEAN /\ fetching \in {"off", "on", "stopped"} /\ here \in 0..All
    /\ mic \in {"nobody", "try", "meeting"} /\ meeting \in {"none", "heard", "typed"}
    /\ waiting \in 0..MaxMeetings /\ written \in 0..MaxMeetings /\ heardOnes \in 0..MaxMeetings
    /\ typedOK \in BOOLEAN /\ trouble \in 0..MaxTrouble

Init ==
    /\ up = TRUE /\ page = "welcome" /\ folder = FALSE /\ said = FALSE /\ asked = FALSE
    /\ fetching = "off" /\ here = 0 /\ mic = "nobody" /\ meeting = "none"
    /\ waiting = 0 /\ written = 0 /\ heardOnes = 0 /\ typedOK = FALSE /\ trouble = 0

CanListen == here >= Speech
CanWrite  == here = All

(***************************************************************************)
(* What the user does.                                                     *)
(***************************************************************************)

ChooseFolder ==
    /\ up /\ ~folder
    /\ folder' = TRUE
    /\ UNCHANGED <<said, up, page, asked, fetching, here, mic, meeting, waiting, written, heardOnes, typedOK, trouble>>

\* What they speak.  It can be changed until the download is asked for; after that, in Settings.
SayLanguages ==
    /\ up /\ page = "welcome" /\ folder /\ ~asked /\ fetching = "off"
    /\ said' = TRUE
    /\ UNCHANGED <<up, page, folder, asked, fetching, here, mic, meeting, waiting, written, heardOnes, typedOK, trouble>>

\* "Download", and "Go on with it" after it stopped.
Ask ==
    /\ up /\ folder /\ said /\ fetching # "on" /\ here < All
    /\ asked' = TRUE /\ fetching' = "on"
    /\ UNCHANGED <<said, up, page, folder, here, mic, meeting, waiting, written, heardOnes, typedOK, trouble>>

Try ==
    /\ up /\ page = "welcome" /\ folder /\ mic = "nobody"
    /\ mic' = "try"
    /\ UNCHANGED <<said, up, page, folder, asked, fetching, here, meeting, waiting, written, heardOnes, typedOK, trouble>>

\* "Start a meeting" on the welcome page.  A try still going on ends first.
StartFirst ==
    /\ up /\ page = "welcome" /\ folder /\ CanListen
    /\ page' = "app" /\ meeting' = "heard" /\ mic' = "meeting"
    /\ UNCHANGED <<said, up, folder, asked, fetching, here, waiting, written, heardOnes, typedOK, trouble>>

\* "Take notes without listening".
StartTyped ==
    /\ up /\ page = "welcome" /\ folder /\ ~CanListen /\ fetching = "stopped"
    /\ page' = "app" /\ meeting' = "typed" /\ mic' = "nobody" /\ typedOK' = TRUE
    /\ UNCHANGED <<said, up, folder, asked, fetching, here, waiting, written, heardOnes, trouble>>

LookAround ==
    /\ up /\ page = "welcome" /\ folder /\ CanListen
    /\ page' = "app" /\ mic' = "nobody"
    /\ UNCHANGED <<said, up, folder, asked, fetching, here, meeting, waiting, written, heardOnes, typedOK, trouble>>

StartLater ==
    /\ up /\ page = "app" /\ meeting = "none"
    /\ meeting' = IF CanListen THEN "heard" ELSE "typed"
    /\ mic' = IF CanListen THEN "meeting" ELSE "nobody"
    /\ UNCHANGED <<said, up, page, folder, asked, fetching, here, waiting, written, heardOnes, typedOK, trouble>>

\* Stopped and saved.  With nothing transcribed there are no notes to write.
Save ==
    /\ up /\ meeting # "none" /\ heardOnes < MaxMeetings
    /\ meeting' = "none" /\ mic' = "nobody"
    /\ IF meeting = "heard"
         THEN /\ heardOnes' = heardOnes + 1
              /\ IF CanWrite THEN written' = written + 1 /\ UNCHANGED waiting
                 ELSE IF asked THEN waiting' = waiting + 1 /\ UNCHANGED written
                 ELSE UNCHANGED <<waiting, written>>
         ELSE UNCHANGED <<heardOnes, waiting, written>>
    /\ UNCHANGED <<said, up, page, folder, asked, fetching, here, typedOK, trouble>>

(***************************************************************************)
(* What the app does by itself.                                            *)
(***************************************************************************)

Arrive ==
    /\ fetching = "on" /\ here < All
    /\ here' = here + 1
    /\ fetching' = IF here + 1 = All THEN "off" ELSE "on"
    /\ asked' = (here + 1 < All)
    \* A meeting held with typed notes only is transcribed from here on.
    /\ IF up /\ meeting = "typed" /\ here + 1 >= Speech
         THEN meeting' = "heard" /\ mic' = "meeting"
         ELSE UNCHANGED <<meeting, mic>>
    /\ UNCHANGED <<said, up, page, folder, waiting, written, heardOnes, typedOK, trouble>>

WriteWaiting ==
    /\ up /\ CanWrite /\ waiting > 0
    /\ waiting' = waiting - 1 /\ written' = written + 1
    /\ UNCHANGED <<said, up, page, folder, asked, fetching, here, mic, meeting, heardOnes, typedOK, trouble>>

\* The words were heard, or a minute went by.
TryEnds ==
    /\ mic = "try"
    /\ mic' = "nobody"
    /\ UNCHANGED <<said, up, page, folder, asked, fetching, here, meeting, waiting, written, heardOnes, typedOK, trouble>>

\* Opened again: a download that was asked for goes on.
Open ==
    /\ ~up
    /\ up' = TRUE
    /\ fetching' = IF asked THEN "on" ELSE "off"
    /\ UNCHANGED <<said, page, folder, asked, here, mic, meeting, waiting, written, heardOnes, typedOK, trouble>>

(***************************************************************************)
(* What goes wrong.                                                        *)
(***************************************************************************)

Stops ==
    /\ fetching = "on" /\ trouble < MaxTrouble
    /\ fetching' = "stopped" /\ trouble' = trouble + 1
    /\ UNCHANGED <<said, up, page, folder, asked, here, mic, meeting, waiting, written, heardOnes, typedOK>>

\* The app closes, and the download with it or not: it may go on by itself.
\* An open meeting is looked after by the module Trouble.
Close ==
    /\ up /\ meeting = "none" /\ trouble < MaxTrouble
    /\ up' = FALSE /\ mic' = "nobody" /\ trouble' = trouble + 1
    /\ fetching' \in {fetching, "off"}
    /\ UNCHANGED <<said, page, folder, asked, here, meeting, waiting, written, heardOnes, typedOK>>

Next == ChooseFolder \/ SayLanguages \/ Ask \/ Try \/ StartFirst \/ StartTyped \/ LookAround \/ StartLater \/ Save
        \/ Arrive \/ WriteWaiting \/ TryEnds \/ Open \/ Stops \/ Close

Spec == Init /\ [][Next]_vars
        /\ WF_vars(Arrive) /\ WF_vars(WriteWaiting) /\ WF_vars(TryEnds) /\ WF_vars(Open)

(***************************************************************************)
(* The promises.                                                           *)
(***************************************************************************)

\* 26. You ask first.
OnlyWhenAsked == here > 0 \/ fetching = "on" => asked \/ here = All
MicOnlyWhenAsked == /\ mic = "meeting" => up /\ meeting = "heard"
                    /\ mic = "try" => up /\ page = "welcome"
ATryEnds == mic = "try" ~> mic # "try"

\* 27. Speech comes first.
HeardWhenItCanBe == up /\ meeting = "typed" => ~CanListen
FirstMeetingListens ==
    [][(page = "welcome" /\ page' = "app") => (here >= Speech \/ (typedOK' /\ fetching = "stopped"))]_vars
NeedsAFolder == page = "app" => folder

\* 27a. Your languages are heard.
LanguagesFirst == asked \/ fetching # "off" \/ here > 0 => said

\* 28. Notes that wait are written.
NoneForgotten == asked \/ here = All => waiting + written = heardOnes
WrittenInTheEnd == (waiting > 0 /\ []<>(here = All)) ~> (waiting = 0)

\* 29. A download is never started over.
KeptWhenItStops == [][here' >= here]_vars
GoesOnWhenOpened == [][(~up /\ up' /\ asked) => fetching' = "on"]_vars

=============================================================================
