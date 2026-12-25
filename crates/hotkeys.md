# Pluto: TUI and GUI hotkeys

Key scheme for `pluto-tui` and `pluto-gui`. Existing TUI keys are preserved unchanged and will later be ported to the GUI as-is.

## Principles

1. **Existing TUI keys do not change**: `p`/`P`, `q`/`Q`, `Ctrl+C`, `d`/`D`, `?`, `,`, `Esc`. They are already covered by tests (`crates/tui/src/keys/tests.rs`) and documented in `crates/tui/AGENTS.md`.
2. **The GUI mirrors the TUI set** where it makes sense in a windowed app: the same letters mean the same actions in both clients.
3. **Single letters are case-insensitive** (`d`=`D`, `p`=`P`, `q`=`Q`) and **are ignored with Ctrl/Alt** — the TUI rule carries over to the GUI.
4. **In the GUI, single letters work only when focus is not in a text input** (time entry / hex entry). Input captures keys first in `Pluto::key`, so there is no conflict.
5. **Modifiers are only for system actions** (Quit, Paste). Timer actions are single letters, as in the TUI.

## 1. Existing TUI keys (keep as-is)

| Key | Action | Implementation |
|---|---|---|
| `p` / `P` | Toggle timer: `Ready → Start`, `Paused → Resume`, `Running → Pause` | `Intent::Toggle` → `Client::send` |
| `?` | Toggle the Hotkeys panel | `Intent::ToggleHelp` |
| `,` | Toggle the Settings panel (currently a placeholder) | `Intent::ToggleSettings` |
| `Esc` | Close Help, else Settings, else nothing | `Intent::ToggleHelp` / `ToggleSettings` |
| `d` / `D` | Detach: unplug the TUI from the daemon; the daemon keeps running | `Intent::Detach` → `Client::detach()` |
| `Ctrl+C` | Quit (closes only the TUI client) | `Intent::Quit` |
| `q` / `Q` | Quit | `Intent::Quit` |

The Help and Settings panels are mutually exclusive: opening one closes the other.

## 2. Functions and keys (summary table)

| Function | TUI | GUI now | GUI proposed |
|---|---|---|---|
| Toggle timer | `p` ✅ | `Space` ✅ | `p` ✅ implemented + `Space` kept |
| Reset timer | — | — | `r` 🆕 (both apps) |
| Skip phase | — | — | `s` 🆕 (both apps) |
| Quit | `q`, `Ctrl+C` ✅ | — | `q`, `Ctrl+C` 🆕, `Ctrl+Q`/`Cmd+Q` 🆕 |
| Detach | `d` ✅ | — (tray menu only) | `d` 🆕 |
| Help / hotkeys | `?` ✅ | — | `?` 🆕 (the GUI needs a help overlay) |
| Settings | `,` ✅ | — | `,` 🆕 |
| Close panel / back | `Esc` ✅ | `Esc` ✅ | unchanged |
| Time entry (MMSS) | — | digits, `Enter`, `Esc`, `Backspace` ✅ | unchanged |
| Hex color entry | — | hex digits, `Enter`, `Esc`, `Backspace`, `Cmd+V` (macOS) ✅ | + `Ctrl+V` on all platforms 🆕 |
| Settings tab navigation | — | — | `←`/`→` or `Tab` 🆕 |

✅ — exists, keep. 🆕 — proposal.

## 3. Proposals for the GUI

### Port from the TUI one-to-one

- **`p`** — toggle timer (next to the existing `Space`; keep `Space` as the GUI-native key). ✅ Implemented: only on `Page::Timer`, without Ctrl/Alt (TUI rule); tests in `crates/gui/src/app/tests.rs`.
- **`d`** — detach (currently only in the tray menu; the key gives parity with the TUI).
- **`q`** — quit the GUI process (the daemon decides whether to exit based on the client count).
- **`?`** — help overlay. The GUI does not have one yet: a compact overlay with the key list is needed. The i18n keys for the list can be reused (`tui.help_*` in `crates/core/locales/en.json`) or new `gui.help_*` keys can be added.
- **`,`** — open the Settings page (analog of `Action::Settings` → `Page::Intervals`).
- **`Ctrl+C`** — quit, as in the TUI. ⚠️ Conflicts with the "copy" convention: the GUI has no text selection, and paste in the hex field works via `Cmd+V`/the proposed `Ctrl+V`. Recommendation: `Ctrl+C` = quit **only when focus is not in an input**; inside an input field — ignore (or reserve for a future "copy hex"). Alternative if the convention matters: do not bring `Ctrl+C` into the GUI, limit it to `q` and `Ctrl+Q`/`Cmd+Q`.

### New actions shared by TUI and GUI

- **`r`** — reset (`Command::Reset` already exists in the backend; the TUI currently has no such key, the GUI has a Reset button without a key). In the TUI — a new `Intent::Reset`.
- **`s`** — skip phase (`Command::Skip`; in the GUI the Skip button is visible on breaks and in debug builds — the key must respect the same backend rules).
- `r`/`s` must not fire when `state == None` (loading/error) — the same guard as in `Pluto::handle` for commands.

### `Esc` priority in the GUI (make it explicit)

1. Time/hex entry active → cancel entry (already so).
2. Help overlay open → close (when it appears).
3. Settings page → return to Timer (already so: `Action::Back`).
4. Timer page → nothing (do not close the window; closing is `q`/`Ctrl+C`/the close button, `close_to_tray` behavior untouched).

### Settings navigation

- `←`/`→` (and/or `Tab`/`Shift+Tab`) — switch between the Intervals / Style / Options tabs. The current selection already lives in `app.page` (`Action::Page`); the keys just send the same actions.
- `+`/`-` or `↑`/`↓` on a focused row — step by 60 s; `Shift` — 1 s step (repeat the existing button behavior `on_press_with(Mods::SHIFT)`).
- This extension is optional: the mouse already covers all actions. The keys are needed for full keyboard access (the `tablist`/`tab` a11y roles are already in place).

### Cross-platform Quit

- **`Ctrl+Q` (Windows/Linux), `Cmd+Q` (macOS)** — the platform quit convention. Add to `Pluto::key` next to the `Key::Command('v')` handling.
- `q` in the GUI does not conflict: the window has no text focus by default, and with an active input letters go to the input first.

## 4. Edge cases

- **Case**: `P`/`p`, `Q`/`q`, `D`/`d` — identical in both apps (the TUI already accepts both cases).
- **Ctrl/Alt with letters**: `Ctrl+P`, `Alt+D`, etc. must not trigger actions — the TUI rule (`!modifiers.intersects(CONTROL | ALT)`) is carried into the GUI as a filter in `Pluto::key`.
- **`?` requires Shift** on most layouts; the TUI already matches `Char('?')` without Ctrl/Alt — same in the GUI.
- **Repeat and release events**: the TUI filters `KeyEventKind::Press`; in the GUI `Pluto::key` is called via `on_key_capture` — make sure auto-repeat does not spam commands (harmless for toggle, but reset/skip while a key is held is undesirable).
- **Offline/error**: toggle/reset/skip must not be offered when `state == None`; `send` errors go through `Action::Failed` / `App::fail` — key behavior does not change.
- **Tray menu** (`show`, `settings`, `detach`, `quit`) — mouse-driven; the keys duplicate it without conflicting.

## 5. Final layout (proposal)

**TUI** (unchanged + two new actions if desired):

```
p  toggle        r  reset*      ?  help        Esc  close panel
q  quit          s  skip*       ,  settings    d  detach
Ctrl+C  quit
```

\* — optional, requires new `Intent`s in `crates/tui/src/keys.rs` and Help-panel entries.

**GUI**:

```
p / Space  toggle        r  reset        s  skip
q          quit           Ctrl+C / Ctrl+Q / Cmd+Q  quit
d          detach         ?  help (overlay)         ,  settings
Esc        back / cancel input / close help
←→ / Tab  settings tabs;  Enter/Esc/Backspace/Ctrl+V  in input fields
```

## 6. Implementation and verification

- TUI: new `Intent`s in `crates/tui/src/keys.rs`, tests in `crates/tui/src/keys/tests.rs` and `src/tests.rs` (following the existing pattern: modifier filter, `None` for an unknown key).
- GUI: extend `Pluto::key` in `crates/gui/src/app.rs` (keep the priority order: time input → hex input → Escape → Space → new letters), tests in `crates/gui/src/app/tests.rs`.
- New visible strings (GUI Help-panel captions) — in `crates/core/locales/en.json` via `pluto_core::i18n::t`.
- Verification: `cargo test -p pluto-tui --locked`, `cargo test -p pluto-gui --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`. Manual scenarios — per `README.md` with an isolated `PLUTO_DATA_DIR`.
