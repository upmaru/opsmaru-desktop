# Desktop candidates

The desktop is one input to a product build. Macus owns the app bundle, matched helper and runtime, signing and updates. Omacus owns its Arch packages. A verified archive alone cannot establish installed support.

## Build on the target

Use a clean checkout, Python 3.9 or newer, the [pinned Rust toolchain and native build dependencies](../README.md#run-the-workspace), and the standard Cargo release profile. Run the command for the host from the repository root.

```sh
# Apple Silicon with Xcode command line tools
python3 scripts/candidate.py build aarch64-apple-darwin

# x86-64 Linux with binutils
python3 scripts/candidate.py build x86_64-unknown-linux-gnu
```

Each [native CI job](../.github/workflows/desktop.yml) builds its own locked release, checks a round trip against the executable and retains its own artifact for five days. Find the versioned tar and sibling JSON manifest in `dist/<full Git revision>/` or download the artifact for that revision and target. The outer CI download contains the pair. Pin the inner tar and JSON bytes. A rebuild of the same revision may produce different bytes.

| Target | Baseline and runtime | Accepted consumer protocol |
| --- | --- | --- |
| `aarch64-apple-darwin` | macOS 15.0 or later on Apple Silicon. The builder sets and checks the deployment target. System frameworks including AppKit, Metal and Security, and system dylibs only. | `macus-live-v1` covers the [Macus adapter](macus.md) with endpoint schema 1, Phoenix 2.0.0 framing and runtime and access payloads at v1. |
| `x86_64-unknown-linux-gnu` | Ubuntu 24.04 build baseline, glibc 2.39, native Wayland, xkbcommon, fontconfig, fonts and a Vulkan driver. No shell plugin required. | `offline` explicitly accepts a workspace with no live adapter. The supported protocol map is empty. An Omacus live pin must fail. |

Manifest schema 1 records the version, full source revision, target, minimum platform, libraries, protocol ranges (inclusive), embedded resource inventory, executable size and archive SHA-256. Library names come from `otool -L` or ELF `NEEDED` entries plus the Wayland and Vulkan loaders on Linux. The Linux builder also checks glibc symbol versions. The baseline uses Vulkan. The optional GL backend can also load EGL and Wayland EGL. This does not qualify a particular driver or distribution.

The tar contains exactly one executable named `opsmaru-desktop` with mode 0755. GPUI Kit embeds the assets. The manifest lists each workspace icon by path, byte offset, size and SHA-256 from the locked asset crate. Consumers updating to the workspace header, readings and device footer must also verify `chevron-right`, `refresh-cw` and `square-terminal` in the icon inventory. Packaging checks the production binary for review markers and never copies adjacent files, installers, updaters or services.

## Verify before assembly

Use the verifier from a trusted checkout. Keep a separate pin in the consuming product under review. Select the expected revision, version, target and protocol there. Authenticate both hashes through an independently reviewed build or trusted CI record for that revision. The build prints the SHA-256 of each output. Never accept hashes supplied solely by the download or generate the product pin from those files.

Example pin shape for Macus, with placeholders to replace during review

```json
{
  "version": "0.1.0",
  "revision": "<full 40-character Git commit>",
  "target": "aarch64-apple-darwin",
  "protocol": "macus-live-v1",
  "sha256": "<reviewed archive SHA-256>",
  "manifest_sha256": "<reviewed manifest SHA-256>"
}
```

```sh
python3 scripts/candidate.py verify "$archive" "$manifest" --pin "$product_pin"
python3 scripts/candidate.py verify "$archive" "$manifest" --pin "$product_pin" --stage "$new_directory"
```

The first command makes no writes. The second repeats verification and writes only the checked executable into a new directory under a trusted parent. Both check the two hashes before interpreting the manifest or archive. Verification reconstructs the expected single-file tar in memory to reject different paths, modes, links and extra entries. It checks the native executable header and every required icon before staging. Use only a successful result. Keep the active pair unchanged until the product completes its own assembly checks.

Run `python3 -B scripts/test_candidate.py` for pinned consumer fixtures and rejection cases. After a native build, run `python3 -B scripts/check-candidate.py <target> "$(git rev-parse HEAD)"` for the CI round trip. Its local hashes test transport and inventory only. Product assembly, rollback testing, hardware acceptance and release approval are separate steps.
