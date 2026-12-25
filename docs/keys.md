# Keys

Your own shortcuts, and the keys of VS Code, Vim, and Emacs in the notes. The
shortcuts Elg comes with are in the [guide](guide.md#keys).

## Your own keys

**Change the shortcuts** opens `keymap.json` (on Linux in `~/.config/elg`, on Mac
and Windows in the app's data folder). It is written as in VS Code:

    [
      { "key": "ctrl+k ctrl+t", "command": "transcript" },
      { "key": "ctrl+m", "command": "-summary" }
    ]

- Later lines win. A `-` before a command lets go of that key. A command keeps
  its own key until you do that, or give the key to another command.
- A key is one key, or two after each other. `mod` means Ctrl, or Cmd on a Mac.
- A letter alone is for typing: hold Ctrl, Alt or Cmd with it. A function key
  can stand alone.
- Comments and a comma after the last line are fine. If a line is wrong, the
  app says which, and the rest still works.

## Keys in the notes

**Keyboard shortcuts in the notes**, under **More** in Settings (**Appearance → Keys in the
notes** on a Mac and on Windows), is *Standard*, *VS Code*, *Vim* or *Emacs*.
While the notes have the cursor, the chosen style's keys come before the app's
own shortcuts: with Emacs, Ctrl+N goes down a line and does not start a
meeting.

Every style has Tab and Shift+Tab to move a list item in and out.

**VS Code.** Alt+Up and Alt+Down move the line. Shift+Alt+Up and
Shift+Alt+Down copy it. Ctrl+Shift+K deletes it. Ctrl+] and Ctrl+[ move it in
and out (⌘ for Ctrl on a Mac).

**Emacs.**

| Keys | What they do |
| --- | --- |
| Ctrl+A, Ctrl+E | Start and end of the line |
| Ctrl+F, Ctrl+B, Ctrl+N, Ctrl+P | Forward, back, down, up |
| Alt+F, Alt+B | A word forward, a word back |
| Alt+<, Alt+> | Start and end of the notes |
| Ctrl+Space, Ctrl+G | Set the mark, so that moving selects, and let go of it |
| Ctrl+K, Ctrl+W | Cut to the end of the line, cut what is selected |
| Alt+D, Alt+Backspace | Cut a word forward, a word back |
| Alt+W, Ctrl+Y | Copy what is selected, paste |
| Ctrl+D, Ctrl+O, Ctrl+T | Delete a character, open a line, swap two characters |
| Alt+U, Alt+L, Alt+C | The word in capitals, in small letters, with a capital first |
| Ctrl+/, Alt+X | Undo, show all commands |

**Vim.** The notes start in Normal mode, and the mode (Normal, Insert or
Visual) is shown at the top of the window.

| Keys | What they do |
| --- | --- |
| `i` `a` `I` `A` `o` `O` | Start typing. Escape or Ctrl+[ goes back to Normal |
| `v` `V` | Select, by character or by line. `o` goes to the other end |
| `h` `j` `k` `l`, the arrows, `w` `b` `e` `W` `B` `E` | Move by character, line and word |
| `0` `^` `_` `$`, Home, End, `gg` `G`, `{` `}` | Ends of the line, of the notes, and paragraphs |
| `f` `t` `F` `T`, then `;` `,` | To a letter on the line, and again |
| Enter, `+` `-`, Ctrl+D, Ctrl+U | Lines down and up, and 15 lines at a time |
| `d` `c` `y` `>` `<` | Delete, change, copy, move in and out: with a motion (`dw`), twice for the line (`dd`), or on a selection |
| `iw` `aw` `ip` `ap`, `i"` `i'` `` i` `` `i*`, `i(` `i[` `i{` `i<` | Text objects after an operator or in Visual (`ciw`, `da(`) |
| `x` `X` `s` `D` `C` `S` `Y` `p` `P` `r` `~` `J` | The usual short forms: delete a character, paste, replace, join lines |
| `.` `u` Ctrl+R `:` | Repeat the last change, undo, redo, show all commands |

A count works before a command, an operator or a motion (`3w`, `2dd`, `d2w`).
There are no registers, no search, no ex commands and no macros.
