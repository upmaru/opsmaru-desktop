# Opsmaru Desktop

The shared Rust and [GPUI Kit](https://gpui-kit.com/) application planned for [Macus](https://github.com/upmaru/macus) and [Omacus](https://github.com/upmaru/omacus). Both products run locally without an Opsmaru account.

**Planning stage.** This repository contains OpenSpec proposals. There is no installable desktop release yet.

Start with the [first proposal](openspec/changes/add-shared-desktop/proposal.md), [design](openspec/changes/add-shared-desktop/design.md) and [verification tasks](openspec/changes/add-shared-desktop/tasks.md). The initial scope is read-only local status on both products and owner-authorized access history on Macus.

## What ships where

| Project | Responsibility |
| --- | --- |
| Opsmaru Desktop | Workspace, application state, platform adapters, client tests and versioned executable archives with resources |
| Macus | Apple Silicon runtime and gateway, app assembly, signing, notarization, DMG, Homebrew and updates |
| Omacus | Linux gateway, CLI, systemd units, Arch packages and optional Omarchy shell integration |

Users install their platform's product. Closing the desktop leaves the local service and its work running. Future access to an Opsmaru organization requires a separate managed session. Signing in never registers the local machine.

## Review a proposal

Browse [active changes](openspec/changes) or [open pull requests](https://github.com/upmaru/opsmaru-desktop/pulls). Each change includes a proposal, design, capability requirements and verification tasks. Accepted specs live under [openspec/specs](openspec/specs) after archival.

Use the Node.js and OpenSpec versions in [mise.toml](mise.toml). From the repository root run

```sh
mise install
mise exec -- openspec list
mise exec -- openspec validate --all --strict --no-interactive
```

Start a `feature/*` branch from `develop` and target `develop` for review. Keep planning and implementation in separate changes. See [project instructions](AGENTS.md).
