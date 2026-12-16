# Elg for developers

How Elg is built, how to build it, and how its promises are checked.

## Building the Linux app

Needs Rust, GTK 4.12+ and libadwaita 1.5+ (`pacman -S gtk4 libadwaita` on Arch,
`apt install libgtk-4-dev libadwaita-1-dev` on Ubuntu).

    cargo run --release -p elg

The first start asks for your Obsidian vault folder. To try it without a
microphone, use the scripted demo engine:

    ELG_ENGINE=target/release/elg-engine-demo cargo run --release -p elg

## Building the Mac app

Needs Xcode 16+, Rust and CMake, on macOS 14 or later:

    apps/mac/make-app.sh        # produces "target/Elg.app" and target/Elg.dmg

## Building the Windows app

Needs the .NET 8 SDK, Rust, CMake and LLVM (Clang), on Windows 10 or 11:

    cargo build --release -p elg-service -p elg-engine-demo
    dotnet publish apps/windows/Elg.csproj -c Release -p:Platform=x64 -o out
    copy target\release\elg-service.exe out\
    copy target\release\elg-engine-demo.exe out\
    out\Elg.exe

The Mac (SwiftUI) and Windows (WinUI 3) apps are thin native views. All logic
lives in `crates/core`; they reach it through `crates/service`, a helper
process spoken to over standard input/output (no network, no FFI, no `unsafe`).
Every push builds all three apps in GitHub Actions and uploads them as artifacts.

## Layout

- `crates/core` – shared logic for all platforms (meeting state, crash-safe
  storage, vault index, Markdown export). No `unsafe`.
- `crates/gtk` – the Linux app (GTK 4 / libadwaita).
- `crates/mcp` – `elg-mcp`, the server an AI assistant uses to look after the app.
- `crates/engine` – the transcription engine (a helper process that links a C++ model runtime).
- `crates/writer` – `elg-writer`, the helper that writes the notes (links llama.cpp, C++). These two
  helpers are the only places C++ runs, each in a process of its own; build the writer with
  `scripts/build-writer.sh` (needs CMake and Clang).
- `crates/engine-demo` – a scripted stand-in for it.
- `crates/service` – the core as a helper process, for the Mac and Windows apps.
- `packaging/` – PKGBUILD for Arch Linux, the Linux tarball installer, the Windows installer script, and the icon.
- `spec/` – the TLA+ specification (`MeetingNotes.tla`): the promises the app
  makes, as properties, with eleven model-checking configurations. Run
  `./check.sh /path/to/tla2tools.jar` to check them all and
  `./mutants.py /path/to/tla2tools.jar` to confirm every deliberate break is
  caught. A change to a rule changes the spec first. Real runs are checked
  against it too (below).
- `design/` – UI design screens (light and dark) as HTML artboards.
- `docs/superpowers/` – designs and implementation plans.
- `docs/competitors.md` – how Elg compares with Granola and the open-source note-takers.

## The checklist checker

`elg-checker`, beside the app, is told each finished turn and the open
checklist items, one JSON line each way, and answers which items the turn
settled (see `crates/core/src/checker.rs`). It only judges: the core decides
what may be ticked. Any program that speaks the protocol works, which is how
the spec runs use `elg-checker-demo`:

    {"id": 7, "turn": "Pricing stays as it is.", "lang": "en", "items": ["pricing"]}
    {"id": 7, "settled": [0], "kind": "decision"}

The real one (`crates/checker`) is a cross-encoder: mDeBERTa-v3 (multilingual
NLI, MIT) fine-tuned to answer "does this turn settle this item?" and "is
this turn a decision / someone taking on a task / a question?". It ticks
above 0.8. The app starts it only when `models/checker/judge.onnx` is there;
`scripts/get-models.sh` fetches it from the `checker-1` release and checks
its sha256.

- `crates/checker/train/data`: the 2,600 labelled turns it was trained on
  (English, Norwegian, mixed; including contrast groups where a decision and
  its deferral, hedge or progress report differ by a few words).
- `crates/checker/eval`: turns it was never trained on. `unseen.jsonl` is
  from kinds of meetings absent from training (clinics, research, building
  sites, families, newsrooms, law firms).
- `crates/checker/train/train.py`: trains, exports to ONNX and reports every
  eval set. Only the vocabulary table is quantised: quantising the layers
  too costs a third of the ticks.

With the model downloaded, the tests run every eval turn through the shipped
program and fail on a single wrong tick, or if fewer than 90% of settled
turns tick:

    ELG_ONNX_RUNTIME=target/release/libonnxruntime.so ELG_CHECKER_MODELS=~/.local/share/elg/models/checker cargo test --release -p elg-checker

(The judge runs on the ONNX Runtime the speech engine ships, found beside
the program when installed; `ELG_ONNX_RUNTIME` names it in development.)

and a whole meeting runs through the service with the checker installed as
an app installs it, then checked against the spec:

    spec/drive_service.py target/release/elg-service target/release/elg-engine-demo installed=~/.local/share/elg/models/checker run.jsonl

## Checking real runs against the spec

Model checking proves the design; it says nothing about the code. So the
code is checked as well. With `ELG_TRACE=/path/run.jsonl`, the core
writes what the spec can see after every change: the phase, each notepad
line's words, box, tick and owner, the transcript, and how many pieces of
speech were captured and answered (`crates/core/src/trace.rs`).
`spec/trace.py` asks TLC whether steps of the spec, and only those, lead
from each recorded state to the next (`spec/TraceMeetingNotes.tla`), with
the spec's properties checked on the way. The checker's real judgements stand
in for the model's. A run the spec does not allow is rejected, and the
first entry that cannot be reached is named.

    spec/trace.py /path/to/tla2tools.jar run.jsonl
    spec/trace.py /path/to/tla2tools.jar --selftest    # spec/traces: good accepted, bad rejected

`spec/drive_service.py` runs the service the way the Mac and Windows apps
do. `spec/drive_linux_app.py` runs the Linux app headless on Broadway. Both
type an agenda and let the demo checker tick it, untick by hand, hold a tick
while the cursor is on its line, and stop while somebody is mid-sentence.
CI runs them on every OS (`spec/ci-trace.sh`), checks the records, and keeps
them with the build.

The engine contract this relies on: the engine says `heard` for each piece
of speech and answers each, in order, with one `segment` or `nothing`. Told
`stop` on its input, it stops listening, finishes what it heard, says `done`
and ends. The apps ask it to stop and do not kill it. A meeting is saved
once every piece is answered.

## Tests

    cargo test --workspace --exclude elg-engine
    spec/check.sh /path/to/tla2tools.jar && spec/mutants.py /path/to/tla2tools.jar
    spec/trace.py /path/to/tla2tools.jar --selftest
