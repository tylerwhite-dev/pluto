# Flowster

A desktop Pomodoro timer. The GUI runs a shared Rust backend inside its own
process. The same backend is intended for the future TUI. One application owns
the timer at a time. A second instance reports that the timer is already open.

## Build and run

Use a current stable Rust toolchain. On Windows with MSVC, install Visual Studio
Build Tools with the C++ development components and the Windows SDK.

Build and run the debug version with these commands.

```sh
cargo build -p flowster-gui --locked
cargo run -p flowster-gui --locked
```

Build and run the optimized release version with these commands.

```sh
cargo build -p flowster-gui --release --locked
cargo run -p flowster-gui --release --locked
```

Cargo provides the release profile by default. Windows executables are created
at `target/debug/flowster-gui.exe` and `target/release/flowster-gui.exe`.
To build every package, replace `-p flowster-gui` with `--workspace`.
The core and backend packages are libraries included in the GUI build.
The CLI and TUI have not been implemented yet.

After building on Windows, you can launch `target\debug\flowster-gui.exe`.
The executable runs without a separate server.

Closing the window hides it in the system tray by default. The process stays
running, so the timer and notifications continue to work. Click the tray icon
to reopen the window. Choose **Quit** to exit the GUI completely, save the
current phase as paused, and release the timer for another application.

On the next launch, an unfinished phase is restored as paused. Press the
central button to resume it. The timer and notifications stop while the
application is closed.

## Architecture

- `crates/core` contains commands, settings, timer state, and shared types.
- `crates/backend` contains the Pomodoro engine, SQLite storage, sleep handling,
  notifications, and the command processing thread. `Backend::open` acquires a
  file lock and starts the thread. `Handle::send` submits commands, and
  `Handle::subscribe` returns a subscription to state snapshots.
  `Backend::shutdown` saves the state and waits for the thread to finish.
  Dropping the owner also shuts down the backend.
- `crates/gui` displays state and sends commands to the backend. GPUI handles
  the window and system tray on the main thread.

The GUI and future TUI use the same library and data format. The active backend
holds the lock, which is automatically released when the process exits.
After a crash, the application restores the last saved state.

## Controls

- Press Space or the central button to start, pause, or resume the timer.
- Hover over the bottom row to reveal Reset and, during breaks, Skip. Work
  sessions cannot be skipped. Skipping a break moves to the next work session,
  respecting the Auto-start work setting. After a long break, a new cycle begins.
  Debug builds temporarily allow skipping work: this advances the cycle but does
  not add a completed session or work time to statistics.
- Hover over the top of the window to reveal Settings, Always on top, Minimize,
  and Close. Drag any unused area, including the timer digits and interval
  indicators, to move the window.
- In the **Timer** settings, click a duration, enter digits without a colon,
  and press Enter. For example, `5` means five seconds and `2530` means
  25 minutes and 30 seconds. The minus and plus buttons adjust minutes.
  Hold Shift to adjust seconds. Durations range from one second to 180 minutes,
  with one to twelve work intervals per cycle. Changing a duration does not
  interrupt a running or paused phase.
- In **Appearance**, choose a theme and accent color. To enter a custom color,
  click the HEX value, type six characters or paste a code, and press Enter.
  Press Esc to cancel.
- In **Behavior**, enable notifications and sound independently.
  The statistics at the bottom of Settings count fully completed work sessions.

## State and platform behavior

The default work duration is 25 minutes, with short and long breaks of
5 and 15 minutes. A long break follows four completed work intervals.
Breaks start automatically, and work starts manually. Both behaviors can be
configured independently.

When system sleep is detected, work pauses and breaks continue to account for
elapsed sleep time. If a break expires during sleep, work waits for a manual start.

The `flowster.sqlite` database is stored in the application's local data
directory. Its format is preserved from the previous server version.
The backend saves commands, phase changes, and shutdown state, and checkpoints
active progress every five seconds.

Notifications depend on operating system permissions. On Windows, they may
appear under PowerShell. On Linux, sound requires `canberra-gtk-play`.
Pinning and hiding the taskbar entry on X11 require `wmctrl`.
On Wayland, closing minimizes the window, and pinning depends on window manager
rules.

## Verification

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

For an isolated manual test, set `FLOWSTER_DATA_DIR` to a separate directory.
That directory will have its own SQLite database and timer lock.

1. Set work to five seconds, the short break to three seconds, the long break
   to six seconds, and the interval count to two.
2. Check starting, pausing, session completion, notifications, and statistics.
3. Hide the window in the tray. The timer should continue running.
4. Launch a second GUI instance. It should report that the timer is already open.
5. Choose **Quit** from the tray, wait, and reopen the application. The timer
   should be paused with its saved remaining time.

When upgrading from the previous version, close the old GUI and stop any
remaining `flowsterd` process. The new build contains only the GUI application.

## Interface language

The interface and notifications use English by default. The base dictionary
at `crates/core/locales/en.json` is embedded in the application.

To add a language, copy that JSON file to a separate directory, name it with
the language code, such as `fr.json`, and translate the values. Keep the keys
and placeholders in braces unchanged. Placeholders can be reordered to match
the language's word order.

```powershell
$env:FLOWSTER_LANGUAGE = 'fr'
$env:FLOWSTER_LOCALES_DIR = 'C:\Users\User\Documents\flowster-locales'
cargo run -p flowster-gui
```

The language is selected at startup. Missing or empty translations fall back
to English. If the dictionary cannot be loaded, the application uses English.
Unknown keys are displayed as keys for diagnostics. Partial dictionaries are
supported. To return to English, set `$env:FLOWSTER_LANGUAGE = 'en'`.

The shared `flowster_core::i18n` module provides `t(key)` for simple strings
and `text(key, values)` for strings with named placeholders. The GUI and
backend use this module, and it is also available to the future TUI.
