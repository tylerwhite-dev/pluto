# pluto-core

Shared domain types, validation, and localization for the Pluto workspace.

## Boundaries

- Keep this crate free of runtime, I/O, platform, storage, and UI dependencies. It depends on `serde` and `serde_json` only.
- Every other workspace crate may depend on `pluto-core`. Do not add dependencies from here to sibling crates.
- Only put a type here when more than one crate consumes it. Crate-specific behavior belongs in that crate.

## Layout

- `src/command.rs`: `Command` sent from interfaces to the backend.
- `src/settings.rs`: `Settings`, `Theme`, defaults, `Settings::duration`, and `Settings::valid`.
- `src/state.rs`: `Phase`, `Mode`, `Today`, and `TimerState`.
- `src/i18n.rs`: process-wide locale catalog and lookup helpers.
- `locales/en.json`: base dictionary embedded with `include_str!`.

## Contracts

- `Command`, `Settings`, `TimerState`, and nested types are serialized over IPC and persisted in SQLite. Renaming variants or fields, or changing defaults, affects existing databases, daemon/client compatibility, and tests. Treat serialization changes as migrations and update all consumers.
- `Settings::valid()` is the single validation rule: durations are 1 to 10800 seconds, `intervals` is 1 to 12, and `accent` is at most `0xffffff`. Backend rejects invalid settings with this function; GUI clamps inputs to the same ranges. Keep them aligned.
- Durations are stored in seconds. Defaults are 1500 work, 300 short break, 900 long break, 4 intervals, manual work start, automatic breaks, notifications and sound enabled, `Theme::System`, accent `0x287a68`, not pinned, and close to tray enabled.
- `TimerState` fields are owned by backend. `remaining_seconds`, `duration_seconds`, `interval`, and `intervals` are display snapshots, not input settings. Do not add redundant timer fields here without updating backend snapshot logic.
- `TimerState` equality gates backend state broadcasts. Adding non-deterministic or frequently changing fields can cause extra state updates.

## Localization

- User-facing text must use `pluto_core::i18n::t("key")` or `text("key", &[...])`.
- Add every new key to `locales/en.json`. Keys must be `&'static str`; `t` returns `&'static str`.
- `PLUTO_LANGUAGE` defaults to `en`. Optional dictionaries come from `PLUTO_LOCALES_DIR/<language>.json`. Missing or whitespace-only translations fall back to English. Unknown keys are returned as keys for diagnostics.
- The catalog initializes once per process with `OnceLock`. Changing environment variables after first lookup does not reload it.
- `text` substitutes named `{placeholders}` once. Values are literal and are not re-interpolated. Unknown placeholders stay unchanged.

## Working rules

- Preserve existing field names and enum variants unless you intentionally bump the IPC protocol and handle database compatibility.
- Add focused unit tests in the module for validation, serde defaults, or interpolation changes.
- Do not move platform or runtime behavior into this crate just to share it between two other crates.

## Verification

```sh
cargo test -p pluto-core --locked
cargo clippy -p pluto-core --all-targets --locked -- -D warnings
```

Run the workspace checks from the repository root when a change crosses crates:

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```
