# pluto-ipc

Versioned local socket protocol shared by the daemon, client, and tests.

## Boundaries

- This crate owns message types, framing, protocol version, and endpoint naming. It must not contain timer rules, reconnect logic, daemon lifecycle, or UI behavior.
- It depends on `pluto-core` for `Command` and `TimerState`. Do not add dependencies on `backend`, `daemon`, `client`, `gui`, or `tui`.
- `interprocess` implements local socket discovery; `tokio::io` implements async framing.

## Layout

- `src/message.rs`: `Request` and `Response` wire enums.
- `src/lib.rs`: `data_directory`, `endpoint`, `send`, `receive`, protocol constants, and unit tests.

## Protocol

- A frame is a `u32` big-endian length followed by that many bytes of JSON. The JSON value is the tuple `(VERSION, message)`.
- `VERSION` and `MAX_SIZE` in `src/lib.rs` define the protocol version and the message size limit. Both `send` and `receive` reject messages larger than `MAX_SIZE`; `receive` checks the limit before allocating the payload and rejects unknown versions.
- `send` rejects serialization failures and oversized messages as `InvalidData`. `receive` reports oversize, malformed JSON, and version mismatch as `InvalidData`; EOF and socket errors propagate as IO errors.
- `Request` variants are `Hello`, `Command { id, command }`, and `Detach { id }`.
- `Response` variants are `State(TimerState)`, `Detached { id }`, `Rejected { id, message }`, `Unavailable { message }`, and `Fatal { message }`.
- `id` correlates command and detach replies. State broadcasts have no id. Client and daemon both depend on this correlation; do not change reply matching rules here without updating both sides and tests.
- Any wire change, including variants, fields, field types, framing, or version, requires bumping `VERSION` and updating daemon and client together. Old peers reject a different version. Update tests in this crate and the client protocol tests.

## Endpoint naming

- `data_directory(path)` creates the directory and canonicalizes it.
- `endpoint(directory)` calls `data_directory` as a side effect, hashes the canonical path with a 128-bit hash, and returns a namespaced local socket name formatted as `pluto-{:032x}`.
- Canonical aliases such as `first/.` resolve to the same endpoint; different directories resolve to different endpoints. Do not call `endpoint` as a pure path helper.
- Do not change the endpoint prefix, hash, or canonicalization without considering daemon discovery, collisions between data directories, and the endpoint test.

## Working rules

- Keep framing independent from message semantics. `send` and `receive` stay generic over `Serialize` and `DeserializeOwned`.
- Add protocol tests for framing errors, size limits, version mismatch, and endpoint scoping. Async tests use `tokio::test`; filesystem tests use `tempfile`.
- Do not add retries, timeouts, or process launching here. Those belong to `pluto-client` and `pluto-daemon`.

## Verification

```sh
cargo test -p pluto-ipc --locked
cargo clippy -p pluto-ipc --all-targets --locked -- -D warnings
```
