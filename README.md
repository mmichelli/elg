# note-taker

A native, fully local meeting-notes app: Markdown notepad, who-said-what transcript,
summary on demand, and fast lookup in an Obsidian vault.

- `spec/` – TLA+ specification (`MeetingNotes.tla`) with five model-checking
  configurations. Run `./check.sh /path/to/tla2tools.jar` to check them all and
  `./mutants.py /path/to/tla2tools.jar` to confirm every deliberate break is caught.
- `design/` – UI design screens (light and dark) as HTML artboards.
