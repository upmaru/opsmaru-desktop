# Design

## Context

The desktop opens a [read-only Macus session](../../../docs/macus.md). The [Macus assembly check](https://github.com/upmaru/macus/blob/80dc95b2113f00b78c3b89a0683bfb7da6469335/Integration/scripts/check-desktop-assembly.py) currently calls the helper directly. That proves the executable works but leaves the desktop's path selection, process handling and result decoding untested.

## Goals / Non-Goals

Give the production macOS adapter a narrow interface for an explicitly requested operation. Keep observation available when the helper is missing or incompatible. This design grants no UI permission to start a runtime or remove services. Macus owns installation policy, the runtime and the release.

## Decisions

### Resolve the executable inside the running app

Use a macOS-only adapter outside the observer and shared views. Take the physical application executable as the anchor. Require the installed layout `<name>.app/Contents/MacOS/Macus` and derive the sibling `Contents/Helpers/macus`. Validate the bundle components and helper without following links. Require a regular executable within the same bundle. Reject redirects, traversal, missing files and changes of identity between validation and launch. Bind execution to the verified file identity and fail closed if the platform cannot do so. A path prefix or a one-time check at app startup can accept a replacement.

Use a typed request with no executable, shell, environment override or free-form arguments from the caller. Reject a mutation for a non-default selection before launch. Silently redirecting it to the default state would affect a different runtime. Start with closed stdin and a minimal environment. Exclude state overrides (`MACUS_STATE_DIR`, `TIM_STATE_DIR`), fixture and draft flags, loader overrides and credentials. Preserve the owner's normal CLI discovery for standard setup without ever using PATH to locate the helper. Validate the returned state against the default state selected for this action. Opening a window, receiving an observation or reconnecting never triggers a child.

### Bind each result to one request

Use the [CLI contract](https://github.com/upmaru/macus/blob/80dc95b2113f00b78c3b89a0683bfb7da6469335/docs/cli.md) at the reviewed product revision. Keep all commands except the non-mutating check inaccessible from the desktop command line. Later UI changes must enforce stable location, ownership, confirmation and eligibility before calling the internal operations.

| Operation | Fixed helper arguments | Required success evidence |
| --- | --- | --- |
| Explicit compatibility check | `capabilities --json` | `platform` equal to `darwin`, matching `architecture`, `virtualization` equal to `apple-vz` and boolean `supported`, `nested_virtualization` and `virtiofs` |
| Standard setup | `start --json --progress plain` | Ready and connected, matching default state and client result |
| Setup without local client configuration | `start --without-client --json --progress plain` | Ready, `connected` and `installed` both false, matching default state, `client_setup` equal to `skipped` and setup guidance |
| Remove owned services | `services remove --json` | Matching state and boolean `removed`, including false on a no-op |
| Recover moved bundle | `services remove --stale --json` | Same result contract, available only as a distinct request |

Decode exactly one JSON object on stdout for exit 0. Accept additive fields while requiring the expected types and mutually consistent fields. For failure, require empty stdout and parse the final error envelope on stderr after any plain progress. Never parse progress text as a result. Use the stable code for classification. Messages can vary by locale.

| Helper signal | Adapter outcome |
| --- | --- |
| `conflict` | Ownership or concurrent operation conflict |
| `invalid_configuration` | Configuration needs attention |
| `not_found` | Missing resource |
| `unavailable` | Service unavailable |
| `timeout` | Helper timed out |
| `io` | I/O failure |
| `invalid_request` | Request rejected |
| `interrupted` with exit 130 | Interrupted |

Accept operational errors on exit 1 and usage errors with `invalid_request` on exit 2. Treat other exit and envelope combinations, missing or unknown codes, invalid UTF-8, truncated output and wrong result shapes as protocol failures. Distinguish local refusal, spawn failure, deadline, output limit and cancellation from a helper-reported error. Return only typed facts and safe guidance. Keep child text, tokens, paths from untrusted output and arbitrary suggested commands out of logs and UI actions.

### Own the process to completion

Run off the GPUI thread. Reject overlapping operations for the default state. Give each request a generation and one terminal result. Drain stdout and stderr concurrently with independent 1 MiB byte ceilings per invocation, counted before decoding. Use bounded progress delivery so a slow consumer cannot stall the child. Enforce a monotonic deadline covering launch and output, using 10 seconds for the check, 1,800 for setup and 650 for removal.

On owner cancellation, context loss, deadline or excess output, stop accepting events, signal the owned child, and reap it. Allow a bounded five-second grace period before terminating a nonresponsive child. Bound pipe cleanup even when descendants hold descriptors. Never send signals to launchd services or unrelated processes. Cancellation cannot undo completed service changes. Observe the current state afresh before offering another operation. Closing an idle window has no effect on the runtime.

### Verify the actual product boundary

Expose only an explicit, non-mutating `--check-macus-helper` diagnostic on the macOS production executable. It runs before the UI and observer, accepts no additional options and returns a bounded machine-readable compatibility outcome with no raw output. This lets the Macus assembly test exercise the shipped adapter and helper together without onboarding, service changes or a synthetic runtime mode in production. Run it only against a pinned candidate that declares support in its reviewed build evidence. An older executable could ignore the option and open the normal UI. The diagnostic does not establish location eligibility or authorization for mutations.

Macus independently verifies the pinned desktop archive and manifest, helper identity, server revision, receipt and seal. Record both revisions, target, digests and observed result. Use synthetic children in the adapter tests for harmful or exceptional cases. Verify the matching real CLI shapes in isolated Macus fixtures. A direct CLI test alone cannot qualify the adapter.

## Risks / Trade-offs

- A replaced helper can execute foreign code. Test substitution during launch as well as symlinks and a hostile PATH.
- Progress volume may exceed the budget. Report the limit and reconcile state before retrying. Never silently retry a mutation.
- Older pairs may lack these operations. Preserve read-only use and the last verified product pin until a new pair passes.

## Migration Plan

Land and validate the adapter separately from presentation. Produce a clean Apple Silicon candidate from the reviewed revision. Macus tests a proposed new pin before accepting it. Roll back by retaining the prior verified bundle. Neither rollout nor rollback changes runtime state.
