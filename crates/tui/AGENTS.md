# pluto-tui

Terminal Pomodoro interface built with Ratatui and Crossterm.

## Boundaries

- This is a binary crate with modules `app`, `keys`, and `ui`, plus tests in `src/tests.rs`, `src/app/tests.rs`, `src/keys/tests.rs`, and `src/ui/tests.rs`.
- The TUI renders state and sends commands. Timer rules, persistence, and notifications belong to `pluto-backend`; daemon transport and lifecycle belong to `pluto-daemon` and `pluto-client`.
- `src/main.rs` calls `pluto_daemon::run_if_host()` before terminal setup. Keep this first so an executable launched with the daemon flag acts only as the daemon and never initializes Ratatui or reads keys.
- Real runs open the client with `pluto_backend::data_dir().and_then(Client::open)`, which enables daemon autostart.

## Event loop and terminal lifecycle

- `run()` opens the client, calls `ratatui::try_init()`, runs `event_loop`, and always calls `ratatui::try_restore()` before returning. Preserve restore on both success and error paths.
- `event_loop` clones the client update watch and notice watch. It creates `App::new(initial)` from the current snapshot, then each iteration drains pending updates and notices before checking `app.should_quit()`.
- `POLL_INTERVAL` in `src/main.rs` sets the event poll interval. The loop draws the full UI, then polls and reads one event on that interval. Only `Event::Key` is handled through `keys::handle_key`; resize and other events are ignored.
- Timer progression comes from the backend and daemon through the client watch. The TUI must not implement its own countdown or modify timer state locally.

## App state

- `App` holds `state: Option<TimerState>`, `error: Option<String>`, `notice: Option<String>`, booleans for help, settings, and quit.
- `App::apply(Result<TimerState, String>)` handles snapshots and connection state:
  - `Ok(state)` stores state and clears error and notice.
  - `Err(message)` equal to localized `status.loading` clears state, error, and notice. Loading is not an error.
  - Any other `Err` clears state, sets error, and clears notice.
- `set_notice(Some(message))` shows a yellow notice line without hiding the timer or changing error state. A notice disappears on the next `apply(Ok(state))`, loading, or error update. `App::fail` is for local command or detach failures: it clears state and sets the error.
- Help and settings panels are mutually exclusive. Toggling one closes the other.
- `toggle_command` maps `Ready -> Start`, `Paused -> Resume`, `Running -> Pause`, and returns `None` when no state is available.

## Keys and actions

- `on_key` only handles `KeyEventKind::Press`. Ignore release and repeat events.
- Key bindings:
  - `w` or `W` without Control or Alt sends `Intent::Detach`, including while a panel is open and in every timer mode.
  - `Ctrl+C` sends `Intent::Quit`.
  - `q` or `Q` without Control or Alt sends `Intent::Quit`.
  - `p` or `P` without Control or Alt toggles the timer.
  - `?` without Control or Alt toggles help.
  - `,` without Control or Alt toggles settings.
  - `Esc` closes help if visible, otherwise settings if visible, otherwise does nothing.
- `handle_key` applies intents:
  - Quit sets the local quit flag and closes only this TUI client.
  - Detach calls `Client::detach()` synchronously. Only `Ok` sets quit. An error goes through `App::fail`, keeping the TUI open with the error shown; `q` and `Ctrl+C` must still work afterward.
  - Toggle help and settings only change local panel state.
  - Toggle sends the command through `Client::send`. A send failure goes through `App::fail`.
- The settings panel is currently a placeholder that renders only its title. Timer settings editing is implemented in the GUI, not the TUI. Keep the `,` toggle and placeholder behavior unless you add a complete settings interface.

## UI

- `ui::render` draws a centered timer card sized by `CARD_WIDTH` and `CARD_HEIGHT` in `src/ui.rs`. The card contains either an error view with `status.timer_error` and the message, the timer view with phase, `MM:SS`, mode, and an optional yellow notice, or a loading view with `status.loading`.
- Do not add key hints to the main timer card. Tests explicitly assert that the normal screen does not show `P: Pause`, `?: hotkeys`, or `Ctrl+C / Q: quit`. Key hints live only in the Hotkeys panel.
- The Hotkeys panel is sized by `HELP_WIDTH` and `HELP_HEIGHT` with title `tui.help_title`. It aligns keys and descriptions in columns based on character counts and lists P, ?, comma, W, and Ctrl+C / Q with localized descriptions.
- The Settings panel is sized by `SETTINGS_WIDTH` and `SETTINGS_HEIGHT` with title `settings.title` and an empty body. Panels clear their rectangle before drawing.
- `centered` clamps requested dimensions to the terminal area. Keep small terminals from causing overflow.
- All visible text uses `pluto_core::i18n::t`; new keys belong in `crates/core/locales/en.json`.

## Working rules

- Integration tests in `src/tests.rs` spawn `pluto_daemon::run` on a background thread and connect with `Client::connect`. Keep using `connect`. Using `Client::open` in tests would try to relaunch the test executable as a daemon.
- Tests cover detach confirmation, failed detach keeping the TUI open, quit preserving daemon detach mode, and P driving real daemon state. Add regression tests there for key and lifecycle changes.
- Unit tests cover state application, notice and error transitions, panel exclusivity, key modifier filtering, and rendered UI text and alignment. Add UI changes to `ui/tests.rs` using `ratatui::backend::TestBackend`.
- Keep Ctrl+C reserved for quit, ignore Ctrl and Alt with w, q, p, question mark, and comma, and check both panels can be opened and closed with the documented keys.

## Verification

```sh
cargo test -p pluto-tui --locked
cargo clippy -p pluto-tui --all-targets --locked -- -D warnings
```

The integration tests exercise the daemon and backend. For manual checks in a real terminal, follow the GUI and TUI steps in the root `README.md` with an isolated `PLUTO_DATA_DIR`.
