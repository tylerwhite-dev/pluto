# pluto-gui

Desktop Pomodoro interface built with Rune, `rune-kit`, `tray-icon`, and `resvg`.

## Boundaries

- This is a binary crate. Routes are `src/main.rs`, `src/app.rs`, `src/keys.rs`, `src/tray.rs`, `src/theme.rs`, `src/views/*`, and `src/platform.rs`. Tests live in `src/app/tests.rs` and `src/tray/tests.rs`.
- The GUI controls presentation and user actions only. Timer rules, persistence, and notifications belong to `pluto-backend`; daemon transport and lifecycle belong to `pluto-daemon` and `pluto-client`.
- `src/main.rs` calls `pluto_daemon::run_if_host()` before starting tracing or Rune. Keep this check first so `--pluto-daemon` processes act only as the daemon and never open a window or tray.
- The binary depends on `pluto-client` with autostart. It creates one client with `pluto_backend::data_dir().and_then(pluto_client::Client::open)`. On startup failure it prints the error, calls `platform::startup_error`, and exits. On Windows that opens a native message box.

## Rune and window setup

- `TIMER_SIZE` is `(280.0, 200.0)` and `SETTINGS_SIZE` is `(380.0, 430.0)`. The window is borderless, transparent, non-resizable, and uses `TIMER_SIZE` as minimum size. Keep those dimensions and minimum size synchronized with view layout and `set_page`.
- `AppSpec::without_init("Pluto", TIMER_SIZE, Pluto::view)` uses `Pluto::poll` for frame-paced work. `settle_ready` waits up to 3 seconds for `app.state.is_some() || app.offline`. `on_key_capture` routes keys to `Pluto::key`; `on_close_request` routes close to `Pluto::close_requested`.
- `forward_actions` runs a current-thread Tokio runtime on a background thread. It reads `client.subscribe()` and `client.notices()`, sends the initial state to `AppHandle::update`, then forwards tray events, state changes, and notices. It maps a watch error equal to localized `status.loading` to `Action::Loading`; any other error maps to `Action::Failed`.
- `app.init` constructs `Pluto::new(client, tx)`, which creates the tray unless `rune::is_headless()` or tray creation fails. Tray failure is logged and ignored. `on_window` calls `attach_window`, which stores the window handle and applies the persisted pinned state.
- Window page changes on non-macOS are animated in `Pluto::poll` over `RESIZE_SECONDS` (0.24 seconds) using `Easing::EASE_IN_OUT` and `tx.resize_window_instant` every frame. On macOS `set_page` calls `tx.resize_window(size)` directly. Do not replace the non-macOS path with one atomic resize request; the comment in `set_page` documents the Windows and Linux Rune limitation.
- `SCREEN_FADE` dims the screen to 0.25 opacity and fades it back during resize. Respect `cx.is_reduced_motion()` for decorative animation such as the current interval pulse.

## App state and actions

- `Pluto` stores `state`, `page`, `hex`, `time_input`, `offline`, `settings`, the `Client`, `error`, optional tray and window handles, `window_size`, and resize animation state.
- `Action::State` syncs settings, clears offline and error, and updates `state` and tray. It also calls `set_always_on_top` only when the pinned setting changes. `Action::Loading` clears state, error, and offline and updates the tray to empty. `Action::Failed` sets error, offline, clears state, and updates the tray to empty. `Action::Notice` only sets the error string and leaves state intact.
- `Action::Show` opens the window on `Page::Timer`. `Action::Settings` opens the window on `Page::Intervals`. `Action::Close` hides the window when `close_to_tray` is true and a tray exists, otherwise quits the GUI. `Action::Quit` quits only this GUI process; the daemon decides whether to exit based on its own client count and detach state.
- `Action::Detach` calls `backend.detach()` synchronously. On `Ok` it quits the GUI. On `Err` it routes through `Action::Failed`, so the GUI stays open with the error. Do not change this to quit before daemon confirmation.
- `Action::Toggle` maps `Ready -> Start`, `Paused -> Resume`, and `Running -> Pause`. `Reset`, `Skip`, and `Apply` send the corresponding backend command. Any `backend.send` failure sets `error` and `offline`.
- `settings` is updated from backend snapshots. Settings switches also update `app.settings` optimistically after applying when the app is not offline. Keep local updates and backend snapshots consistent.

## Keyboard and input

- `on_key` in `src/keys.rs` handles input in priority order: active time entry, active hex color entry, then Escape to return to the timer page, then Space to toggle the timer on `Page::Timer`. `Pluto::key` in `src/app.rs` is a thin delegate to it.
- Time entry accepts digits only, up to 5 characters, with Enter to apply and Escape to cancel. `parse_time` reads digits as `MMSS` without a colon: minutes are `value / 100`, seconds are `value % 100`. Seconds must be below 60 and total duration must be 1 to 10800 seconds.
- Hex entry accepts ASCII hex digits, up to 6 characters, with Enter to apply and Escape to cancel. Paste is handled through `tx.read_clipboard`, trims whitespace and an optional leading `#`, and accepts exactly 6 hex digits. On macOS `Key::Command('v')` is matched for paste.
- The settings plus and minus controls adjust durations by 60 seconds per click and by 1 second with Shift. Interval count changes by 1. Values clamp to 1 to 12 intervals and 1 to 10800 seconds. `Settings::valid()` is the authority for validity.
- Time entry and hex entry close when switching pages or applying settings. Do not leave stale input state across pages.

## Views and assets

- `theme::Palette::new(settings, system_dark)` resolves `Theme::System`, `Light`, and `Dark`, mixes the accent for dark or light surfaces, and builds a `rune_kit::Kit` with `SNAPPY` motion. `SNAPPY` is 0.1875 seconds, 25 percent faster than the base kit spring. Keep palette derivation in `theme.rs` instead of duplicating colors in views.
- `views/timer.rs` shows interval dots, current time, play or pause, reset, optional skip, settings, close, and loading or error status. The current interval dot pulses only while running and not in reduced motion. Skip is rendered for breaks and in debug builds for work, matching backend skip rules. Keep timer controls hover-revealed with `group_opacity`; the window drag area is `window_drag_thresholded`.
- `views/settings.rs` owns the Intervals, Style (Appearance), and Options (Behavior) pages. It uses tab roles and selected state, preset accent colors, custom hex entry, theme segmented control, and a footer with today's stats or error or loading text. `Page::Timer` is not valid inside the settings view.
- `views/controls.rs` contains shared labels, buttons, round icon buttons, and SVG icon loading. Icons are Tabler outline SVGs embedded with `include_str!` from `assets/tabler/`. Keep their MIT license file and README in place. Round buttons set accessibility labels and roles; preserve roles, labels, focusability, and window drag opt-outs.
- Visible text must use `pluto_core::i18n::t` or `text`; add new keys to `crates/core/locales/en.json`. User-facing time hints and stats use the existing key set.
- `tray.rs` owns the tray menu, tooltip, and generated monochrome minute icon. Menu ids map `show`, `settings`, `detach`, and `quit` to actions. `MenuEvent` and `TrayIconEvent` handlers are process-global; constructing a `Tray` replaces them. Left click up sends `Action::Show`. Tray updates set tooltip from `tray.status` with localized phase and pause suffix, and regenerate the minute icon when ceil(remaining seconds / 60) or icon style changes.
- `tray.rs` renders digits from built-in SVG paths with `resvg`, uses templated icons on macOS, and on Windows reads `SystemUsesLightTheme` and `GetSystemMetrics(49)` to match panel contrast and small icon size. Keep generated pixels monochrome with alpha; `src/tray/tests.rs` checks this across sizes and minutes.
- `build.rs` embeds `assets/icons/pluto.rc` and `pluto.ico` on Windows and adds an 8 MB stack link argument for MSVC debug builds because Rune DirectComposition startup exceeds the default stack. Do not remove these build steps or the icon assets. Keep asset license files with the images.

## Working rules

- Rune and `rune-kit` are pinned Git dependencies in `Cargo.toml`. Follow existing element, `Tx`, action handler, and view patterns; do not assume a newer framework API without changing the pinned revision.
- Keep state transitions in `Pluto::handle` and key dispatch in `src/keys.rs`. Views read state and send actions instead of performing I/O or talking to the client directly.
- Tests are unit tests inside the binary crate. `parse_time` tests cover duration entry bounds; tray tests cover menu mapping and icon rendering. Manual GUI behavior, tray interaction, and platform behavior are verified using the steps in the root `README.md`. State which platform-specific checks were not run when changing Windows-only, macOS-only, or Linux-only code.

## Verification

```sh
cargo test -p pluto-gui --locked
cargo clippy -p pluto-gui --all-targets --locked -- -D warnings
```

The workspace check runs formatting, tests, and clippy with warnings denied:

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Use an isolated `PLUTO_DATA_DIR` for manual runs as described in `README.md`.
