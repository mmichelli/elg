#!/usr/bin/env python3
"""Run the website's demo meeting through Elg's real checklist models.

    site/demo/make.py ELG_CHECKER MODELS_DIR [NAME [LANG]]

NAME defaults to "meeting" (reads meeting.json, writes demo.json); "meeting-no"
reads meeting-no.json and writes demo-no.json.

Sends each turn of meeting.json to elg-checker the way the app does: with
the turns said just before it and the items that have no moment yet.  Writes
demo.json: the meeting plus, for each turn, the items the talk came to at
that turn ("notes") and the kind of turn the checker said it was.  The page
only replays this file; nothing on it is decided by hand.
"""
import json, os, subprocess, sys

checker, models = sys.argv[1], sys.argv[2]
name = sys.argv[3] if len(sys.argv) > 3 else "meeting"
lang = sys.argv[4] if len(sys.argv) > 4 else "en"
here = os.path.dirname(os.path.abspath(__file__))
meeting = json.load(open(os.path.join(here, f"{name}.json")))
p = subprocess.Popen([checker, "--models", models], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
open_items = list(range(len(meeting["agenda"])))
said = []
for n, turn in enumerate(meeting["turns"]):
    items = [meeting["agenda"][i] for i in open_items]
    before = "\n".join(said[-7:])[-900:]
    p.stdin.write(json.dumps({"id": n, "before": before, "turn": turn["said"], "lang": lang, "items": items}) + "\n")
    p.stdin.flush()
    said.append(turn["said"])
    answer = json.loads(p.stdout.readline())
    noted = [open_items[i] for i in answer["about"]]
    turn["notes"], turn["kind"] = noted, answer["kind"]
    open_items = [i for i in open_items if i not in noted]
    print(f"{turn['at']:>3}s {str(answer['kind']):<9} {[meeting['agenda'][i] for i in noted]}  {turn['said'][:60]}")
p.stdin.close()
p.wait()
json.dump(meeting, open(os.path.join(here, name.replace("meeting", "demo") + ".json"), "w"), indent=1, ensure_ascii=False)
