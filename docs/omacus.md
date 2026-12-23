# Observe a local Omacus service

**Not available yet.** Omacus has not published the contract of its owner socket, so the Linux build has no live adapter and shows **Adapter unavailable**. The `omacus-observer` crate holds the part that does not depend on that contract. No executable links it, and `scripts/check-isolation.py` keeps it that way for now.

## What the adapter does

The adapter reads the target and the health of one selected service, and nothing else. For each connection it goes through these steps in order.

1. Check who the operating system reports at the other end. If that is not the expected service, or is unknown, close the connection without reading anything.
2. Read the protocol version. If it is not supported, close the connection without asking for a status.
3. Read the current status, then each later one.

Connecting, both checks and the first status have 10 seconds together. If the endpoint changes meanwhile, or later, the connection is dropped before anything more is accepted from it, and the steps start over. Only a visible window holds a connection. Hiding or closing the window closes the connection and leaves the service alone.

| Condition | Workspace | Last status | Next attempt |
| --- | --- | --- | --- |
| Nothing at the selected endpoint | Setup required | Cleared | When the endpoint changes |
| No answer, or the connection ended | Offline, or Connection lost after a verified status | Kept and marked stale | After 1 second, doubling up to 30 |
| Another program answers | Access denied | Cleared | When the endpoint changes |
| The service refuses this owner | Access denied | Cleared | When the endpoint changes |
| Unsupported protocol or unreadable reply | Incompatible version | Cleared | When the endpoint changes |
| The service reports another target | Connecting | Cleared | After 1 second, with every check repeated |

The Connection page adds a line that tells the two Access denied and the two Incompatible version cases apart. A stale status becomes current only after a new connection passes every check.

## Fixture results

`cargo test --locked -p omacus-observer` runs 13 tests against [a fixture service](../crates/omacus/tests/fixture/mod.rs). The fixture lives in memory. Its peers, versions and messages are invented for the tests, and it opens no socket. The tests cover every row above, the order of the checks, the retry delays, late replies from a closed connection, a replaced endpoint, and hiding and quitting.

These results say nothing about an installed Omacus. The following wait for the published contract.

- Finding the socket, and checking its path and the owners of its parent directories.
- Which peer, protocol versions and messages to expect, and how to notice a changed endpoint or a service that stops answering without closing the connection.
- Connecting the adapter to the Linux workspace, and any check against a running service.
