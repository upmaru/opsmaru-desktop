# Proposal

## Why

Macus and Omacus need to tell an owner which machine they are looking at, what is running and whether the displayed information is current. Sharing the complete application lets both products use the same navigation, live state and recovery behavior while keeping their different host permissions and installers.

## What Changes

- Build one Rust and GPUI Kit workspace. First deliver a read-only local overview that identifies the selected installation, service health and freshness without a central account.
- On Apple Silicon, observe Macus runtime status and authorized access history through the Macus adapter. On x86-64 and ARM64 Omarchy, show the selected target and health through the Omacus owner socket. Keep the CLI and services independent of the window.
- Make unavailable features explicit. Isolate subscriptions and data by verified context. A disconnected or denied source cannot silently switch to another machine.
- Provide a separate design review executable for synthetic scenarios and performance comparisons. Produce versioned desktop archives for the two product packagers.

## Capabilities

### New Capabilities

- `desktop-workspace` covers navigation, context isolation, freshness, accessibility and design review.
- `local-observation` covers Macus and Omacus connection rules, bounded access history and recovery.
- `desktop-artifacts` covers compatibility metadata, resource integrity and independent product packaging.

### Modified Capabilities

None.

## Impact

The [Macus integration plan](https://github.com/upmaru/macus/pull/101) and [Omacus integration plan](https://github.com/upmaru/omacus/pull/3) are proposals. Macus has a [Swift reference client](https://github.com/upmaru/macus/pull/92). Omacus needs a published owner protocol before live integration. This change establishes a testable first client and leaves each product in charge of rollout.

Full Macus replacement requires follow-up work on local enrollment, instances, terminal, setup and confirmed helper actions. Managed Opsmaru sessions, machine registration, policy decisions, browser reuse and Windows builds are outside this first change. Shipping this read-only client alone cannot establish product parity.
