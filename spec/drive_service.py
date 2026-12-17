#!/usr/bin/env python3
"""Run the real service the way the Mac and Windows apps do, record what its
core does, and check the record against the spec.

    spec/drive_service.py SERVICE DEMO_ENGINE DEMO_CHECKER TRACE_FILE

SERVICE is elg-service, DEMO_ENGINE elg-engine-demo and
DEMO_CHECKER elg-checker-demo (all built by cargo).  DEMO_CHECKER may be
installed=MODELS_DIR instead: the real elg-checker beside SERVICE, with the
judge downloaded to MODELS_DIR (scripts/get-models.sh puts it in checker-2/).  The scenario types an
agenda, lets the checker suggest, confirms one by hand, holds the cursor on
a line while its suggestion arrives, stops while somebody is in the middle of a
sentence and asks to save at once.  It fails if the app misbehaves in a way
it can see itself (the last sentence missing from the saved meeting); the
trace is then checked with spec/trace.py.
"""
import json, os, queue, subprocess, sys, tempfile, threading, time

service, engine, checker, trace = sys.argv[1:5]
work = tempfile.mkdtemp()
data, vault = os.path.join(work, "data"), os.path.join(work, "vault")
os.makedirs(vault)
env = dict(os.environ, ELG_TRACE=os.path.abspath(trace), ELG_CHECKER=checker)
# "installed=MODELS": the real checker, found the way an installed app finds
# it: elg-checker beside the service, its model in the data folder.
if checker.startswith("installed="):
    os.makedirs(os.path.join(data, "models"))
    os.symlink(os.path.abspath(checker.split("=", 1)[1]), os.path.join(data, "models", "checker-2"))
    env.pop("ELG_CHECKER")
if os.path.exists(trace): os.remove(trace)
p = subprocess.Popen([service], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8", env=env)
replies, state, ids = queue.Queue(), {}, [0]

def read():
    for line in p.stdout:
        m = json.loads(line)
        if "state" in m: state.update(m["state"])
        if "id" in m and m["id"]: replies.put(m)
threading.Thread(target=read, daemon=True).start()

def send(cmd, wait=True, **args):
    ids[0] += 1
    p.stdin.write(json.dumps({"id": ids[0], "cmd": cmd, **args}) + "\n"); p.stdin.flush()
    if not wait: return ids[0]
    while True:
        r = replies.get(timeout=60)
        if r["id"] == ids[0]:
            if not r["ok"]: sys.exit(f"{cmd}: {r['error']}")
            return r

def until(what, test, timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        if test(): return
        time.sleep(0.05)
    sys.exit(f"timed out waiting for {what}; notes were {state.get('notes')!r}")

# The app's side of the notes: what it shows, and how many suggestions it has shown.
shown = {"notes": "", "rev": 0, "ticks": 0}
def adopt():
    if state.get("notes_rev", 0) != shown["rev"]:
        shown.update(notes=state["notes"], rev=state["notes_rev"], ticks=state.get("ticks_made", 0))
def type_notes(text, line):
    shown["notes"] = text
    send("set_notes", text=text, line=line, seen_ticks=shown["ticks"])

send("open", data_dir=data, vault=vault, engine=engine)
send("start", title="Pricing sync")
# The agenda is written while everyone arrives: nothing is listened to yet.
agenda = "# Agenda\n- [ ] annual discount\n- [ ] migration email\n- [ ] enterprise tier\n"
type_notes(agenda, 4)
time.sleep(1)
assert state["phase"] == "ready" and not state["segments"], "the app listened before the meeting was started"
send("begin")
# The checker notes the moment "annual discount" is settled (the demo's third line).
until("the annual discount suggestion", lambda: "[ ] annual discount ✓?" in state.get("notes", ""))
adopt()
# Typing goes on below; the app had shown it.
type_notes(shown["notes"] + "Anna asks about the timeline\n", 5)
# The cursor sits on "migration email" while it is said: its suggestion waits.
send("set_line", line=2)
until("the migration email turn", lambda: any("migration email" in s["text"] for s in state.get("segments", [])))
time.sleep(0.5)
assert "migration email ✓" not in state["notes"], "a suggestion landed on the line the cursor is on"
send("set_line", line=5)
until("the held suggestion to land", lambda: "[ ] migration email ✓?" in state.get("notes", ""))
adopt()
# Ctrl/Cmd+Enter on the first item: the user confirms it, and it is theirs from now on.
send("toggle_line", index=1)
adopt()
assert "[x] annual discount ✓ " in state["notes"], state["notes"]
# Stop while somebody is in the middle of a sentence, and save straight away.
said = len(state["segments"])
until("somebody to start talking", lambda: (state.get("speaking") or {}).get("now") and len(state["segments"]) == said, timeout=40)
send("stop")
saving = send("save", wait=False)
while True:
    r = replies.get(timeout=60)
    if r["id"] == saving: break
if not r["ok"]: sys.exit(f"save: {r['error']}")
saved = r["result"]["saved"]
# The meeting and its transcript, as saved in the vault.
transcript = "".join(open(os.path.join(d, f), encoding="utf-8").read() for d, _, fs in os.walk(vault) for f in fs if f.endswith(".md"))
p.stdin.close(); p.wait(timeout=30)
log = [json.loads(l) for l in open(trace, encoding="utf-8")]
final = [e for e in log if e["ev"] == "segment"][-1]["transcript"][-1]["w"]
assert final in transcript, f"the sentence said at the stop is not in the saved meeting: {final!r}"
assert not any(e["ev"] == "lost" for e in log), "speech was lost"
print(f"drove the service: {len(log)} recorded changes, the sentence said at the stop was kept ({final!r})")
