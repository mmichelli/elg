#!/usr/bin/env python3
"""An engine for the builds: 1,200 turns at once, as two hours of talk, then words as they are said, five times a second."""
import json, os, random, sys, threading, time

random.seed(1)
WORDS = "we should look at the pricing before launch and ask the customer about support in january because budget is tight".split()


def tell(**event):
    print(json.dumps(event), flush=True)


def stop_when_told():
    for line in sys.stdin:
        if line.strip() == "stop": os._exit(0)


threading.Thread(target=stop_when_told, daemon=True).start()
for i in range(1200):
    chan = random.choice(["mic", "system"])
    tell(event="heard", chan=chan)
    tell(event="segment", at=i * 6.0, chan=chan, speaker="" if chan == "mic" else random.choice(["Speaker 1", "Speaker 2"]),
         text=" ".join(random.choices(WORDS, k=18)).capitalize() + ".", lang="en")
    time.sleep(0.005)
# Your side has given no sound since before the meeting began, as with a microphone muted at the headset: its ring is dotted again.
tell(event="silent", chan="mic", on=True, at=-200.0)
for i in range(5 * 600):
    tell(event="saying", chan="system", at=7200.0, text=" ".join(WORDS[: 1 + i % len(WORDS)]))
    time.sleep(0.2)
