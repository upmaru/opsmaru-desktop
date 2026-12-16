# Opsmaru Desktop

The shared Rust and [GPUI Kit](https://gpui-kit.com/) application for [Macus](https://github.com/upmaru/macus) and [Omacus](https://github.com/upmaru/omacus). Both products run locally without an Opsmaru account.

**Development build.** The local workspace and offline design review are available from source. The [Macus adapter](docs/macus.md) supports read-only observation. The Omacus adapter and installable bundles are pending.

Start with the [first proposal](openspec/changes/add-shared-desktop/proposal.md), [design](openspec/changes/add-shared-desktop/design.md) and [verification tasks](openspec/changes/add-shared-desktop/tasks.md). The initial scope is read-only local status on both products and owner-authorized access history on Macus.

## What ships where

| Project | Responsibility |
| --- | --- |
| Opsmaru Desktop | Workspace, application state, platform adapters, client tests and versioned executable archives with resources |
| Macus | Apple Silicon runtime and gateway, app assembly, signing, notarization, DMG, Homebrew and updates |
| Omacus | Linux gateway, CLI, systemd units, Arch packages and optional Omarchy shell integration |

Users install their platform's product. Closing the desktop leaves the local service and its work running. Future access to an Opsmaru organization requires a separate managed session. Signing in never registers the local machine.

## Run the workspace

Use Rust 1.100.0 through rustup. The workspace pins GPUI Kit 1.0.0 on the standard backend and includes the lockfile. Use Apple Silicon macOS with Xcode and its command line tools, or x86-64 Linux with a native Wayland session. See [native CI](.github/workflows/desktop.yml) for Ubuntu build packages. The launch commands below use the repository toolchain. Unset any shell-wide `RUSTUP_TOOLCHAIN` override first.

```sh
cargo run --locked -p opsmaru-desktop
```

The production entry point opens Macus on macOS and Omacus on Linux. On macOS the client reads the selected local publication. See [selection, menu and access history](docs/macus.md). On Linux **Adapter unavailable** means the build has no live connection and has not inspected your installation. Overview and Connection show the local selection, target verification, health, freshness and diagnostics. Use Up and Down to switch views, or Tab and Enter to choose a control. On macOS choose **Quit Macus** in the status menu to quit. Without a menu, closing the window quits.

### Offline design review

```sh
cargo run --locked -p design-review
```

Look for **SAMPLE DATA** in the toolbar. Use **Next scenario** to cycle through healthy, starting, interrupted, denied, missing and offline examples. Select a node in **Graph** to inspect it. In **Logs**, filter 50,000 generated requests with **Errors only**. These are synthetic examples, including on a host with Macus installed. No account, endpoint, token or state directory is needed. Never package this executable with a product.

Both executables use the same views and observation model. Keep all fixture producers in `design-review`. Future service and credential readers belong in separate adapter crates reachable only from the production entry point. The observation schema version is internal to this workspace. It makes no assumption about a product wire version.

### Verify a clean native build

From a fresh checkout on each platform, run

```sh
rustup show active-toolchain
cargo fmt --all --check
cargo build --locked --workspace
python3 scripts/check-isolation.py
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

The isolation check audits workspace dependencies and markers in both debug executables. It does not sandbox the process. Tests inject observations and inspect the headless GPUI accessibility tree. Live connections, VoiceOver and Orca use, packaging and platform performance need separate verification.

## Review a proposal

Browse [active changes](openspec/changes) or [open pull requests](https://github.com/upmaru/opsmaru-desktop/pulls). Each change includes a proposal, design, capability requirements and verification tasks. Accepted specs live under [openspec/specs](openspec/specs) after archival.

Use the Node.js and OpenSpec versions in [mise.toml](mise.toml). From the repository root run

```sh
mise install
mise exec -- openspec list
mise exec -- openspec validate --all --strict --no-interactive
```

Start a `feature/*` branch from `develop` and target `develop` for review. Keep planning and implementation in separate changes. See [project instructions](AGENTS.md).
