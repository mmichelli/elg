#!/usr/bin/env python3
"""Check a recorded run of the real app against the spec.

    ELG_TRACE=run.jsonl <run the app, the service or a test>
    spec/trace.py /path/to/tla2tools.jar run.jsonl [more.jsonl ...]

Each file is what the app's core recorded (crates/core/src/trace.rs).  It is
accepted when steps of MeetingNotes lead from every recorded state to the
next while the spec's properties hold (TraceMeetingNotes.tla).  When it is
not, this prints the first entry the spec cannot reach, and the one before.

    spec/trace.py /path/to/tla2tools.jar --selftest

checks that the recorded runs in spec/traces/ are judged as their names say:
good-*.jsonl accepted, bad-*.jsonl rejected.  The bad ones are good runs with
one thing broken, the way a bug in the app would break them; a checker that
accepted them would be checking nothing.
"""
import json, os, re, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SILENT = 8

def tla(v):
    """A JSON value as a TLA+ value.  Every word gets a "t:" prefix, so no
    recorded word can collide with the spec's own markers ("none", "absent")."""
    if isinstance(v, bool): return "TRUE" if v else "FALSE"
    if isinstance(v, int): return str(v)
    if isinstance(v, str): return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(v, list): return "<<" + ", ".join(tla(x) for x in v) + ">>"
    if isinstance(v, dict): return "[" + ", ".join(f"{k} |-> {tla(x)}" for k, x in v.items()) + "]"
    raise ValueError(v)

def word(w): return "t:" + w

def load(path):
    log = [json.loads(l) for l in open(path, encoding="utf-8") if l.strip()]
    if not log or log[0]["ev"] != "init":
        sys.exit(f"{path}: a trace has to start with the app starting on no open meeting ('init')")
    entries, judged, topics = [], [], set()
    for i, e in enumerate(log):
        notes = [{"w": word(n["w"]), "box": n["box"], "tick": n["tick"], "yours": n["yours"]} for n in e["notes"]]
        transcript = [{"w": word(t["w"]), "chan": t["chan"], "keep": t["keep"]} for t in e["transcript"]]
        settles = [word(s) for s in e.get("about", [])]
        topics |= {n["w"] for n in notes} | {t["w"] for t in transcript} | set(settles)
        if e.get("seg"):
            judged.append({"w": transcript[e["seg"] - 1]["w"], "about": sorted(set(settles))})
        entries.append({"ev": e["ev"], "phase": e["phase"], "captured": e["captured"], "answered": e["answered"],
                        "notes": notes, "transcript": transcript, "seg": e.get("seg", 0), "about": settles})
    # What each captured chunk held: the answers come in the order the chunks were captured
    # (the engine's contract), so the n-th chunk of a meeting is its n-th answer - a segment's
    # words, or none.  A chunk never answered was lost; the spec has no step that loses one.
    meeting, answers = [], []
    def close():
        chunks = [a for a in answers]
        room = any(log[k].get("room", False) for k in meeting)
        n = max([entries[k]["captured"] for k in meeting] + [len(chunks)])
        audio = [chunks[x] if x < len(chunks) else {"chan": "mic", "topic": word("(never answered)"), "room": room} for x in range(n)]
        for k in meeting: entries[k]["audio"] = audio
    for k, e in enumerate(log):
        if e["ev"] in ("start", "prepare", "start_event", "follow_up", "bring_in") or (e["ev"] in ("init", "crash") and k > 0 and log[k - 1]["phase"] == "idle"):
            close(); meeting, answers = [], []
        if e["ev"] == "segment":
            t = e["transcript"][-1]
            answers.append({"chan": t["chan"], "topic": word(t["w"]), "room": e.get("room", False)})
        elif e["ev"] == "nothing":
            for _ in range(e["answered"] - (log[k - 1]["answered"] if k else 0)):
                answers.append({"chan": "mic", "topic": word("(no words)"), "room": e.get("room", False)})
        meeting.append(k)
    close()
    topics |= {c["topic"] for e in entries for c in e["audio"]}
    # One segment, several judgements (asked again after an edit): it settles all of them.
    merged = {}
    for j in judged: merged.setdefault(j["w"], set()).update(j["about"])
    judgements = [{"w": w, "about": sorted(s)} for w, s in merged.items()]
    return log, entries, judgements, topics

def module(entries, judgements, topics):
    js = ", ".join(f'[w |-> {tla(j["w"])}, about |-> {{{", ".join(tla(s) for s in j["about"])}}}]' for j in judgements)
    return ("---- MODULE TraceData ----\n"
            f"TraceTopics == {{{', '.join(tla(t) for t in sorted(topics))}}}\n"
            f"Judgements == <<{js}>>\n"
            "Log == <<\n  " + ",\n  ".join(tla(e) for e in entries) + "\n>>\n====\n")

def config(entries, goal):
    chunks = max([len(e["audio"]) for e in entries] + [1])
    lines = max([len(e["notes"]) for e in entries] + [1]) + 1
    meetings = sum(e["ev"] in ("start", "prepare") for e in entries) + 1
    feats = '"editor", "checklist", "edit", "crash", "hush"' + (', "summary"' if any(e["ev"] == "keep" for e in entries) else "") \
        + (', "room"' if any(c["room"] for e in entries for c in e["audio"]) else "")
    return f"""INIT TraceInit
NEXT TraceNext
CONSTANTS
    Topics <- TraceTopics
    Judged <- TraceJudged
    NoteIds = {{}}
    Remote = {{"s1"}}
    Kinds = {{"other"}}
    MaxChunks = {chunks}
    MaxNotes = {lines}
    MaxMeetings = {meetings}
    Features = {{{feats}}}
    Silent = {SILENT}
    Goal = {goal}
CONSTRAINT Bounded
INVARIANTS
    NotYet
    TypeOK
    InFlightIsTyped
    KeyboardStaysWithNotes
    IdleIsClean
    NothingHeardBeforeStart
PROPERTIES
    PhaseOrder
    OnlyYouStart
    NothingLost
    NewLinesKept
    KeepIsUsers
    NotesAreUsers
    DeliverIsTyped
    TypedStays
    EditorIsUsers
    TickGrounded
    UserTickWins
    CheckerOnlyNotes
    DecidedStaysDecided
    ConfirmKeepsCitation
    MentionsKept
"""

def tlc(jar, work, goal, entries):
    with open(os.path.join(work, "Trace.cfg"), "w") as f: f.write(config(entries, goal))
    out = subprocess.run(["java", "-XX:+UseParallelGC", "-cp", jar, "tlc2.TLC", "-workers", "auto", "-deadlock",
                          "-metadir", os.path.join(work, f"meta{goal}"), "-config", "Trace.cfg", "TraceMeetingNotes"],
                         cwd=work, capture_output=True, text=True).stdout
    if "Invariant NotYet is violated" in out: return "reached", out
    broken = re.findall(r"(?:Invariant|Action property|property) (\w+) is violated", out)
    if broken: return "broken:" + broken[0], out
    if "No error has been found" in out: return "unreached", out
    return "error", out

def check(jar, path, quiet=False):
    log, entries, judgements, topics = load(path)
    with tempfile.TemporaryDirectory() as work:
        shutil.copy(os.path.join(HERE, "MeetingNotes.tla"), work)
        shutil.copy(os.path.join(HERE, "TraceMeetingNotes.tla"), work)
        with open(os.path.join(work, "TraceData.tla"), "w", encoding="utf-8") as f: f.write(module(entries, judgements, topics))
        result, out = tlc(jar, work, len(entries), entries)
        if result == "reached":
            if not quiet: print(f"accepted  {path}: all {len(entries)} recorded changes are steps of the spec")
            return True
        if result == "error":
            print(out[-3000:]); sys.exit(f"{path}: TLC could not check this trace")
        if result.startswith("broken:"):
            if not quiet: print(f"REJECTED  {path}: the run breaks {result[7:]}\n" + "\n".join(out.splitlines()[-40:]))
            return False
        # Find the first entry the spec cannot reach.
        lo, hi = 1, len(entries)          # lo is reachable, hi is not
        while hi - lo > 1:
            mid = (lo + hi) // 2
            if tlc(jar, work, mid, entries)[0] == "reached": lo = mid
            else: hi = mid
        if not quiet:
            print(f"REJECTED  {path}: no steps of the spec lead to entry {hi} ({log[hi - 1]['ev']})")
            print(f"  entry {lo}: {json.dumps(log[lo - 1], ensure_ascii=False)}")
            print(f"  entry {hi}: {json.dumps(log[hi - 1], ensure_ascii=False)}")
        return False

def main():
    if len(sys.argv) < 3: sys.exit(__doc__)
    jar = os.path.abspath(sys.argv[1])
    if sys.argv[2] == "--selftest":
        d = os.path.join(HERE, "traces"); ok = True
        for name in sorted(os.listdir(d)):
            if not name.endswith(".jsonl"): continue
            want = name.startswith("good-")
            got = check(jar, os.path.join(d, name), quiet=True)
            ok &= got == want
            print(f"{'ok  ' if got == want else 'FAIL'}  {name}: {'accepted' if got else 'rejected'}")
        sys.exit(0 if ok else 1)
    sys.exit(0 if all([check(jar, p) for p in sys.argv[2:]]) else 1)

if __name__ == "__main__":
    main()
