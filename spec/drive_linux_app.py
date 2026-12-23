#!/usr/bin/env python3
"""Run the real Linux app (GTK), record what its core does, and
check the record with spec/trace.py.

    xvfb-run dbus-run-session -- spec/drive_linux_app.py APP DEMO_ENGINE DEMO_CHECKER TRACE_FILE

APP is the elg binary.  It opens on the screen it is given, in folders of its
own.  GTK tells a screen reader nothing without one, so Broadway will not do.  The meeting is started and stopped
the way an assistant does it (elg-mcp's request file); the stop comes
while somebody is in the middle of a sentence, and the app saves by itself
after its countdown.  Fails if that sentence is not in the saved meeting, or
if a control the keyboard reaches has no name for a screen reader to say.
"""
import json, os, subprocess, sys, tempfile, time

app, engine, checker, trace = sys.argv[1:5]
work = tempfile.mkdtemp()
env = dict(os.environ, XDG_DATA_HOME=f"{work}/data", XDG_CONFIG_HOME=f"{work}/config",
           ELG_VAULT=f"{work}/vault", ELG_ENGINE=engine, ELG_CHECKER=checker,
           ELG_TRACE=os.path.abspath(trace), GSK_RENDERER="cairo")
for d in ("data/elg", "config", "vault"): os.makedirs(f"{work}/{d}", exist_ok=True)
if os.path.exists(trace): os.remove(trace)
data = f"{work}/data/elg"
subprocess.run(["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method",
                "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled", "<true>"], check=True, stdout=subprocess.DEVNULL)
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

said = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts", "said.py")
nameless = []
def names(screen):
    """Every control on this screen has a name.  With the system's Python: it has the bindings."""
    if subprocess.run(["/usr/bin/python3", said, screen], timeout=60).returncode: nameless.append(screen)

def until(what, test, timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        if test(): return
        time.sleep(0.05)
    sys.exit(f"timed out waiting for {what}; the app said:\n" + open(f"{work}/app.log").read()[-3000:])

try:
    until("the app to open", lambda: log(), 30)
    time.sleep(1); names("home")
    ask("start", "Pricing sync")
    until("three turns", lambda: any(e["ev"] == "segment" and len(e["transcript"]) >= 3 for e in log()))
    names("meeting")
    # Stop while somebody is talking.
    until("somebody to start talking", lambda: (lambda l: l[-1]["unheard"] and l[-1]["captured"] == l[-1]["answered"])(log()), 40)
    ask("stop")
    until("the app to save", lambda: any(e["ev"] == "save" for e in log()), 60)
    time.sleep(1); names("saved")
finally:
    p.terminate(); p.wait(timeout=10)
assert not nameless, f"a control has no name on: {', '.join(nameless)}"
entries = log()
assert not any(e["ev"] == "lost" for e in entries), "speech was lost"
stop = next(e for e in entries if e["ev"] == "stop")
final = [e for e in entries if e["ev"] == "segment"][-1]["transcript"][-1]["w"]
saved = "".join(open(os.path.join(d, f), encoding="utf-8").read() for d, _, fs in os.walk(f"{work}/vault") for f in fs if f.endswith(".md"))
assert stop["captured"] > stop["answered"], "the stop did not come while somebody was talking"
assert final in saved, f"the sentence said at the stop is not in the saved meeting: {final!r}"
print(f"drove the Linux app: {len(entries)} recorded changes, the sentence said at the stop was kept ({final!r})")
