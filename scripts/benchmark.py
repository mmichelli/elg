#!/usr/bin/env python3
"""How much Elg asks of a computer, measured on a real meeting recording.

    scripts/benchmark.py ENGINE MODELS MEETING.wav [--minutes N] [--checker CHECKER] [--live] [--languages en,no] [--provider cpu|coreml]

ENGINE is elg-engine, MODELS the models folder (scripts/get-models.sh), and
MEETING.wav a 16 kHz mono recording.  The first N minutes (default 5) are
played to the engine as if heard live (--real-time), as the people on the
call.  Reported:

  - how far behind the transcript runs: for each sentence, from when its
    last word was spoken to when its text arrived
  - how long after a turn began its first words were on screen.  With
    --live the engine is run as it is while the transcript is open, and
    reports words while they are being said; without, a turn is first seen
    when it is finished
  - the engine's processor use (in cores, averaged over the run) and its
    peak memory
  - with --checker (elg-checker), how long the checklist checker takes for
    each sentence against a five-item agenda, and its peak memory

--languages says what is spoken, as Settings does (en, or en,no): with one
language nothing is told apart, and Norwegian goes to its own speech model.
Without it the engine takes any language, as it does before Settings is filled in.

A free test meeting: the AMI Meeting Corpus (CC BY 4.0), e.g.
https://groups.inf.ed.ac.uk/ami/AMICorpusMirror/amicorpus/ES2002a/audio/ES2002a.Mix-Headset.wav
Linux and macOS.
"""
import json, os, platform, statistics, subprocess, sys, tempfile, threading, time, wave

def args():
    a = sys.argv[1:]
    def opt(name, default):
        if name in a:
            i = a.index(name); v = a[i + 1]; del a[i:i + 2]; return v
        return default
    minutes, checker = float(opt("--minutes", 5)), opt("--checker", None)
    live = "--live" in a
    if live: a.remove("--live")
    # On a Mac: --provider coreml runs the speech models on Apple's runtime, to compare with the processor.
    extra = (["--live"] if live else []) + [x for name in ("--provider", "--languages") if name in a for x in (name, opt(name, ""))]
    if len(a) != 3: sys.exit(__doc__)
    return a[0], a[1], a[2], minutes, checker, extra

def clip(path, minutes):
    """The first minutes of the recording, as a file of their own."""
    with wave.open(path) as w:
        if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (16000, 1, 2): sys.exit(f"{path}: must be 16 kHz mono, 16 bit")
        frames = w.readframes(int(minutes * 60 * 16000))
    out = tempfile.NamedTemporaryFile(suffix=".wav", delete=False).name
    with wave.open(out, "wb") as w:
        w.setframerate(16000); w.setnchannels(1); w.setsampwidth(2); w.writeframes(frames)
    return out, len(frames) / 2 / 16000

def cpu_seconds(pid):
    """Processor time a process has used so far: user and system, all threads."""
    t = subprocess.run(["ps", "-o", "time=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    if not t: return None
    days, _, t = t.rpartition("-")
    parts = [float(x) for x in t.split(":")]
    while len(parts) < 3: parts.insert(0, 0.0)
    return (float(days) if days else 0) * 86400 + parts[0] * 3600 + parts[1] * 60 + parts[2]

def memory_mb(pid):
    r = subprocess.run(["ps", "-o", "rss=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return int(r) / 1024 if r else None

class Watch:
    """Samples a process's memory once a second while it runs."""
    def __init__(self, pid):
        self.pid, self.peak, self.done = pid, 0.0, False
        threading.Thread(target=self.run, daemon=True).start()
    def run(self):
        while not self.done:
            m = memory_mb(self.pid)
            if m: self.peak = max(self.peak, m)
            time.sleep(1)

def engine_run(engine, models, wav, extra):
    live = "--live" in extra
    p = subprocess.Popen([engine, "--models", models, "--system-wav", wav, "--real-time"] + extra,
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    watch, lags, segments, cpu = Watch(p.pid), [], [], 0.0
    # When the first words of each turn were on screen, by when the turn began; and how long after it began.
    said, seen = {}, []
    started = time.time()
    # The engine plays the recording to its end and finishes by itself.  It is not asked to stop:
    # a "stop" timed from here would cut the last words off whenever the engine was slow to start.
    for line in p.stdout:
        try: e = json.loads(line)
        except ValueError: continue
        if e.get("event") == "lag": lags.append(e["seconds"])
        elif e.get("event") == "saying" and e["text"]: said.setdefault(round(e["at"]), time.time() - started)
        elif e.get("event") == "segment":
            segments.append(e["text"])
            first = min((t for at, t in said.items() if abs(at - e["at"]) <= 1), default=time.time() - started)
            seen.append(first - e["at"])
        c = cpu_seconds(p.pid)
        if c is not None: cpu = c
    p.stdin.close(); p.wait(); watch.done = True
    return lags, segments, seen, cpu / (time.time() - started), watch.peak

def checker_run(checker, models, segments):
    agenda = ["budget", "the remote control design", "who does the user interface", "next meeting", "project timeline"]
    p = subprocess.Popen([checker, "--models", os.path.join(models, "meaning-1")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    watch, times = Watch(p.pid), []
    for i, turn in enumerate(segments):
        t = time.time()
        p.stdin.write(json.dumps({"id": i + 1, "before": "\n".join(segments[max(0, i - 7):i])[-900:], "turn": turn, "lang": "", "items": agenda}) + "\n"); p.stdin.flush()
        p.stdout.readline()
        times.append(time.time() - t)
    p.stdin.close(); p.wait(); watch.done = True
    return times, watch.peak

def pct(xs, q):
    xs = sorted(xs); return xs[min(len(xs) - 1, int(q * len(xs)))]

def main():
    engine, models, meeting, minutes, checker, extra = args()
    live = "--live" in extra
    wav, seconds = clip(meeting, minutes)
    print(f"{platform.platform()}, {os.cpu_count()} cores; {seconds / 60:.1f} minutes of {os.path.basename(meeting)}, played live", flush=True)
    lags, segments, seen, cores, peak = engine_run(engine, models, wav, extra)
    os.remove(wav)
    if not lags: sys.exit("the engine transcribed nothing: are the models in place?")
    print(f"transcript: {len(segments)} sentences; behind by {statistics.median(lags):.1f} s typically, {pct(lags, 0.95):.1f} s at worst for 19 in 20, {max(lags):.1f} s once")
    print(f"first words of a turn on screen {statistics.median(seen):.1f} s after it began typically, {pct(seen, 0.9):.1f} s for 9 in 10" + (" (words shown as they are said)" if live else " (shown when the turn is finished)"))
    print(f"engine: {cores:.2f} cores on average, {peak:.0f} MB at most")
    if checker:
        times, cpeak = checker_run(checker, models, segments)
        print(f"checklist checker: {statistics.median(times) * 1000:.0f} ms per sentence against 5 items typically, {pct(times, 0.95) * 1000:.0f} ms for 19 in 20; {cpeak:.0f} MB at most")

if __name__ == "__main__":
    main()
