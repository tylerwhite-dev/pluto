# pluto-client

Reconnecting local daemon client used by the GUI and TUI.

## Boundaries

- Depends on `pluto-core`, `pluto-daemon` for `HOST_FLAG`, `pluto-ipc`, `interprocess`, and `tokio`. It owns connection lifecycle, daemon autostart, reconnect backoff, request ids, and update and notice watches.
- It must not contain timer rules or UI state. Interfaces render `TimerState`, errors, and notices from the watch channels.
- The dependency on `pluto-daemon` exists to share the host process flag and argument convention. Keep that coupling limited to that contract.

## Layout

- `src/lib.rs`: `Client`, `open` and `connect`, `send`, `detach`, `subscribe`, `notices`, background loop, connection handshake, session loop, and daemon launch.
- `tests/sharing.rs`: real daemon and backend integration tests for multiple clients, detach, rejections, and separate data directories.
- `tests/detach_protocol.rs`: mock daemon tests for detach id matching, reverse-order replies, duplicate acknowledgements, timeouts, and retries.

## Public API

- `Client::open(directory)` starts the background thread with autostart enabled. Before spawning the client thread it best-effort warms up the daemon: if the endpoint is not reachable, it launches the daemon and polls a synchronous connect every 50 ms for up to `DAEMON_STARTUP_TIMEOUT` (5 seconds). A warm-up failure is ignored; the background loop's autostart and reconnect remain the fallback. `Client::connect(directory)` does the same without autostart and is used by tests and tools that expect a daemon to exist already.
- Both create and canonicalize the directory through IPC, spawn the named `pluto-client` thread running a current-thread Tokio runtime, and return immediately. The initial `subscribe()` value is `Err(t("status.loading"))`; the initial `notices()` value is `None`.
- `send(command) -> io::Result<()>` enqueues a command and returns without waiting for the daemon. It fails with the localized backend-stopped error if the connected flag is false or the queue is closed. It does not report command rejection. Rejections arrive later through `notices()`.
- `notices()` yields `Option<String>`. A rejected command sets `Some(message)`. The next accepted state snapshot, a new connection, or a reconnecting load clears it to `None`.
- `detach() -> io::Result<()>` blocks the caller until the daemon acknowledges that specific detach request with `Response::Detached { id }`, or until `DETACH_TIMEOUT` (3 seconds) expires. Timeout returns `ErrorKind::TimedOut`. Disconnect, channel drop, or not being connected returns the localized connection-lost error. Interfaces must quit only after `Ok` and stay open with the error on `Err`.
- `subscribe()` clones a watch receiver of `Result<TimerState, String>`. Interface code treats the exact localized `status.loading` string as the loading sentinel; other `Err` values are real errors.
- `Drop` clears the connected flag, drops the command sender so the worker loop exits, and joins the background thread. Do not spawn unmanaged work from `Drop`.

## Background loop

- `connect_once` uses `endpoint(directory)` and tries connect (1 second), sends `Request::Hello` (2 seconds), and waits for the first response (2 seconds). `Response::State` succeeds. `Response::Unavailable` and `Response::Fatal` become `Failure::Unavailable(message)` and are surfaced without starting a daemon. Any other response is an unexpected reply. IO errors and timeouts are `Failure::Other`.
- Autostart runs only for `Failure::Other` and at most once per `LAUNCH_INTERVAL` (1 second). It launches the current executable with `HOST_FLAG`, the directory argument, and null stdin, stdout, and stderr. On Windows it uses creation flags `0x08000000 | 0x00000200`; on Unix it starts a new process group. The child is reaped on a background thread. Never autostart in response to `Unavailable`, because another daemon may still be running or shutting down.
- On a successful handshake, the loop marks connected, publishes the initial state, clears notices, and resets backoff to 100 ms. On a lost session, it marks disconnected, drains queued commands, publishes an error when the session failed, and reconnects with exponential backoff from 100 ms up to 1 second. Dropping the client closes the command channel and exits the loop.
- While waiting in backoff, `pause` consumes and discards queued commands until the timer expires or the client is dropped. Commands sent just before a disconnect can also be dropped. Do not promise delivery of every `send` call.
- The session loop splits the local socket. A reader task forwards responses to the main loop. The main loop selects between incoming responses and outgoing commands.
- Request ids start at 1 and wrap. Timer commands and detach requests share the same id sequence. `pending_detach` maps id to the synchronous reply sender. Only a matching `Detached { id }` resolves that request; late, duplicate, and unmatched replies are ignored.
- Incoming `State(state)` replaces updates with `Ok(state)` and clears notices. Incoming `Rejected { message, .. }` sets the notice only. `Unavailable`, `Fatal`, receive errors, and a closed response channel end the connection and trigger reconnect. Outgoing writes have a 1 second timeout and end the session with `error.command_timeout` or the IO error.

## Working rules

- Preserve request id correlation and detach timeout behavior. Tests cover concurrent detaches with reversed replies, duplicate acknowledgements, stale acknowledgements after timeout and retry, and errors on desync. Do not resolve detach by arrival order.
- Daemon mode is owned by `pluto-daemon`. The client sends a detach request and reports confirmation; it does not maintain or infer the daemon detach flag.
- Keep user-facing errors localized through `pluto_core::i18n::t` and add new keys to `crates/core/locales/en.json`.
- Integration tests start `pluto_daemon::run` in a thread and use `Client::connect`. Do not switch them to `Client::open`: autostart launches the current test executable with the daemon flag, and the test binary does not run the host loop.
- Tests wait on watch updates with deadlines. Keep waits bounded instead of adding fixed sleeps.

## Verification

```sh
cargo test -p pluto-client --locked
cargo clippy -p pluto-client --all-targets --locked -- -D warnings
```

`cargo test -p pluto-client --locked` exercises the daemon and backend integration paths as well as client logic.
