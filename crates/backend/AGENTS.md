# pluto-backend

Pomodoro engine, SQLite persistence, sleep handling, notifications, and the worker thread that owns timer state.

## Boundaries

- Depends on `pluto-core` for commands, settings, state, and localization. It does not know about IPC sockets, daemon lifecycle, GUI, or TUI.
- The daemon uses `Backend` and `Handle`. GUI and TUI use `pluto_backend::data_dir()` and then talk to the daemon through `pluto-client`.
- Keep the state machine deterministic and testable in `timer.rs`. Runtime side effects belong in `lib.rs`, `storage.rs`, `power.rs`, and `notifications.rs`.

## Layout

- `src/lib.rs`: `Backend`, `Handle`, `data_dir`, worker `Engine`, persistence, checkpoints, notifications dispatch.
- `src/timer.rs`: pure timer state, commands, ticks, transitions, snapshot values, and unit tests.
- `src/storage.rs`: SQLite schema, load, save, and daily statistics.
- `src/power.rs`: active and wall clock sampling for sleep detection.
- `src/notifications.rs`: sound and desktop notifications.
- `tests/lifecycle.rs` and `tests/process_lock.rs`: integration and cross-process lock tests.

## Ownership and threading

- `Backend::open(directory)` creates the directory, opens `<directory>/timer.lock`, and acquires an exclusive `try_lock` on the caller thread. It then spawns the `pluto-backend` worker thread, which owns the lock for its lifetime. A second live backend for the same directory returns `AlreadyExists` with the localized already-open message.
- The worker owns `Timer`, `Storage`, and `Clock`. Requests arrive over `std::sync::mpsc` as `Command` or `Shutdown`. Snapshots are published through a Tokio `watch` channel of `Result<TimerState, String>`.
- `Handle` is cloneable and shares one backend. `Handle::command` is synchronous. An outer `io::Error` means the worker is gone; an inner `Err(String)` is a rejected command. A rejected command must not change state or publish an error on the updates watch.
- `Backend::shutdown(self)` sends shutdown, joins the worker, and returns the save result. `Drop` runs the same path and logs errors. Do not remove the lock from the worker or hold it after the worker exits.
- Worker wait time comes from `Engine::next_wait()`: display-second boundary, phase end, the running checkpoint interval, local midnight, and a bounded recheck for clock or timezone changes, with a small minimum wait. Do not replace this with a fixed sleep; display updates and phase ends depend on it.
- For each command, the worker ticks elapsed time first, applies the command, publishes a changed snapshot, and replies. Commands are serialized on the worker. Keep network, UI, and notification work off this thread.

## Timer contracts

- `Timer` stores the active `duration` and `remaining_ms` in addition to settings. Snapshots report current phase `duration_seconds`, `remaining_seconds = ceil(remaining_ms / 1000)`, and `interval` as `completed + 1` on Work or `completed` on breaks, clamped to the interval goal.
- `next_update` returns `None` unless the timer is `Running`. Otherwise it returns milliseconds until the displayed whole second changes or the phase ends.
- `enter(phase)` applies `Settings::duration`, copies `settings.intervals` into the goal, and sets `Running` or `Ready` from `auto_work` or `auto_break`.
- `advance()`: completed Work enters `LongBreak` when `completed >= settings.intervals`, otherwise `ShortBreak`. A break returns to Work and resets `completed` after `LongBreak` or when `completed >= intervals`.
- `Command` semantics:
  - `Start` enters `Running`. `Resume` affects only `Paused`. `Pause` affects only `Running`. Other mode and command combinations are no-op `Ok`.
  - `Skip` works on breaks in all builds. Work skip is allowed only with `cfg!(debug_assertions)`; it advances the cycle without recording a completed session or work statistics. Release builds must block work skip.
  - `Reset` while `Running` restarts the current phase and sets `Ready` without clearing `completed`. `Reset` while `Ready` or `Paused` clears `completed`, switches to Work, and sets `Ready`.
  - `UpdateSettings` validates atomically with `Settings::valid()`. Invalid settings return `Err` and change nothing. In `Ready` mode it updates the current phase duration and remaining time plus the interval goal, and resets `completed` on Work if it is now at least the new goal. Running and paused phases keep their active duration and remaining time.
- `tick(elapsed_ms, interrupted)`:
  - Not `Running` is a no-op.
  - `interrupted` during Work pauses immediately without consuming elapsed time.
  - Break elapsed time includes wall time during sleep. If a break expires during sleep, the new Work phase becomes `Ready` even when `auto_work` is enabled.
  - Expiring Work emits `Change::session` with its duration; every phase transition emits `Change::notify`.
  - On non-interrupted transitions, scheduler overtime carries into the next phase, capped so one tick cannot expire multiple phases.
- Keep these rules aligned with `timer.rs` tests and the README section on state and platform behavior.

## Persistence and clock

- SQLite file is `<data_dir>/pluto.sqlite`. Tables are `timer(id INTEGER PRIMARY KEY, state TEXT NOT NULL, saved_ms INTEGER NOT NULL)` with single row `id = 1`, and `sessions(day TEXT NOT NULL, seconds INTEGER NOT NULL)` with index `sessions_day`. Preserve compatibility with existing `pluto.sqlite` files.
- `Storage::save` writes the timer JSON and an optional completed session in one transaction. Failed or rejected commands must not leave partial writes. Completed sessions append the local day `YYYY-MM-DD` and completed duration in seconds.
- `Storage::load` returns `Timer::default()` when no row exists, rejects invalid persisted settings, and converts a persisted `Running` mode to `Paused`. `saved_ms` is written with `power::now()` but is not used to advance the timer on load. Do not assume elapsed time since the last save is restored.
- The engine saves on notifications, sleep interruptions, and at the running checkpoint interval while running. On stop it ticks once, pauses a running timer, and saves the final state. No timer progress occurs while the daemon is not running.
- `Engine::tick` reloads today's statistics from SQLite when the local day rolls over. Keep the in-memory day and stats consistent with session saves.
- `power::Clock` compares wall time with active time that excludes suspend: Windows `QueryUnbiasedInterruptTime`, macOS `CLOCK_UPTIME_RAW`, other Unix `CLOCK_MONOTONIC`. A wall delta greater than the active delta beyond the interruption threshold in `src/power.rs` marks the sample as interrupted and uses wall elapsed time. Sleep and clock-jump behavior depends on this. Do not replace it with plain `Instant` or wall time only.
- `data_dir()` returns `PLUTO_DATA_DIR` when set, otherwise `directories::ProjectDirs::from("", "Pluto", "Pluto")` local data directory. Tests should pass a `tempfile` directory to `Backend::open` instead of changing environment variables.

## Notifications

- `notifications::emit(phase, settings)` returns immediately when both notifications and sound are disabled. Otherwise it spawns a detached thread, plays sound first, then shows the notification when enabled. Failures are logged with `tracing` and never fail timer work.
- Sound uses Windows `MessageBeep`, macOS `afplay /System/Library/Sounds/Glass.aiff`, or Linux `canberra-gtk-play --id=complete`. Notifications use `notify-rust` with a localized body from `pluto-core`. Linux suppresses the notification sound with `Hint::SuppressSound(true)` to avoid double sound.
- Add new user-facing text to `crates/core/locales/en.json` and read it through `pluto_core::i18n`.

## Working rules

- Keep the timer state machine independent from storage and OS calls. Add unit tests in `timer.rs` for transitions, reset, skip, settings, and sleep behavior; use `tests/` for locking, persistence, shutdown, and update stream behavior.
- Preserve clone, save, then commit in `Engine::command`. Do not apply a command in memory before its save succeeds.
- Do not open SQLite from multiple threads or move the lock out of the worker thread.
- The lock test spawns the current test executable and returns early when `PLUTO_LOCK_TEST` is absent. Keep that guard.
- Debug and release skip behavior is compile-time gated with `cfg(debug_assertions)`; tests for work skip must use the same gate.

## Verification

```sh
cargo test -p pluto-backend --locked
cargo clippy -p pluto-backend --all-targets --locked -- -D warnings
```
