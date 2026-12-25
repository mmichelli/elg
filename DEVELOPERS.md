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

Needs Xcode 16+, Rust and CMake, on macOS 14.6 or later (before that, a Mac app can't hear what the computer plays):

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
  makes, as properties, with sixteen model-checking configurations, and three
  small modules of their own for what goes on around the app:
  `SharedNote.tla` (a saved note open in the app and in another program at
  once: theirs is never written over, a note that is gone is not put back)
  `FirstRun.tla` (the first time Elg is opened: nothing is fetched or listened
  to unasked, speech comes first, notes that wait for their model are written)
  and `Trouble.tla` (crashes, folders that refuse writes, a damaged meeting
  file, listening that stops by itself: one meeting is one note, nothing
  heard is dropped, a failed save is tried again). Run
  `./check.sh /path/to/tla2tools.jar` to check them all and
  `./mutants.py /path/to/tla2tools.jar` to confirm every deliberate break is
  caught. A change to a rule changes the spec first. Real runs are checked
  against it too (below).
- `design/` – UI design screens (light and dark) as HTML artboards.
- `docs/superpowers/` – designs and implementation plans.
- `docs/competitors.md` – how Elg compares with Granola and the open-source note-takers.
- `docs/product/` – what people say about such apps, the jobs, and the plan.

## The checklist checker

`elg-checker`, beside the app, is told each finished turn, what was said
just before it, and the open checklist items, one JSON line each way. It
answers which items the talk is about now, what kind of turn it was, and
whether it asked a question you have an answer to (see
`crates/core/src/checker.rs`). It only judges: the core decides what is
noted or shown, and it never ticks a box. Any program that speaks the
protocol works, which is how the spec runs use `elg-checker-demo`:

    {"questions": [["Can we host it ourselves?", "Self-hosting?"]]}
    {"id": 7, "before": "So what do we do about pricing?", "turn": "It stays as it is.", "lang": "en", "items": ["pricing"]}
    {"id": 7, "about": [0], "kind": "decision", "answer": null}

The first line tells it the questions in the Q&A folder, each with its
wordings; `answer` is the place of one of them in that list.

When the user asks for the answers to what was just said (Ctrl+Shift+A), the
core waits until whoever is talking has finished and their turn is written
out, then asks with the last turns and gets the questions that fit, best
first (spec: Questions.tla, promise 20):

    {"id": 8, "find": ["Right, the contract.", "How much warning do you need"]}
    {"id": 8, "found": [1, 4]}

The real one (`crates/checker`) uses two multilingual models that turn text
into vectors, neither trained further, and a few fitted weights on top
(`heads.json`):

- `talk.onnx` (multilingual-e5-base, MIT). An item is talked about when the
  last few turns are close to it in meaning, closer than the meeting has been
  so far, and use its words (`talk.rs`). A turn that says all of an item's
  words is about it whatever the rest says.
- `ask.onnx` (paraphrase-multilingual-mpnet-base-v2, Apache 2.0). A question
  is shown its answer only when the match is strong and clearly ahead of the
  next best (`questions.rs`).
- The kind of a turn is read from `talk.onnx`'s vector by a small table.

The app starts it only when `models/meaning-1/heads.json` is there (one
folder per release of the models, so models made for another question are
never used); `scripts/get-models.sh` fetches them from the `meaning-1`
release, which says how well they do, and checks their sha256.

- `crates/checker/train/data`: the labelled turns the kinds were fitted on
  (English, Norwegian, mixed; `SOURCES.md` says where they come from).
- `crates/checker/eval`: turns kept apart for testing.
- `crates/checker/train/`: `export.py` makes the two ONNX files, `vectors.py`
  runs every text through them, `fit.py` fits and measures the weights and
  writes `heads.json`. They are kept as they were run, paths and all: the
  meetings they read are not in this repository.

With the models downloaded, the tests run whole meetings through the shipped
program:

    ELG_ONNX_RUNTIME=target/release/libonnxruntime.so ELG_CHECKER_MODELS=~/.local/share/elg/models/meaning-1 cargo test --release -p elg-checker

(It runs on the ONNX Runtime the speech engine ships, found beside the
program when installed; `ELG_ONNX_RUNTIME` names it in development.)

A whole meeting also runs through the service with the checker installed as
an app installs it, then checked against the spec:

    spec/drive_service.py target/release/elg-service target/release/elg-engine-demo installed=~/.local/share/elg/models/meaning-1 run.jsonl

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
type an agenda and let the demo checker note when each item comes up, tick by hand, hold a note
while the cursor is on its line, and stop while somebody is mid-sentence.
CI runs them on every OS (`spec/ci-trace.sh`), checks the records, and keeps
them with the build.

The engine contract this relies on: the engine says `heard` for each piece
of speech and answers each, in order, with one `segment` or `nothing`. Told
`stop` on its input, it stops listening, finishes what it heard, says `done`
and ends. The apps ask it to stop and do not kill it. A meeting is saved
once every piece is answered. A recording played to it (`--system-wav`,
`--mic-wav`) is heard to its end and then finished the same way, without
being asked, so what it writes does not depend on how fast the computer is.

Beside the contract, and never part of the meeting: while the transcript is
open on screen the app tells the engine so (`live on` on its input, `live
off` when it is closed, `--live` at the start), and the engine then reports
the words of a turn while it is still being said (`saying`). The core shows
them under the transcript and drops them when the turn's `segment` or
`nothing` arrives; they are not saved, not sent to the checker and not in the
record the spec is checked against. The turn is still transcribed as a whole
when it ends: transcribed in pieces, about one word in twenty comes out
different, so the pieces are only for looking at (`crates/engine/src/live.rs`).
The pieces go to the main speech model alone. A turn for NB-Whisper, another
Whisper or a transcription service is written when it ends, as before.

## Measuring

    scripts/benchmark.py target/release/elg-engine MODELS MEETING.wav [--minutes N] [--live] [--languages en,no] [--provider cpu|coreml]

plays a recording of your own to the engine as if it were heard live, and
reports how far behind the transcript runs, how soon a turn's first words are
on screen, the processor use and the peak memory. `--live` runs the engine as
it is while the transcript is open. `--languages` says what is spoken, as
Settings does; without it the engine takes any language. The engine plays the
recording to its end and stops by itself.

`--provider coreml` hands the speech models to Apple's runtime on a Mac
(`coreml:ModelFormat=NeuralNetwork,MLComputeUnits=ALL` to try its settings).
The "Mac benchmark" workflow, run by hand in GitHub Actions, compares it with
the processor on GitHub's virtual M1. It measured worse there (slower, twice
the processor, over 4 GB), so the processor is the default on every computer.

With `ELG_EXPLAIN_LANGUAGES=1` the engine says on standard error, for every turn, what the
detector and the words made of its language and which model wrote it.

What has been measured about the speech engine (words right, languages, voices, memory, and
processor time, before and after each change) is in `docs/research/speech.md`; about the
agenda marks and the answers, and what was tried and dropped, in `docs/research/papers.md`.

## Tests

    cargo test --workspace
    ELG_MODELS=~/.local/share/elg/models cargo test -p elg-engine
    spec/check.sh /path/to/tla2tools.jar && spec/mutants.py /path/to/tla2tools.jar
    spec/trace.py /path/to/tla2tools.jar --selftest

With `ELG_MODELS` the tests that need the speech models run as well; without it they pass
unrun. The computers that run the tests on GitHub have none of the programs a developer has
installed. To see what they will say, give the tests a `PATH` with only what the system
came with.

## The website

`site/` is the page at https://elg.michelli.no/, plain HTML, CSS
and a little JavaScript, published by `.github/workflows/site.yml` whenever
it changes on main. The pages are written by `web/build.py`, each in English
and Norwegian: change the text there, run `python3 web/build.py`, and commit
`site/` with it. Preview it with `python3 -m http.server -d site`.

The meeting it replays is `site/demo/meeting.json`. What is noted beside
its items is not written by hand: `site/demo/make.py` sends every turn through the real
checker, as the app does, and writes `site/demo/demo.json`:

    site/demo/make.py target/release/elg-checker ~/.local/share/elg/models/meaning-1

Run it again whenever the model changes.

## Releasing

    scripts/bump-version.sh 0.4.3          # the number, in the four files that carry it
    git commit -am "Elg 0.4.3" && git tag v0.4.3 && git push origin main v0.4.3
    gh release create v0.4.3 --title "Elg 0.4.3" --notes-file NOTES.md --verify-tag
    scripts/sign-release.sh v0.4.3         # once CI has attached the three downloads
    python3 web/build.py --newest          # the download page: its version, date and sizes

The tag makes CI build the Mac, Windows and Linux downloads and attach them to
the release. Until `sign-release.sh` has run, the app says a newer version is
out and points to the website; once it has, it offers **Update now**.

The download page prints the newest release's version, the day it came out and
the size of each download, from `web/release.json`. `--newest` asks GitHub for
them (through `gh`) before it builds; commit `web/release.json` and `site/` after it.

Signing happens on your own computer, with the key in
`~/.config/elg/release-key.pem` (or `$ELG_RELEASE_KEY`). The key is never put on
GitHub, in the repository or in CI: whoever could change a release there still
could not sign one. Only its public half is in the app
(`crates/core/src/update.rs`). Keep copies of the key somewhere safe. Without
it, no later version can be installed from the app, and every user would have
to install one by hand that carries a new key.

Releases of models (`meaning-1`, `languages-1`) share the list with the app's.
Create them with `--latest=false`: when GitHub's list of releases turns a
network away, the app reads the files of the release marked latest, which must
be an app release.
