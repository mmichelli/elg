#!/usr/bin/env python3
"""Run the real service the way the Mac and Windows apps do, record what its
core does, and check the record against the spec.

    spec/drive_service.py SERVICE DEMO_ENGINE DEMO_CHECKER TRACE_FILE

SERVICE is elg-service, DEMO_ENGINE elg-engine-demo and
DEMO_CHECKER elg-checker-demo (all built by cargo).  DEMO_CHECKER may be
installed=MODELS_DIR instead: the real elg-checker beside SERVICE, with the
models downloaded to MODELS_DIR (scripts/get-models.sh puts them in meaning-1/).
The scenario types an agenda, lets the checker note when an item came up, ticks
one by hand, holds the cursor on a line while its moment arrives, sees the
answer to a question that was asked and puts it away, stops while somebody is in the middle of a
sentence and asks to save at once.  It fails if the app misbehaves in a way
it can see itself (the last sentence missing from the saved meeting); the
trace is then checked with spec/trace.py.
"""
import json, os, queue, subprocess, sys, tempfile, threading, time

service, engine, checker, trace = sys.argv[1:5]
work = tempfile.mkdtemp()
data, vault = os.path.join(work, "data"), os.path.join(work, "vault")
os.makedirs(vault)
# One question the demo's meeting asks has an answer in the vault.
os.makedirs(os.path.join(vault, "Q&A"))
with open(os.path.join(vault, "Q&A", "Pricing.md"), "w", encoding="utf-8") as f:
    f.write("## Does the enterprise tier keep its minimum?\n\nYes, **twelve months**.\n")
env = dict(os.environ, ELG_TRACE=os.path.abspath(trace), ELG_CHECKER=checker)
# "installed=MODELS": the real checker, found the way an installed app finds
# it: elg-checker beside the service, its model in the data folder.
if checker.startswith("installed="):
    os.makedirs(os.path.join(data, "models"))
    os.symlink(os.path.abspath(checker.split("=", 1)[1]), os.path.join(data, "models", "meaning-1"))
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

# The app's side of the notes: what it shows, and how many moments it has shown.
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
# Everyone is around the table: the meeting is held in the room, chosen before it listens.
send("set_in_room", on=True)
send("begin")
# The checker notes the moment "annual discount" comes up (the demo's third line).
until("the annual discount to come up", lambda: "[ ] annual discount 💬" in state.get("notes", ""))
adopt()
# Typing goes on below; the app had shown it.
type_notes(shown["notes"] + "Anna asks about the timeline\n", 5)
# The cursor sits on "migration email" while it is said: its moment waits.
send("set_line", line=2)
# Somebody asks about the enterprise tier: the answer comes up, and the notes stay as they are.
until("the answer about the enterprise tier", lambda: state.get("answer"))
assert state["answer"]["text"] == "Yes, twelve months.", state["answer"]
assert "twelve" not in state["notes"], "an answer was written in the notes"
send("put_away")
assert not state["answer"], "the answer stayed after it was put away"
until("the migration email turn", lambda: any("migration email" in s["text"] for s in state.get("segments", [])))
time.sleep(0.5)
assert "migration email 💬" not in state["notes"], "a moment landed on the line the cursor is on"
send("set_line", line=5)
until("the held moment to land", lambda: "[ ] migration email 💬" in state.get("notes", ""))
adopt()
# Ctrl/Cmd+Enter on the first item: the user ticks it, and it is theirs from now on.
lines = shown["notes"].split("\n")
lines[1] = send("tick_line", text=lines[1])["result"]["text"]
type_notes("\n".join(lines), 1)
until("the item the user ticked", lambda: "[x] annual discount ✓ " in state["notes"])
adopt()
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
