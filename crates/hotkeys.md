# Pluto: TUI and GUI hotkeys

Current key scheme. Implementations: `on_key` in `crates/tui/src/keys.rs` and `on_key` in `crates/gui/src/keys.rs`. Tests: `crates/tui/src/keys/tests.rs` and `crates/gui/src/app/tests.rs` (`letter_hotkeys_match_the_tui_rules` mirrors the TUI rules).

## Shared rules

1. Single letters are case-insensitive and are ignored with Ctrl or Alt, in both apps. The TUI drops release and repeat events (`KeyEventKind::Press`); the GUI drops OS auto-repeat via `Tx::key_repeat()`.
2. In the GUI, letters work only when focus is not in a text input (time entry, hex entry). Inputs capture keys first in `keys::on_key`, so a key pressed inside an input is consumed and does nothing else, including `Ctrl+Q` and `Ctrl+W`.
3. Timer commands (`p`, `r`, `s`) do nothing when there is no timer state (`state == None`).
4. The same letters mean the same actions in both clients: toggle `p`, settings `,`. Detach differs: the TUI binds `w`/`W`, the GUI uses only the tray menu (`d` is unbound in both). The GUI adds reset `r`, skip `s`, `Space` as a toggle alias, `Ctrl+,`/`⌘+,` for settings, and `Ctrl+W`/`⌘+W` to close the window. Quit differs: the TUI binds `q`/`Ctrl+C`, the GUI binds only `Ctrl+Q`/`Cmd+Q`; plain `q` and `Ctrl+C` are unbound there.

## TUI

| Key | Action |
|---|---|
| `p` / `P` | Toggle timer: `Ready → Start`, `Paused → Resume`, `Running → Pause` |
| `?` | Toggle the hotkeys panel; the help and settings panels are mutually exclusive |
| `,` | Toggle the settings panel (placeholder) |
| `Esc` | Close help, else settings, else nothing |
| `w` / `W` | Detach: the client leaves, the daemon keeps running |
| `q` / `Q`, `Ctrl+C` | Quit; closes only the TUI client |

## GUI

| Key | Action | Works on |
|---|---|---|
| `p` / `P`, `Space` | Toggle timer | Timer page |
| `r` / `R` | Reset | Timer page |
| `s` / `S` | Skip phase; the backend blocks work skip in release builds | Timer page |
| `Ctrl+Q` / `Cmd+Q` | Quit; the daemon decides whether to exit by client count. Plain `q` and `Ctrl+C` are not bound | all pages |
| `Ctrl+W` / `⌘+W` | Close the window like the close button: hide to tray, or quit when `close_to_tray` is off | all pages |
| `,`, `Ctrl+,` / `⌘+,` | Open settings (Intervals tab) | all pages |
| `Esc` | Cancel time/hex entry, else back to the Timer page; never closes the window | — |
| digits, `Enter`, `Esc`, `Backspace` | Time entry, `MMSS` without a colon | time entry |
| hex digits, `Enter`, `Esc`, `Backspace`, paste | Hex color entry; paste is `Key::Command('v')` (⌘ on macOS, Ctrl on Windows/Linux) | hex entry |

`Key::Command('q')`/`('w')` is Ctrl on Windows/Linux and ⌘ on macOS, so one binding covers `Ctrl+Q`/`Cmd+Q` and `Ctrl+W`/`⌘+W`. `Key::Command(',')` works the same way: `Ctrl+,` on Windows/Linux, `⌘+,` on macOS. The time entry does not handle paste.

The GUI tray menu (`show`, `settings`, `detach`, `quit`) mirrors the keys.