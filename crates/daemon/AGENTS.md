# pluto-daemon

Local socket server that owns one backend and serves multiple GUI and TUI clients.

## Boundaries

- Depends on `pluto-backend`, `pluto-core`, `pluto-ipc`, `interprocess`, and `tokio`. It owns transport, client registration, command fan-out, detach mode, and process lifecycle.
- Do not implement Pomodoro rules, persistence, notifications, or UI state here. Those belong to `pluto-backend` and the interface crates.
- Both GUI and TUI executables call `pluto_daemon::run_if_host()` before starting their UI. Keep the host flag handling and process lifecycle in this crate; do not duplicate it in client or interfaces.

## Layout

- `src/lib.rs`: `HOST_FLAG`, `run`, `run_if_host`, main event loop, per-connection reader and writer tasks, startup failure reporting, timeouts.

## Process lifecycle

- `HOST_FLAG` is `--pluto-daemon`.
- `run_if_host()` scans `args_os().skip(1)` for `HOST_FLAG`. The next argument is the data directory if present, otherwise it uses `pluto_backend::data_dir()`. It runs the daemon and returns `Some(result)`. Without the flag it returns `None`.
- `run(directory)` builds a current-thread Tokio runtime and blocks on `serve`.
- `serve` creates the local socket listener for `ipc::endpoint(directory)` before opening the backend. If backend open fails, for example because another process holds `timer.lock` or SQLite cannot open, it calls `report_unavailable` for up to `ERROR_REPORT_TIME` (2 seconds): accept connections, wait up to `HANDSHAKE_TIMEOUT` (2 seconds) for `Request::Hello`, reply `Response::Unavailable { message }` with a 2 second write timeout, then exit successfully.
- Normal shutdown happens in two cases:
  - No client completes registration within `STARTUP_GRACE` (5 seconds).
  - The last registered client disconnects while `detached` is false.
- On exit, the loop drops client senders, calls `backend.shutdown()`, drops the listener, and returns the save result.
- Detach is global, not per-client. Any registered client can send `Request::Detach`; the daemon sets `detached = true` and replies `Response::Detached { id: request_id }` only to that client. Existing clients disconnecting or staying connected does not clear detach. Only a new successful Hello followed by registration clears detach. Incomplete or invalid handshakes must not clear detach.
- Keep the timeout and grace constants in sync with integration tests. Tests wait on the five second startup grace and two second handshake and write limits.

## Connection handling

- Each accepted stream spawns `handle_connection`. The first message must be `Request::Hello` within the handshake timeout. Any other message, timeout, or read error closes the connection without a reply and without registration.
- After Hello, the connection sends `Event::Register` with a unique id and outbound queue. Registration inserts the client, marks `seen_client`, and clears `detached`. Then the server sends the current backend watch snapshot as `Response::State`, or `Response::Fatal` if the backend has failed, and closes on initial failure.
- A reader task forwards `Request::Command { id, command }` and `Request::Detach { id }` as events tagged with the internal client id. Invalid messages, EOF, or writer shutdown end the reader and emit `Disconnected`.
- A writer task merges backend watch updates, outbound replies (`Rejected`, `Detached`, `Fatal`), and a shutdown watch signal. Every write uses `WRITE_TIMEOUT` (2 seconds). Backend updates come from a watch channel and may coalesce; clients receive the latest snapshot, not every intermediate tick.
- The event loop owns the client map and serializes events:
  - A command from a registered client calls `handle.command` on the event loop. `Ok(Ok(()))` needs no reply. `Ok(Err(message))` sends `Response::Rejected { id: command_id, message }` only to the sender and does not change the state stream. An outer error means the backend stopped and sends `Response::Fatal { message }` to every client.
  - Detach from a registered client sets detach and replies to that sender only.
  - Disconnect removes the client id idempotently. The reader and writer may both emit Disconnected; only the removal that actually deletes the id can trigger empty-client shutdown.
  - Register always clears detach, including when other clients are already connected.
- Commands are applied serially on the event loop. Do not move backend calls to another task without preserving serialization, command ids, and rejection routing.

## Working rules

- Wire framing and message definitions belong in `pluto-ipc`. Do not duplicate or bypass them.
- Daemon behavior is primarily covered by `crates/client/tests/sharing.rs`, `crates/client/tests/detach_protocol.rs`, and `crates/tui/src/tests.rs`. Add lifecycle and detach regression tests there when changing this crate.
- Keep rejected commands private to their sender. Never publish a rejected command as a shared state error.
- Preserve reader and writer cleanup. A closed connection must release its client entry, and the daemon must not hang waiting on a dead peer.

## Verification

```sh
cargo test -p pluto-daemon --locked
cargo test -p pluto-client --locked
cargo test -p pluto-tui --locked
cargo clippy -p pluto-daemon --all-targets --locked -- -D warnings
```

`pluto-daemon` has no unit test module of its own. Changes here need the client and TUI integration suites, not only `cargo check`.
