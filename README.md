# Pluto

A Pomodoro timer with a desktop GUI and a terminal interface. Both applications
connect to a local timer daemon. The daemon owns the shared Rust backend, the
database, notifications, and the timer lock. GUI and TUI can run at the same
time and control one timer, or use separate data directories for independent
timers.

## Build and run

Use a current stable Rust toolchain. On Windows with MSVC, install Visual Studio
Build Tools with the C++ development components and the Windows SDK.

Build and run the debug version with these commands.

```sh
cargo build -p pluto-gui --locked
cargo run -p pluto-gui --locked
```

Build and run the optimized release version with these commands.

```sh
cargo build -p pluto-gui --release --locked
cargo run -p pluto-gui --release --locked
```

Build and run the TUI with these commands:

```sh
cargo build -p pluto-tui --locked
cargo run -p pluto-tui --locked
```

Pass `--release` to create optimized executables in `target/release`.
Windows debug executables are created at `target/debug/pluto-gui.exe` and
`target/debug/pluto-tui.exe`.
To build every package, replace `-p pluto-gui` with `--workspace`.
The core and backend packages are libraries included in the application builds.
The CLI has not been implemented yet.

After building on Windows, launch `target\debug\pluto-gui.exe`, or run
`target\debug\pluto-tui.exe` from a terminal. The first application starts the
timer daemon automatically in a separate hidden process. The second application
connects to that daemon, so no separate server needs to be started.

Closing the window hides it in the system tray by default. The GUI stays
connected, so the timer and notifications continue to work and the window can
be reopened from the tray. Choose **Detach** in the tray menu to leave the timer
daemon running without clients and close the GUI, as with the TUI detach hotkey.
The GUI closes only after the daemon confirms detach; on an error it stays open.
Choose **Quit** to close the GUI. If the TUI is still connected, the timer
keeps running. Quit closes only the current interface.

The TUI shows the current phase, remaining time, and mode. Press `P`
to start, pause, or resume the timer, press `?` to show or hide the hotkey help,
press `,` to open the settings panel, press `w` to detach, and press `q` or `Ctrl+C`
to quit. Detach leaves the timer daemon running in the background. The TUI closes
only after the daemon confirms detach; on an error it stays open. Changes made in
one interface appear in the other because the daemon sends every state change
to all connected clients.

Normally, when the last GUI or TUI client disconnects, the daemon pauses a running timer,
saves the current phase, releases the timer lock, and exits. On the next launch,
an unfinished phase is restored as paused. The timer and notifications stop
while no client is open.

Detach, available from the TUI hotkey or the tray menu, puts the daemon in a
mode where it keeps running without clients, including when the timer is
paused or waiting for the next phase. Already connected clients
do not clear detach: their Quit or unexpected disconnection cannot stop the daemon.
Any new client connection clears detach and restores the normal shutdown rule.
To stop a detached daemon, open either interface and quit its last connected client.
Closing the GUI to the tray keeps it connected and does not change detach mode.

## Architecture

- `crates/core` contains commands, settings, timer state, and shared types.
- `crates/backend` contains the Pomodoro engine, SQLite storage, sleep handling,
  notifications, and the command processing thread. `Backend::open` acquires a
  file lock and starts the thread. `Handle::command` applies a command and
  returns its result, and `Handle::subscribe` returns state snapshots.
  `Backend::shutdown` saves the state and waits for the thread to finish.
- `crates/ipc` defines the versioned, length-prefixed JSON protocol and derives
  a local socket name from the canonical data directory.
- `crates/daemon` owns the backend and serves any number of clients. Each client
  receives the initial state and subsequent changes. Commands are applied
  serially, and rejected commands are reported only to their sender.
- `crates/client` connects to the daemon, starts it in a hidden process when it
  is missing, reconnects after a connection loss, and exposes state updates,
  commands, and command notices to the interfaces.
- `crates/gui` displays state and sends commands through the client. Rune handles
  the window and UI animations. `tray-icon` handles the system tray.
- `crates/tui` displays the timer with Ratatui and uses the same client and
  daemon as the GUI.

The daemon process is a copy of the GUI or TUI executable started with an
internal flag. The backend lock remains held only by the daemon. After a crash,
the next daemon restores the last saved state.

## Controls

- Press Space or the central button to start, pause, or resume the timer.
- Move the pointer into the timer window to reveal its controls, Settings, and
  Close. The bottom row includes Reset and, during breaks, Skip. Work
  sessions cannot be skipped. Skipping a break moves to the next work session,
  respecting the Auto-start work setting. After a long break, a new cycle begins.
  Debug builds temporarily allow skipping work: this advances the cycle but does
  not add a completed session or work time to statistics.
- Open Settings or close the window using the top row. Use **Behavior** to
  toggle Start timer at launch, Always on top, and Close to tray. Drag an unused
  area of the timer to move the window.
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
configured independently. Enable **Start timer at launch** to start a new
ready phase or resume a paused phase when Pluto starts.

When system sleep is detected, work pauses and breaks continue to account for
elapsed sleep time. If a break expires during sleep, work waits for a manual start.

The `pluto.sqlite` database is stored in the application's local data
directory. Its format is preserved from the previous server version.
The backend saves commands, phase changes, and shutdown state, and checkpoints
active progress every five seconds.

Notifications depend on operating system permissions. On Windows, they may
appear under PowerShell. On Linux, sound requires `canberra-gtk-play`.
On Linux, hiding and pinning the window depend on the display server and window
manager.

## Verification

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

For an isolated manual test, set `PLUTO_DATA_DIR` to a separate directory before
starting the applications. That directory will have its own daemon, SQLite
database, and timer lock. Different data directories can run simultaneously
without affecting each other.

1. Set work to five seconds, the short break to three seconds, the long break
   to six seconds, and the interval count to two.
2. Start the GUI and TUI with the same data directory. Start the timer in one;
   both interfaces should show it running. Pause it in the other and verify
   that both show the pause.
3. Hide the GUI window in the tray. The timer should continue running.
4. Choose **Quit** from the tray while the TUI is still open. The timer should
   keep running.
5. Press `Ctrl+C` in the TUI. The daemon should pause and save the timer, then
   exit. Reopen either application and verify the saved remaining time.
6. Check session completion, notifications, and statistics.
7. Open the TUI, start the timer, and press `w`. The TUI should close. Reopen it
   after a few seconds and verify that the timer kept running. Quit to stop the daemon.
8. Open GUI and TUI together, then detach the TUI. Quit the GUI. Reopen either
   interface and verify the timer kept running; quit again to stop the daemon.

When upgrading from the previous version, close the old GUI and stop any old
daemon process before launching this build.

## Interface language

The interface and notifications use English by default. The base dictionary
at `crates/core/locales/en.json` is embedded in the application.

To add a language, copy that JSON file to a separate directory, name it with
the language code, such as `fr.json`, and translate the values. Keep the keys
and placeholders in braces unchanged. Placeholders can be reordered to match
the language's word order.

```powershell
$env:PLUTO_LANGUAGE = 'fr'
$env:PLUTO_LOCALES_DIR = 'C:\Users\User\Documents\pluto-locales'
cargo run -p pluto-gui
```

The language is selected at startup. Missing or empty translations fall back
to English. If the dictionary cannot be loaded, the application uses English.
Unknown keys are displayed as keys for diagnostics. Partial dictionaries are
supported. To return to English, set `$env:PLUTO_LANGUAGE = 'en'`.

The shared `pluto_core::i18n` module provides `t(key)` for simple strings
and `text(key, values)` for strings with named placeholders. The GUI, TUI, and
backend use this module.
