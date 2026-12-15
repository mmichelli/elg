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
  "topic |-> vault[n], src |-> n]", "topic |-> index[n], src |-> n]", {"LoadIsACopy", "TypeOK"}),
 ("loading a note removes the original from the vault", "Load",
  "src |-> n])\n    /\\ UNCHANGED <<phase, audio, transcript, library, vault, index, volatile, sent>>",
  "src |-> n])\n    /\\ vault' = [vault EXCEPT ![n] = NoNote]\n    /\\ UNCHANGED <<phase, audio, transcript, library, index, volatile, sent>>", {"VaultReadOnly"}),
 ("a missing note can be loaded", "Load",
  "    /\\ vault[n] # NoNote\n", "", {"LoadIsACopy", "TypeOK"}),
 ("diarizer may label mic audio as a remote speaker", "Meeting",
  'IF c.chan = "mic" THEN {Me} ELSE Remote', 'Speakers', {"ChannelAttribution"}),
 ("transcription skips ahead to the newest chunk", "Meeting",
  'audio[Len(transcript) + 1]', 'audio[Len(audio)]', {"Faithful"}),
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
 ("resuming leaves the big model loaded", "Meeting",
  "    /\\ phase' = \"recording\"\n    /\\ llm' = FALSE", "    /\\ phase' = \"recording\"\n    /\\ llm' = llm", {"LLMOnlyForEnhance"}),
 ("summary delivered before the transcript caught up", "Meeting",
  '    /\\ Len(transcript) >= ask\n', '', {"SummaryGrounded"}),
 ("summary covers a different span than was asked for", "Meeting",
  "summary' = ask\n", "summary' = Len(transcript)\n", {"SummaryCoversRequest"}),
 ("meeting saved before transcription finished", "Meeting",
  '    /\\ phase = "stopped"\n    /\\ AllTranscribed\n    /\\ \\E ai',
  '    /\\ phase = "stopped"\n    /\\ \\E ai', {"SaveIsComplete"}),
 ("saving drops the user's notes", "Meeting",
  '[mine |-> notes, ai |-> ai,', '[mine |-> <<>>, ai |-> ai,', {"SaveIsComplete"}),
 ("big model invents points nobody said", "Meeting",
  'SUBSET Said(Len(transcript)) :', 'SUBSET Topics :', {"EnhancementGrounded"}),
 ("extra points written without the big model", "Meeting",
  '          /\\ ai # {} => llm\n', '          /\\ TRUE\n', {"AiNeedsModel"}),
 ("big model loaded while still recording", "Meeting",
  '    /\\ phase = "stopped"\n    /\\ AllTranscribed\n    /\\ ~llm',
  '    /\\ phase \\in {"recording", "stopped"}\n    /\\ ~llm', {"LLMOnlyForEnhance"}),
 ("big model left loaded after saving", "Meeting",
  "    /\\ llm' = FALSE\n    /\\ UNCHANGED <<vault, index, pending, shown, sent>>",
  "    /\\ llm' = llm\n    /\\ UNCHANGED <<vault, index, pending, shown, sent>>", {"LLMOnlyForEnhance"}),
 ("audio kept after the meeting is saved", "Meeting",
  "audio' = <<>> /\\ notes' = <<>> /\\ transcript' = <<>>",
  "audio' = audio /\\ notes' = <<>> /\\ transcript' = <<>>", {"IdleIsClean", "Faithful"}),
 ("saving waits for the big model", "Meeting",
  '          /\\ ai # {} => llm\n', '          /\\ llm\n', {"EventuallySaved"}),
 ("app is not obliged to save", "Meeting",
  ' /\\ WF_vars(Save)', '', {"EventuallySaved"}),
 ("app is not obliged to deliver summaries", "Meeting",
  ' /\\ WF_vars(Summarize)', '', {"SummaryDelivered"}),
 ("crash loses the recording", "Meeting",
  '    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, sent>>',
  "    /\\ audio' = <<>>\n    /\\ UNCHANGED <<notes, transcript, library, vault, index, sent>>",
  {"NothingLost", "Faithful"}),
 ("crash loses the notepad", "Meeting",
  '    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, sent>>',
  "    /\\ notes' = <<>>\n    /\\ UNCHANGED <<audio, transcript, library, vault, index, sent>>",
  {"NotesAreUsers"}),
 ("crash wipes the saved meetings", "Meeting",
  '    /\\ UNCHANGED <<audio, notes, transcript, library, vault, index, sent>>',
  "    /\\ library' = <<>>\n    /\\ UNCHANGED <<audio, notes, transcript, vault, index, sent>>",
  {"LibraryIsKept"}),
 ("crash throws the meeting away", "Meeting",
  'IF phase = "recording" THEN "stopped" ELSE phase', '"idle"', {"PhaseOrder", "IdleIsClean"}),
 ("stop skips processing and saving", "Meeting",
  '    /\\ phase = "recording"\n    /\\ phase\' = "stopped"',
  '    /\\ phase = "recording"\n    /\\ phase\' = "idle"', {"PhaseOrder", "IdleIsClean"}),
 ("saved meeting is uploaded", "Meeting",
  "    /\\ UNCHANGED <<vault, index, pending, shown, sent>>",
  "    /\\ UNCHANGED <<vault, index, pending, shown>>\n    /\\ sent' = {\"note\"}", {"NoEgress"}),
 ("saving a meeting drops the earlier ones", "Library",
  "library' = Append(library,\n                [mine |-> notes, ai |-> ai, transcript |-> Render(transcript)])",
  "library' = <<[mine |-> notes, ai |-> ai, transcript |-> Render(transcript)]>>",
  {"LibraryIsKept", "LibraryIsUsers"}),
 ("saving a meeting rewrites an earlier one", "Library",
  "library' = Append(library,\n                [mine |-> notes, ai |-> ai, transcript |-> Render(transcript)])",
  "library' = Append([m \\in 1..Len(library) |-> [library[m] EXCEPT !.ai = {}, !.mine = <<>>]],\n                [mine |-> notes, ai |-> ai, transcript |-> Render(transcript)])",
  {"LibraryIsKept", "LibraryIsUsers"}),
 ("re-diarizing reaches into a saved meeting", "Library",
  "    /\\ transcript' = [transcript EXCEPT ![i].speaker = s]\n    /\\ UNCHANGED <<phase, audio, notes, library, vault, index, volatile, sent>>",
  "    /\\ transcript' = [transcript EXCEPT ![i].speaker = s]\n    /\\ library' = [m \\in 1..Len(library) |-> [library[m] EXCEPT !.mine = <<>>]]\n    /\\ UNCHANGED <<phase, audio, notes, vault, index, volatile, sent>>",
  {"LibraryIsUsers"}),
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
  "library, vault,\n                   llm, pending, shown, ask, summary, sent>>",
  "library,\n                   llm, pending, shown, ask, summary, sent>>\n    /\\ vault' = [vault EXCEPT ![n] = NoNote]",
  {"VaultReadOnly"}),
 ("app is not obliged to answer lookups", "Vault",
  'WF_vars(AnswerLookup) /\\ ', '', {"LookupAnswered"}),
 ("app is not obliged to re-index", "Vault",
  '        /\\ \\A n \\in NoteIds : WF_vars(Reindex(n))', '', {"IndexCatchesUp"}),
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
