#!/usr/bin/env python3
"""Run the real Linux app (GTK) headless, record what its core does, and
check the record with spec/trace.py.

    dbus-run-session -- spec/drive_linux_app.py APP DEMO_ENGINE DEMO_CHECKER TRACE_FILE

APP is the notetaker binary.  It runs on GTK's Broadway backend (needs
gtk4-broadwayd), in folders of its own.  The meeting is started and stopped
the way an assistant does it (notetaker-mcp's request file); the stop comes
while somebody is in the middle of a sentence, and the app saves by itself
after its countdown.  Fails if that sentence is not in the saved meeting.
"""
import json, os, subprocess, sys, tempfile, time

app, engine, checker, trace = sys.argv[1:5]
work = tempfile.mkdtemp()
env = dict(os.environ, XDG_DATA_HOME=f"{work}/data", XDG_CONFIG_HOME=f"{work}/config",
           NOTETAKER_VAULT=f"{work}/vault", NOTETAKER_ENGINE=engine, NOTETAKER_CHECKER=checker,
           NOTETAKER_TRACE=os.path.abspath(trace), GDK_BACKEND="broadway", BROADWAY_DISPLAY=":7")
for d in ("data/notetaker", "config", "vault"): os.makedirs(f"{work}/{d}", exist_ok=True)
if os.path.exists(trace): os.remove(trace)
data = f"{work}/data/notetaker"
display = subprocess.Popen(["gtk4-broadwayd", ":7"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
p = subprocess.Popen([app], env=env, stdout=subprocess.DEVNULL, stderr=open(f"{work}/app.log", "w"))

def log():
    try: return [json.loads(l) for l in open(trace, encoding="utf-8")]
    except FileNotFoundError: return []

def ask(cmd, title=""):
    req = {"id": int(time.time() * 1e6), "cmd": cmd, "title": title, "at": int(time.time())}
    with open(f"{data}/control-request.json.tmp", "w") as f: json.dump(req, f)
    os.replace(f"{data}/control-request.json.tmp", f"{data}/control-request.json")
    for _ in range(100):
        time.sleep(0.15)
        try: a = json.load(open(f"{data}/control-answer.json"))
        except (FileNotFoundError, ValueError): continue
        if a["id"] == req["id"]:
            if not a["ok"]: sys.exit(f"{cmd}: {a['text']}")
            return a["text"]
    sys.exit(f"the app did not answer {cmd}")

def until(what, test, timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        if test(): return
        time.sleep(0.05)
    sys.exit(f"timed out waiting for {what}; the app said:\n" + open(f"{work}/app.log").read()[-3000:])

try:
    until("the app to open", lambda: log(), 30)
    ask("start", "Pricing sync")
    until("three turns", lambda: any(e["ev"] == "segment" and len(e["transcript"]) >= 3 for e in log()))
    # Stop while somebody is talking.
    until("somebody to start talking", lambda: (lambda l: l[-1]["unheard"] and l[-1]["captured"] == l[-1]["answered"])(log()), 40)
    ask("stop")
    until("the app to save", lambda: any(e["ev"] == "save" for e in log()), 60)
finally:
    p.terminate(); p.wait(timeout=10); display.terminate()
entries = log()
assert not any(e["ev"] == "lost" for e in entries), "speech was lost"
stop = next(e for e in entries if e["ev"] == "stop")
final = [e for e in entries if e["ev"] == "segment"][-1]["transcript"][-1]["w"]
saved = "".join(open(os.path.join(d, f), encoding="utf-8").read() for d, _, fs in os.walk(f"{work}/vault") for f in fs if f.endswith(".md"))
assert stop["captured"] > stop["answered"], "the stop did not come while somebody was talking"
assert final in saved, f"the sentence said at the stop is not in the saved meeting: {final!r}"
print(f"drove the Linux app: {len(entries)} recorded changes, the sentence said at the stop was kept ({final!r})")
