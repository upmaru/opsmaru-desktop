# Desktop candidates

The desktop is one input to a product build. Macus owns the app bundle, matched helper and runtime, signing and updates. Omacus owns its Arch packages. A verified archive alone cannot establish installed support.

## Build on the target

Use a clean checkout, Python 3.9 or newer, the [pinned Rust toolchain and native build dependencies](../README.md#run-the-workspace), and the standard Cargo release profile. Run the command for the host from the repository root.

```sh
# Apple Silicon with Xcode command line tools
python3 scripts/candidate.py build aarch64-apple-darwin

# x86-64 Linux with binutils
python3 scripts/candidate.py build x86_64-unknown-linux-gnu

# ARM64 Linux with binutils
python3 scripts/candidate.py build aarch64-unknown-linux-gnu
```

Each [native CI job](../.github/workflows/desktop.yml) builds its own locked release, checks a round trip against the executable and retains its own artifact for five days. Find the versioned tar and sibling JSON manifest in `dist/<full Git revision>/` or download the artifact for that revision and target. The outer CI download contains the pair. Pin the inner tar and JSON bytes. A rebuild of the same revision may produce different bytes.

| Target | Baseline and runtime | Accepted consumer protocol |
| --- | --- | --- |
| `aarch64-apple-darwin` | macOS 26.0 or later on Apple Silicon. The builder sets and checks the deployment target. System frameworks including AppKit, Metal and Security, and system dylibs only. | `macus-live-v1` covers the [Macus adapter](macus.md) with endpoint schema 1, Phoenix 2.0.0 framing and runtime and access payloads at v1. |
| `x86_64-unknown-linux-gnu` | Ubuntu 24.04 build baseline, glibc 2.39, native Wayland, xkbcommon, fontconfig, fonts and a Vulkan driver. No shell plugin required. | `omacus-owner-v1` covers the [Omacus adapter](omacus.md) with version 1 of the owner protocol. An `offline` pin, for earlier candidates without a live adapter, must fail. |
| `aarch64-unknown-linux-gnu` | The same as for x86-64 Linux, on ARM64. | The same as for x86-64 Linux. |

Manifest schema 1 records the version, full source revision, target, minimum platform, libraries, protocol ranges (inclusive), embedded resource inventory, executable size and archive SHA-256. Library names come from `otool -L` or ELF `NEEDED` entries plus the Wayland and Vulkan loaders on Linux. The Linux builder also checks glibc symbol versions and the dynamic loader. The two Linux archives cannot stand in for each other, because the verifier checks the ELF machine. The baseline uses Vulkan. The optional GL backend can also load EGL and Wayland EGL. This does not qualify a particular driver or distribution.

For ARM64 Linux, CI runs the same build, tests and candidate checks as for x86-64, on an ARM64 virtual machine with Ubuntu 24.04. In [run 51835851155](https://github.com/upmaru/opsmaru-desktop/actions/runs/51835851155) at `bcce9bb`, both ran the same tests with the same results, and the ARM64 candidate passed its checks. CI opens no window on a real display and uses no graphics driver. Real ARM64 hardware, Omarchy on ARM64 and its graphics drivers have not been tried. Tasks [5.3 and 5.4](../openspec/changes/add-shared-desktop/tasks.md#5-opt-in-platform-qualification) cover each architecture on its own.

The tar contains exactly one executable named `opsmaru-desktop` with mode 0755. Its icons, fonts, themes, mark and pictures are embedded and listed in the manifest. Packaging checks the production binary for review markers and never copies adjacent files, installers, updaters or services.

## Embedded design files

`resources` in the manifest has exactly these 57 entries. Each gives the byte offset, size and SHA-256 of the file in the executable.

| Kind | Paths | Source |
| --- | --- | --- |
| Icons | `icons/` with `activity.svg`, `bot.svg`, `box.svg`, `boxes.svg`, `check.svg`, `chevron-left.svg`, `chevron-right.svg`, `chevrons-up-down.svg`, `circle.svg`, `circle-check.svg`, `circle-dashed.svg`, `circle-x.svg`, `clock-alert.svg`, `close.svg`, `copy.svg`, `eye.svg`, `eye-off.svg`, `fingerprint-pattern.svg`, `folder.svg`, `folder-git-2.svg`, `globe.svg`, `hand.svg`, `hard-drive.svg`, `info.svg`, `laptop.svg`, `layout-grid.svg`, `list.svg`, `loader.svg`, `lock.svg`, `memory-stick.svg`, `minus.svg`, `monitor.svg`, `network.svg`, `plus.svg`, `refresh-cw.svg`, `rotate-ccw-clock.svg`, `search.svg`, `settings.svg`, `shield-check.svg`, `terminal.svg`, `triangle-alert.svg` and `users-round.svg` | The `gpui-kit-assets` crate pinned in `Cargo.lock` |
| Fonts | `fonts/` with `HostGrotesk-Regular.ttf`, `HostGrotesk-Medium.ttf`, `HostGrotesk-SemiBold.ttf` and `JetBrainsMono-Regular.ttf` | [Committed design files](../crates/workspace-ui/assets/README.md) |
| Themes | `upmaru.json` | Committed design files |
| Mark | `mark.svg` | Committed design files |
| Pictures | `pictures/` with `orb.png`, and `parts`, `past`, `ring` and `setup`, each with `-dark.png` and `-light.png` | Committed design files |

The builder reads each file from its source, checks it against its committed record where there is one, and finds the same bytes in the executable. The verifier rejects a missing, damaged or unlisted file and names it.

The icons are the ones the workspace draws. Its views name all 42 of them, those of Macus in [`icons.rs`](../crates/workspace-ui/src/icons.rs). Thirteen are only for the [card with a request](workspace/requests.md) and the pages that come with it, which no product shows yet. Kit embeds the rest of its default set of 107 icons too. The workspace never draws those, so the manifest does not list them. The archive hash still covers them.

### Licenses the product must ship

The archive holds only the executable, so a product adds these texts to its own bundle or package. Take them from this repository at the revision of the candidate.

| Text | Covers |
| --- | --- |
| [`fonts/HostGrotesk-OFL.txt`](../crates/workspace-ui/assets/fonts/HostGrotesk-OFL.txt) | Host Grotesk |
| [`fonts/JetBrainsMono-OFL.txt`](../crates/workspace-ui/assets/fonts/JetBrainsMono-OFL.txt) | JetBrains Mono |
| [`Lucide-LICENSE.txt`](../crates/workspace-ui/assets/Lucide-LICENSE.txt) | The Lucide icons, ISC and MIT |
| [`Alacritty-LICENSE.txt`](../crates/terminal/Alacritty-LICENSE.txt), for macOS only | `alacritty_terminal`, the engine of the terminal, Apache 2.0. It is the text from the published package. |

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

The first command makes no writes. The second repeats verification and writes only the checked executable into a new directory under a trusted parent. Both check the two hashes before interpreting the manifest or archive. Verification reconstructs the expected single-file tar in memory to reject different paths, modes, links and extra entries. It checks the native executable header and every listed design file before staging. Use only a successful result. Keep the active pair unchanged until the product completes its own assembly checks.

Run `python3 -B scripts/test_candidate.py` for pinned consumer fixtures and rejection cases. After a native build, run `python3 -B scripts/check-candidate.py <target> "$(git rev-parse HEAD)"` for the CI round trip. Its local hashes test transport and inventory only. Product assembly, rollback testing, hardware acceptance and release approval are separate steps.

## Update Macus

Macus keeps its own list of resources and its expected minimum platform beside its pin and accepts only an exact match. Its current pin keeps working with the archive it names. A candidate with another inventory or minimum fails until Macus changes that check and its pin together.

1. Merge the desktop change.
2. Take the archive and manifest from a trusted CI build of the merged revision.
3. Review the revision and both hashes.
4. In one Macus pull request, change the resource list, the minimum platform where it differs, and the pin, and add the font licenses above to the bundle. Check that the Lucide text is in it too.
5. To roll back, return to the previous pin, list and minimum together. The previous archive must still be available, because a rebuild may have different bytes. CI keeps its own for five days.
