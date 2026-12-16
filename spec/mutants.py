#!/usr/bin/env python3
"""Mutation test for MeetingNotes.tla.

Each mutant breaks the spec in one deliberate way.  A property set is only
worth trusting if every such break is caught, so this script applies each
mutant to a copy of the spec, runs TLC, and checks that one of the expected
properties is reported as violated.

Usage: ./mutants.py /path/to/tla2tools.jar
"""
import os, re, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))

# (what is broken, config, text to find, replacement, properties that must catch it)
MUTANTS = [
 ("a loaded note comes from the stale index, not the file", "Load",
  "NewLine(Len(audio), vault[n], n)", "NewLine(Len(audio), index[n], n)", {"LoadIsACopy", "TypeOK"}),
 ("loading a note removes the original from the vault", "Load",
  "vault[n], n))\n    /\\ UNCHANGED <<phase, audio, transcript, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>",
  "vault[n], n))\n    /\\ vault' = [vault EXCEPT ![n] = NoNote]\n    /\\ UNCHANGED <<phase, audio, transcript, library, index, volatile, people, known, panel, sent, editor, inflight, dialog>>", {"VaultReadOnly"}),
 ("a missing note can be loaded", "Load",
  "    /\\ vault[n] # NoNote\n", "", {"LoadIsACopy", "TypeOK"}),
 ("diarizer may label mic audio as a remote speaker", "Meeting",
  'IF c.chan = "mic" THEN {Me} ELSE Remote', 'Speakers', {"ChannelAttribution"}),
 ("transcription skips ahead to the newest chunk", "Meeting",
  'LET c == audio[Len(transcript) + 1] IN', 'LET c == audio[Len(audio)] IN', {"Faithful"}),
 ("diarizer overrides a speaker the user fixed", "Meeting",
  '    /\\ transcript[i].fixed = Auto\n', '', {"UserEditsWin"}),
 ("diarizer rewrites what was said", "Meeting",
  'transcript\' = [transcript EXCEPT ![i].speaker = s]',
  'transcript\' = [transcript EXCEPT ![i].speaker = s, ![i].kind = Other]', {"NothingLost"}),
 ("a new line starts out dropped", "Meeting",
  'fixed |-> Auto, keep |-> TRUE])', 'fixed |-> Auto, keep |-> FALSE])', {"NewLinesKept"}),
 ("diarizer drops a line from the summary", "Meeting",
  'transcript\' = [transcript EXCEPT ![i].speaker = s]',
  'transcript\' = [transcript EXCEPT ![i].speaker = s, ![i].keep = FALSE]', {"KeepIsUsers"}),
 ("summary delivered before the transcript caught up", "Meeting",
  '    /\\ Len(transcript) >= ask\n', '', {"SummaryGrounded"}),
 ("summary covers a different span than was asked for", "Meeting",
  "summary' = ask\n", "summary' = Len(transcript)\n", {"SummaryCoversRequest"}),
 ("meeting saved before transcription finished", "Meeting",
  '    /\\ phase = "stopped"\n    /\\ AllTranscribed\n    /\\ \\E ai',
  '    /\\ phase = "stopped"\n    /\\ \\E ai', {"SaveIsComplete"}),
 ("saving drops the user's notes", "Meeting",
  '[mine |-> Latest, ai |-> ai,', '[mine |-> <<>>, ai |-> ai,', {"SaveIsComplete"}),
 ("summary says something nobody said", "Meeting",
  'SUBSET KeptSaid :', 'SUBSET Topics :', {"EnhancementGrounded"}),
 ("summary quotes a line the user dropped", "Meeting",
  'SUBSET KeptSaid :', 'SUBSET Said(Len(transcript)) :', {"EnhancementGrounded"}),
 ("audio kept after the meeting is saved", "Meeting",
  "audio' = <<>> /\\ notes' = <<>> /\\ transcript' = <<>>",
  "audio' = audio /\\ notes' = <<>> /\\ transcript' = <<>>", {"IdleIsClean", "Faithful"}),
 ("app is not obliged to save", "Meeting",
  ' /\\ WF_vars(Save)', '', {"EventuallySaved"}),
 ("app is not obliged to deliver summaries", "Meeting",
  ' /\\ WF_vars(Summarize)', '', {"SummaryDelivered"}),
 ("crash loses the recording", "Meeting",
  '    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, people, known, sent>>',
  "    /\\ audio' = <<>>\n    /\\ UNCHANGED <<notes, transcript, library, vault, index, people, known, sent>>",
  {"NothingLost", "Faithful"}),
 ("crash loses the notepad", "Meeting",
  '    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, people, known, sent>>',
  "    /\\ notes' = <<>>\n    /\\ UNCHANGED <<audio, transcript, library, vault, index, people, known, sent>>",
  {"NotesAreUsers"}),
 ("crash wipes the saved meetings", "Meeting",
  '    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, people, known, sent>>',
  "    /\\ library' = <<>>\n    /\\ UNCHANGED <<audio, notes, transcript, vault, index, people, known, sent>>",
  {"LibraryIsKept"}),
 ("crash throws the meeting away", "Meeting",
  'IF phase = "recording" THEN "stopped" ELSE phase', '"idle"', {"PhaseOrder", "IdleIsClean"}),
 ("stop skips processing and saving", "Meeting",
  '    /\\ phase = "recording"\n    /\\ phase\' = "stopped"',
  '    /\\ phase = "recording"\n    /\\ phase\' = "idle"', {"PhaseOrder", "IdleIsClean"}),
 ("saved meeting is uploaded", "Meeting",
  "    /\\ UNCHANGED <<vault, index, pending, shown, known, sent, dialog>>",
  "    /\\ UNCHANGED <<vault, index, pending, shown, known, dialog>>\n    /\\ sent' = {<<\"notes\", 0, {}>>}", {"NoEgress"}),
 ("saving a meeting drops the earlier ones", "Library",
  "library' = Append(library,\n                [mine |-> Latest, ai |-> ai, transcript |-> Render(transcript),\n                 people |-> people \\cup Named])",
  "library' = <<[mine |-> Latest, ai |-> ai, transcript |-> Render(transcript), people |-> people \\cup Named]>>",
  {"LibraryIsKept", "LibraryIsUsers"}),
 ("saving a meeting rewrites an earlier one", "Library",
  "library' = Append(library,\n                [mine |-> Latest, ai |-> ai, transcript |-> Render(transcript),\n                 people |-> people \\cup Named])",
  "library' = Append([m \\in 1..Len(library) |-> [library[m] EXCEPT !.ai = {}, !.mine = <<>>]],\n                [mine |-> Latest, ai |-> ai, transcript |-> Render(transcript),\n                 people |-> people \\cup Named])",
  {"LibraryIsKept", "LibraryIsUsers"}),
 ("re-diarizing reaches into a saved meeting", "Library",
  "    /\\ transcript' = [transcript EXCEPT ![i].speaker = s]\n    /\\ UNCHANGED <<phase, audio, notes, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>",
  "    /\\ transcript' = [transcript EXCEPT ![i].speaker = s]\n    /\\ library' = [m \\in 1..Len(library) |-> [library[m] EXCEPT !.mine = <<>>]]\n    /\\ UNCHANGED <<phase, audio, notes, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>",
  {"LibraryIsUsers"}),
 ("writing the notes wipes what the user typed", "Library",
  "          /\\ library' = [library EXCEPT ![m].ai = w]",
  "          /\\ library' = [library EXCEPT ![m].ai = w, ![m].mine = <<>>]",
  {"WritingKeepsYours", "LibraryIsUsers"}),
 ("the writer draws on something outside the meeting", "Library",
  "\\E w \\in SUBSET Given(library[m]) :", "\\E w \\in SUBSET Topics :", {"WrittenFromTheMeeting"}),
 ("writing the notes rewrites another meeting too", "Library",
  "          /\\ library' = [library EXCEPT ![m].ai = w]",
  "          /\\ library' = [x \\in 1..Len(library) |-> [library[x] EXCEPT !.ai = w]]",
  {"WrittenFromTheMeeting"}),
 ("the notes go to a provider the user never chose", "Library",
  "    /\\ sent' = IF On(\"provider\") THEN sent \\cup {<<\"notes\", m, Given(library[m])>>} ELSE sent",
  "    /\\ sent' = sent \\cup {<<\"notes\", m, Given(library[m])>>}", {"NoEgress"}),
 ("the provider is sent dropped lines too", "Provider",
  "    /\\ sent' = IF On(\"provider\") THEN sent \\cup {<<\"notes\", m, Given(library[m])>>} ELSE sent",
  "    /\\ sent' = IF On(\"provider\") THEN sent \\cup {<<\"notes\", m, {library[m].transcript[i].topic : i \\in 1..Len(library[m].transcript)}>>} ELSE sent",
  {"OnlyWritingSends"}),
 ("the provider is sent another meeting as well", "Provider",
  "    /\\ sent' = IF On(\"provider\") THEN sent \\cup {<<\"notes\", m, Given(library[m])>>} ELSE sent",
  "    /\\ sent' = IF On(\"provider\") THEN sent \\cup {<<\"notes\", x, Given(library[x])>> : x \\in 1..Len(library)} ELSE sent",
  {"OnlyWritingSends"}),
 ("saving sends the meeting to the provider", "Provider",
  "    /\\ UNCHANGED <<vault, index, pending, shown, known, sent, dialog>>",
  "    /\\ UNCHANGED <<vault, index, pending, shown, known, dialog>>\n    /\\ sent' = sent \\cup {<<\"notes\", Len(library) + 1, {}>>}", {"OnlyWritingSends"}),
 ("audio goes to a service the user never chose", "Load",
  "    /\\ sent' = IF On(\"speech\") THEN sent \\cup {<<\"audio\", audio[Len(transcript) + 1]>>} ELSE sent",
  "    /\\ sent' = sent \\cup {<<\"audio\", audio[Len(transcript) + 1]>>}", {"NoEgress"}),
 ("the service is sent all the audio so far each time", "Speech",
  "    /\\ sent' = IF On(\"speech\") THEN sent \\cup {<<\"audio\", audio[Len(transcript) + 1]>>} ELSE sent",
  "    /\\ sent' = IF On(\"speech\") THEN sent \\cup {<<\"audio\", audio[i]>> : i \\in 1..Len(audio)} ELSE sent", {"OnlyWritingSends"}),
 ("audio is sent as it is captured, before it is transcribed", "Speech",
  "    /\\ audio' = Append(audio, c)\n    /\\ UNCHANGED <<phase, notes, transcript, library, vault, index, volatile, people, known, panel, sent, editor, inflight, dialog>>",
  "    /\\ audio' = Append(audio, c)\n    /\\ sent' = sent \\cup {<<\"audio\", c>>}\n    /\\ UNCHANGED <<phase, notes, transcript, library, vault, index, volatile, people, known, panel, editor, inflight, dialog>>", {"OnlyWritingSends"}),
 ("starting from the calendar sends the event somewhere", "Calendar",
  "    /\\ people' = ps \\cup (IF m = 0 THEN {} ELSE library[m].people)\n    /\\ UNCHANGED <<audio, transcript, library, vault, index, known, volatile, sent, editor, inflight, dialog>>",
  "    /\\ people' = ps \\cup (IF m = 0 THEN {} ELSE library[m].people)\n    /\\ sent' = {<<\"notes\", 0, {}>>}\n    /\\ UNCHANGED <<audio, transcript, library, vault, index, known, volatile, editor, inflight, dialog>>",
  {"NoEgress"}),
 ("a calendar follow-up carries small talk and dropped lines", "Calendar",
  "    /\\ notes' = IF m = 0 THEN <<>> ELSE Carry(m)\n    /\\ people' = ps",
  "    /\\ notes' = IF m = 0 THEN <<>> ELSE [i \\in 1..(IF Len(library[m].transcript) < MaxNotes THEN Len(library[m].transcript) ELSE MaxNotes) |-> NewLine(0, library[m].transcript[i].topic, Carried)]\n    /\\ people' = ps",
  {"FollowUpIsACopy"}),
 ("a calendar start changes a saved meeting", "Calendar",
  "    /\\ people' = ps \\cup (IF m = 0 THEN {} ELSE library[m].people)\n    /\\ UNCHANGED <<audio, transcript, library, vault, index, known, volatile, sent, editor, inflight, dialog>>",
  "    /\\ people' = ps \\cup (IF m = 0 THEN {} ELSE library[m].people)\n    /\\ library' = [x \\in 1..Len(library) |-> [library[x] EXCEPT !.people = ps]]\n    /\\ UNCHANGED <<audio, transcript, vault, index, known, volatile, sent, editor, inflight, dialog>>",
  {"LibraryIsUsers"}),
 ("a reply to an earlier key press puts older text back", "Editor",
  "    /\\ inflight = <<>> /\\ editor # notes\n", "    /\\ editor # notes\n", {"TypedStays", "EditorIsUsers", "InFlightIsTyped"}),
 ("a loaded note is wiped by what was typed around it", "Editor",
  "    /\\ Len(editor) < MaxNotes /\\ inflight = <<>> /\\ editor = notes\n", "    /\\ Len(editor) < MaxNotes /\\ inflight = <<>>\n", {"DeliverOnlyAdds"}),
 ("the meeting is saved without the last key presses", "Editor",
  "                [mine |-> Latest, ai |-> ai, transcript |-> Render(transcript),", "                [mine |-> notes, ai |-> ai, transcript |-> Render(transcript),", {"SaveIsComplete"}),
 ("typed text shows but is never sent to the core", "Editor",
  "NewLine(Len(audio), t, Keyed))\n    /\\ inflight' = <<editor'>>\n", "NewLine(Len(audio), t, Keyed))\n    /\\ inflight' = <<>>\n", {"TypedStays", "EditorIsUsers"}),
 ("the core receives something other than what was typed", "Editor",
  "    /\\ notes' = Head(inflight)\n", "    /\\ notes' = <<>>\n", {"DeliverIsTyped", "TypedStays"}),
 ("a dialog opens over an open meeting", "Editor",
  "    /\\ phase = \"idle\" /\\ ~dialog\n    /\\ dialog' = TRUE", "    /\\ ~dialog\n    /\\ dialog' = TRUE", {"KeyboardStaysWithNotes"}),
 ("a meeting starts behind an open dialog", "Editor",
  "Start ==\n    /\\ phase = \"idle\" /\\ ~dialog\n", "Start ==\n    /\\ phase = \"idle\"\n", {"KeyboardStaysWithNotes"}),
 ("stale fact cards survive a re-index", "Vault",
  "facts' = {f \\in facts : f.note # n \\/ f.topic = vault[n]}", "facts' = facts", {"FactsGrounded"}),
 ("fact card shown for an unrelated note", "Vault",
  '    /\\ index[n] = transcript[i].topic\n', '', {"FactsGrounded", "TypeOK"}),
 ("lookup has to wait while recording", "Vault",
  '    /\\ pending # NoQuery\n    /\\ shown\'',
  '    /\\ pending # NoQuery\n    /\\ phase # "recording"\n    /\\ shown\'', {"LookupNeverBlocked"}),
 ("lookup scans the vault instead of the index", "Vault",
  "notes |-> Hits(pending), excerpt |-> FALSE]\n    /\\ pending' = NoQuery",
  "notes |-> {n \\in NoteIds : vault[n] = pending}, excerpt |-> FALSE]\n    /\\ pending' = NoQuery",
  {"LookupFromIndexOnly"}),
 ("excerpt shown with no note behind it", "Vault",
  '    /\\ shown.notes # {}\n', '', {"ExcerptHasNote"}),
 ("excerpt step swaps the notes on screen", "Vault",
  "shown' = [shown EXCEPT !.excerpt = TRUE]",
  "shown' = [shown EXCEPT !.excerpt = TRUE, !.notes = NoteIds]", {"ExcerptKeepsAnswer"}),
 ("re-indexing deletes the user's note", "Vault",
  "library, vault,\n                   pending, shown, ask, summary, people, known, panel, sent, editor, inflight, dialog>>",
  "library,\n                   pending, shown, ask, summary, people, known, panel, sent, editor, inflight, dialog>>\n    /\\ vault' = [vault EXCEPT ![n] = NoNote]",
  {"VaultReadOnly"}),
 ("app is not obliged to answer lookups", "Vault",
  'WF_vars(AnswerLookup) /\\ ', '', {"LookupAnswered"}),
 ("app is not obliged to re-index", "Vault",
  '        /\\ \\A n \\in NoteIds : WF_vars(Reindex(n))', '', {"IndexCatchesUp"}),
 ("a voice nobody named shows up as a person", "People",
  's \\in known THEN people \\cup {s} ELSE people', 's \\in Remote THEN people \\cup {s} ELSE people', {"PeopleAreNamed"}),
 ("listing a person makes the app remember a voice", "People",
  "    /\\ people' = people \\cup {p}\n    /\\ UNCHANGED <<phase, audio, notes, transcript, library, vault, index, known, volatile, sent, editor, inflight, dialog>>",
  "    /\\ people' = people \\cup {p}\n    /\\ known' = known \\cup {p}\n    /\\ UNCHANGED <<phase, audio, notes, transcript, library, vault, index, volatile, sent, editor, inflight, dialog>>", {"KnownIsUsers"}),
 ("a crash forgets the voices the app knew", "People",
  "library, vault, index, people, known, sent>>", "library, vault, index, people, sent>>\n    /\\ known' = {}", {"KnownIsUsers"}),
 ("the saved meeting does not list its people", "People",
  'people |-> people \\cup Named])', 'people |-> {}])', {"SaveListsPeople"}),
 ("the saved meeting leaves out a speaker the user named", "People",
  'people |-> people \\cup Named])', 'people |-> people])', {"SaveListsPeople"}),
 ("renaming a speaker in a saved meeting does not update its people", "People",
  'THEN @ \\cup {s} ELSE @]', 'THEN @ ELSE @]', {"RenameListsPerson"}),
 ("a follow-up carries over small talk", "People",
  'LAMBDA l : l.keep /\\ l.kind # Other)', 'LAMBDA l : l.keep)', {"FollowUpIsACopy"}),
 ("a follow-up brings people who were not in the earlier meeting", "People",
  "    /\\ people' = library[m].people\n    /\\ UNCHANGED <<audio,", "    /\\ people' = Remote\n    /\\ UNCHANGED <<audio,", {"FollowUpIsACopy"}),
 ("a follow-up empties the notes of the earlier meeting", "People",
  "    /\\ people' = library[m].people\n    /\\ UNCHANGED <<audio, transcript, library, vault,",
  "    /\\ people' = library[m].people\n    /\\ library' = [library EXCEPT ![m].mine = <<>>]\n    /\\ UNCHANGED <<audio, transcript, vault,", {"LibraryIsUsers"}),
 ("bringing in an earlier meeting wipes the notes already written", "People",
  "    /\\ notes' = notes \\o Carry(m)\n", "    /\\ notes' = Carry(m)\n", {"BringInIsACopy"}),
 ("bringing in an earlier meeting drops the people already listed", "People",
  "    /\\ people' = people \\cup library[m].people\n", "    /\\ people' = library[m].people\n", {"BringInIsACopy"}),
 ("bringing in an earlier meeting changes it", "People",
  "    /\\ people' = people \\cup library[m].people\n    /\\ UNCHANGED <<phase, audio, transcript, library, vault,",
  "    /\\ people' = people \\cup library[m].people\n    /\\ library' = [library EXCEPT ![m].mine = <<>>]\n    /\\ UNCHANGED <<phase, audio, transcript, vault,", {"LibraryIsUsers"}),
 ("opening the transcript panel stops the recording", "People",
  "    /\\ panel' = ~panel\n    /\\ UNCHANGED <<durable, facts, pending, shown, ask, summary, sent, editor, inflight, dialog>>",
  "    /\\ panel' = ~panel /\\ phase' = \"stopped\"\n    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, people, known, facts, pending, shown, ask, summary, sent, editor, inflight, dialog>>", {"PanelIsAView"}),
 ("the checker ticks a box the user cleared", "Checklist",
  '/\\ notes[i].box = "open" /\\ ~notes[i].yours', '/\\ notes[i].box = "open"', {"UserTickWins"}),
 ("an auto tick cites a turn about something else", "Checklist",
  "    /\\ transcript[j].topic = notes[i].topic\n", "", {"TickGrounded"}),
 ("the checker rewrites a line's words", "Checklist",
  '![i].box = "done", ![i].tick = j]', '![i].box = "done", ![i].tick = j, ![i].topic = CHOOSE t \\in Topics : t # notes[i].topic]',
  {"CheckerTouchesOnlyBox", "NotesAreUsers"}),
 ("a tick lands while typing is in flight", "Checklist",
  '    /\\ phase # "idle" /\\ inflight = <<>> /\\ On("checklist")\n', '    /\\ phase # "idle" /\\ On("checklist")\n', {"TicksKept"}),
 ("the next meeting starts with the last meeting's people", "People",
  "    /\\ people' = {} /\\ panel' = FALSE", "    /\\ people' = people /\\ panel' = FALSE", {"IdleIsClean"}),
]


def run(jar, workdir, cfg):
    out = subprocess.run(
        ["java", "-XX:+UseParallelGC", "-cp", jar, "tlc2.TLC", "-workers", "auto",
         "-metadir", os.path.join(workdir, "states"), "-config", cfg + ".cfg", "MeetingNotes"],
        cwd=workdir, capture_output=True, text=True).stdout
    hit = set(re.findall(r"Invariant (\w+) is violated", out))
    hit |= set(re.findall(r"Action property (\w+) is violated", out))
    hit |= set(re.findall(r"Temporal property (\w+) was violated", out))
    if not hit and "No error has been found" not in out:
        hit.add("TLC-ERROR: " + " | ".join(l for l in out.splitlines() if "rror" in l)[:300])
    return hit

def main():
    jar = os.path.abspath(sys.argv[1])
    spec = open(os.path.join(HERE, "MeetingNotes.tla")).read()
    only = sys.argv[2:]
    survived = 0
    for what, cfg, old, new, expect in MUTANTS:
        if only and not any(o in what for o in only):
            continue
        if spec.count(old) != 1:
            print(f"BROKEN   {what}: pattern found {spec.count(old)} times"); survived += 1; continue
        with tempfile.TemporaryDirectory() as d:
            open(os.path.join(d, "MeetingNotes.tla"), "w").write(spec.replace(old, new))
            shutil.copy(os.path.join(HERE, cfg + ".cfg"), d)
            hit = run(jar, d, cfg)
        ok = bool(hit & expect)
        survived += not ok
        print(f"{'caught  ' if ok else 'SURVIVED'} {what}  [{cfg}] -> {', '.join(sorted(hit)) or 'nothing'}", flush=True)
    print(f"\n{survived} mutant(s) not caught as expected" if survived else "\nall mutants caught")
    sys.exit(1 if survived else 0)

main()
