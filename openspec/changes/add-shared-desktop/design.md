# Design

## Context

See [the proposal](proposal.md). This repository starts without application code. The [Macus channel fixtures](https://github.com/upmaru/macus/tree/d6c0931db408b848655936c8b0bfe29b3335876d/App/Tests/MacusAppCoreTests) provide real protocol examples. The [Omacus owner connection](https://github.com/upmaru/omacus/blob/d38894dc1f2c0c5624aff9663b5baec36b418a9b94cd6d3e8f66e14398b0d7c0/openspec/changes/add-native-linux-gateway/design.md) is planned. Its wire format and peer identity must come from Omacus.

## Goals / Non-Goals

Build a complete client with a narrow first set of observations. Keep platform authentication and transport outside the view layer. The desktop cannot administer the machine, mint credentials, sign execution requests, own services or run arbitrary commands. A product without the desktop must still operate.

## Decisions

### 1. Share application state and rendering

Use one Rust workspace with a production executable, shared GPUI Kit views, a state reducer, product adapters and a separate design review executable. Pin a compatible Kit release, toolchain and lockfile together. Start with the standard GPUI backend. Sharing only widgets would duplicate subscription lifetimes and stale data handling. An embedded website would make native Wayland support depend on a browser integration.

```mermaid
flowchart LR
    Mac["Macus gateway and local history"] --> A["macOS adapter"]
    Linux["Omacus owner socket"] --> B["Linux adapter"]
    A --> S["Workspace state"]
    B --> S
    S --> V["Shared GPUI views"]
    F["Synthetic scenarios"] --> R["Design review state"]
    R --> V
```

Select the product adapter at build time. The review executable links the same views with synthetic input only. It has a separate identity, visible sample label and no live adapters. The production dependency graph excludes review fixtures. Use a virtualized log table and perform I/O and filtering outside the UI thread. Keep keyboard focus anchored to stable row IDs. Support the Mac menu bar and native Wayland without requiring the Omarchy plugin. Map an available palette to semantic colors with an accessible fallback.

### 2. Bind every observation to its source

Normalize adapter events into an identity, supported contract version, permitted features, freshness and typed observation. Derive capability availability from documented product versions and authenticated responses. Never assume a new discovery route. A missing optional capability disables its view. An incompatible base protocol prevents a live session. Keep credentials inside the adapter.

Bind each subscription to the product, installation, verified principal, target and a fresh generation. Invalidate the generation before closing old subscriptions. Clear protected data on identity change or access denial. Discard delayed reads, searches and channel frames from previous generations, including when the user returns to the same target. A transport interruption marks the last allowed snapshot stale. Only a fresh authenticated snapshot restores current status. A visible menu and window can share a topic until the last observer leaves.

A future organization session requires its own adapter, credentials, organization and project identity. Signing into that session cannot register a device. An outage cannot redirect managed requests to a local owner connection. Do not add a managed connection in this change.

### 3. Respect the product contracts

**Macus.** Match the CLI state selection and ownership checks. Read the selected installation's published endpoint. Watch for publication when absent. Use pinned TLS 1.3 without redirects or trust fallback. Authenticate the read-only Phoenix Channels V2 connection to `/live` with the permitted existing credential. Require `runtime.read` for runtime and the owner-local credential for access. Match joins and replies, maintain the 30-second heartbeat and rejoin after transient loss with backoff from one to 30 seconds. Stop retries on credential or pin rejection until the relevant input changes. Do not equate runtime readiness with open Incus access during an upgrade.

Read up to 5,000 recent log records using Macus ownership, rotation and schema rules. Follow files until the live stream overlaps the next expected sequence of the same boot. Deduplicate by gateway record ID and retain boot and sequence order. Handle legacy rows by file position. Surface declared drops and gaps. Cap retained rows at 50,000. If the server stops, label authorized file history separately from live status. Refuse unsafe files. Never use a file as an alternate live transport after authorization failure.

**Omacus.** Verify the selected socket path, parent ownership and service peer under the Omacus contract before accepting any data. Read only supported target and health fields. Treat wrong peers, incompatible versions and missing services distinctly. Keep agent MCP, provider credentials, the private router and Incus administration out of the client. Use a clearly identified fixture implementation in tests until Omacus supplies the contract. Block live acceptance until then.

### 4. Deliver inputs for product packaging

Produce one archive per supported target: `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`. Include the executable and required resources. Pair each with a manifest identifying version, full source revision, target, minimum OS or platform baseline, required libraries, supported protocol range, resource inventory and SHA-256 of the archive. Keep the digest outside the archive. A checksum supplied alongside a download alone cannot establish trust. Consumers pin reviewed values independently and verify before extraction.

The two Linux targets have the same baseline, loaders and owner protocol, and differ in the ELF machine and the dynamic loader. Build each on its own architecture instead of cross-compiling, so that the tests run on it too. The verifier rejects an archive for the other architecture, even if its manifest and pin claim the right one. A CI build does not qualify real hardware or a graphics driver, and evidence from one architecture does not count for the other.

Each product tests its own compatible pair. Macus assembles the signed app with the matched Swift helper and Elixir release and owns Sparkle updates. Omacus owns Arch packaging, dependencies and optional shell integration. No desktop self-updater, universal installer or implicit service upgrade is needed. A failed check leaves the previous pair available.

## Risks / Trade-offs

- **Different gateway capabilities.** A shared screen can imply false parity. Show only supported data and test denial separately from empty results.
- **Rendering under load.** Compare 50,000 rows, concurrent filtering and a sample graph inspector against the Swift reference on identical inputs. Record cold start, memory, idle energy and input latency, including tail latency. Agree on budgets from the baseline before claiming improvement.
- **Custom controls.** Check names, roles, focus order and announcements on VoiceOver and Orca. Headless assertions alone cannot establish usability.

## Migration Plan

Start with isolated fixtures and a review binary. Qualify each adapter independently against a pinned product revision. Hand off reviewed candidate archives for opt-in testing in each product. Preserve the Swift reference and headless paths throughout. Products can retain their existing client or roll back a compatible pair without touching user state. Track local enrollment, terminal, instance views and onboarding in separate proposals before switching Macus users. Record exact OS, hardware, revisions and redacted results separately from release approval.
