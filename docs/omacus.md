# Observe a local Omacus service

The Linux app shows the target and the health that the Omacus service reports on its owner socket, `/run/omacus/owner.sock`. It reads nothing else and cannot change anything.

**Omacus has no installable release yet.** Until it is set up, the app says **Omacus isn't set up**. No result below comes from an installed service.

## The contract

The adapter follows version 1 of the [owner contract](https://github.com/upmaru/omacus/blob/596cb97f87c7df87d3618232706f31fe736eae5a8942e5e6e98f92528ed43e0f/openspec/changes/publish-owner-contract/specs/owner-contract/spec.md) at Omacus revision `596cb97`. Its [published samples](https://github.com/upmaru/omacus/tree/596cb97f87c7df87d3618232706f31fe736eae5a8942e5e6e98f92528ed43e0f/contracts/owner/v1) are copied unchanged into [`crates/omacus/tests/owner-v1`](../crates/omacus/tests/owner-v1). [`source.json`](../crates/omacus/tests/owner-v1/source.json) there records the full revision, the path and the SHA-256 of each file, and a test compares them.

To move to another revision, replace the samples and `source.json` together. A new or changed sample fails the tests until the adapter reads it as recorded.

## What the adapter does

For each connection it goes through these steps in order.

1. Look up `omacus` in `/etc/passwd`. Without that account, Omacus is not set up.
2. Check the path. `/run/omacus` must be a directory and `owner.sock` a socket, both owned by `omacus`, and neither a symbolic link. No other account may be able to replace them or a directory above them.
3. Connect, and check that Linux reports the user ID of `omacus` for the program that listens. Root and the user's own account are never accepted. If the check fails, close the connection without reading or sending anything.
4. Read the greeting and check its protocol version before any other field. If the version is not 1, close without asking for a status.
5. Send `watch`, the only request this app has. Read the current status, then each later one.

Connecting, the checks and the first status have 10 seconds together. A line may have 4,096 bytes. The service repeats its status every 10 seconds, so 30 seconds without a message count as a lost connection. A repeated status is not announced as a change.

The adapter watches `/run` and `/run/omacus`. If the socket appears, disappears or is replaced, the connection is dropped before anything more is accepted from it, and the steps start over. If `/run` cannot be watched, the adapter does not connect and tries again later.

No argument, setting or environment variable selects another path or account. Only a visible window holds a connection. Hiding or closing the window closes the connection and leaves the service alone.

| Condition | Heading on [Now](overview.md#now-on-omacus) | Last status | Next attempt |
| --- | --- | --- | --- |
| No `omacus` account | Omacus isn't set up | Cleared | When the socket changes |
| The account exists, but nothing listens | Omacus isn't running, or Omacus isn't answering after a verified status | Kept and marked stale | After 1 second, doubling up to 30, or when the socket changes |
| No answer, the connection ended, or 30 seconds of silence | Omacus isn't responding, or Omacus isn't answering after a verified status | Kept and marked stale | After 1 second, doubling up to 30, or when the socket changes |
| The path is unsafe, or another account listens | Omacus can't be verified | Cleared | When the socket changes |
| The service refuses this account | No access to Omacus | Cleared | When the socket changes |
| Unsupported protocol version | Omacus and this app don't match | Cleared | When the socket changes |
| Unreadable reply | Omacus sent an unreadable reply | Cleared | When the socket changes |
| The service reports another target | Connecting to Omacus | Cleared | After 1 second, with every check repeated |

After the window was hidden or the socket was replaced, Now says **Checking Omacus again** and keeps the last status until the first new attempt ends. A stale status becomes current only after a new connection passes every check.

## Fixture results

`cargo test --locked -p omacus-observer` runs two sets of tests. In both, the test plays the service. All targets and versions are invented.

| Tests | Service | Cover |
| --- | --- | --- |
| [14 driver tests](../crates/omacus/tests/status.rs) | [A fixture](../crates/omacus/tests/fixture/mod.rs) in memory | The order of the checks, every row above with its reason, when a connection counts as lost, retry delays, late replies, hiding and quitting |
| [17 socket tests](../crates/omacus/src/socket_tests.rs), on Linux only | Real Unix sockets in a temporary directory | Every sample, line limits, silence, unsafe paths, the peer check, and a directory or socket that appears, disappears or is replaced |

The socket tests run under one account. They give the user ID of the test to `omacus` and another one to the client. A different peer is therefore a different expected ID, not a second account.

The [checks for a clean native build](../README.md#verify-a-clean-native-build) also cover Now, with synthetic observations. On 25 December 2026 they passed at `69cfcfb` on [Apple Silicon](https://github.com/upmaru/opsmaru-desktop/actions/runs/51808932367/job/160169168261) and [x86-64 Linux](https://github.com/upmaru/opsmaru-desktop/actions/runs/51808932367/job/160169168747).

## Review build on native Wayland

On 25 December 2026 the [design review](../README.md#offline-design-review) at `01dce54` ran on x86-64 Linux in a private namespace, with invented data, headless Sway 1.12, no XWayland and Orca 51.2 with a silent speech output. No service was involved.

- By keyboard alone we opened **Omacus** and went through all 16 scenarios three times: tiled at 960 × 640, tiled at 480 × 320 beside two other windows, and floating at 640 × 480. Orca was given the planned heading and sentence of each once. **LongHost** follows **NotChecked**, so it was announced as ready again.
- Sway tiled the window at 480 × 640 and then 480 × 320, although the app asks for at least 800 × 540. It also resized the floating window to 480 × 320 when told to. The sidebar folded at 480 and not at 640.
- Tab reached Now and the appearance choice with a visible ring. Down left Now open and End scrolled to the end of the 128 character host. The choice of Dark was kept.
- The accessibility tree had one heading for the product, one for the situation, **This computer, Ready** and the full host.

This does not show Hyprland under Omarchy, audible speech, reading the page with Orca's own navigation keys, or a real display.

The Macus pages were rendered before and after this change at both sizes in Light and Dark. Of 228 frames 227 were identical. The other shows a process with its hidden values, where a fading scroll bar also makes runs of the old build differ. In four runs of each build, every form of that frame from the new build also came from the old one.

## Check with a local build of Omacus

On 25 December 2026 the adapter and the app also ran against the Omacus service built from revision `596cb97`. Both ran on x86-64 Linux in a private user and mount namespace, with separate accounts for the service, its owner, the router and others, and the real path `/run/omacus/owner.sock` inside that namespace. The host was not changed.

- The owner saw the target with `failed` while the router was missing and `ready` once it answered. A client that was already open found the service when it started.
- Another account and root were refused. The service's own account did not accept itself.
- Another account and root, each listening on a socket that looked right, were reported as unverified.
- A missing account and a stopped service were told apart.
- The app itself ran on a headless native Wayland compositor. It went from **Setup required** to **Connected** with the target, then to **Connection lost** when the service stopped.

The app still showed Overview and Connection then. Now has not run against a service.

This is no evidence for an installed service. To check one, run the opt-in test as its owner.

```sh
cargo test --locked -p omacus-observer --lib -- --ignored --nocapture
```

## Not done yet

- A check of Now against the service built from source.
- A check against an installed service, with its packages and systemd unit.
- A manual check on native Wayland under Omarchy, with keyboard navigation, the built-in theme and Orca.
- Documentation of the optional shell integration, which Omacus owns.
