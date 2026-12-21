# Upmaru design adoption · verification

Evidence for [`adopt-upmaru-design`](../openspec/changes/adopt-upmaru-design/tasks.md), recorded per task. These are fixture and build results. Installed product, screen reader and hardware checks stay with their own tasks.

## Design files and fonts (1.1, 1.2)

Revision `ccdd025`. Sources and digests are in [`crates/workspace-ui/assets`](../crates/workspace-ui/assets/README.md).

| Item | Result |
| --- | --- |
| `upmaru/design` | v0.2.1 is tagged, commit `fb8849d7…cb0b`. `upmaru.json`, `tokens.json` and `mark.svg` copied by `scripts/copy-design.py`. They contain design values and the public `upmaru.com` URL only. |
| Copy script | A second run reported no changes and left every byte and modification time alone. `v9.9.9` failed with HTTP 404 and changed nothing. `scripts/test_copy_design.py` repeats both, plus malformed tags, invalid JSON or SVG and a missing file, against a fake GitHub CLI. |
| Fonts | Host Grotesk 1.002 (release archive) 400, 500 and 600, and JetBrains Mono v2.304 400, unmodified, with both OFL texts. Each static Host Grotesk file names its own legacy family, such as `Host Grotesk SemiBold`, and all three carry the typographic family `Host Grotesk`. |
| Offline build | `cargo build --locked --offline --workspace` on Apple Silicon. CI fetches crates and then builds offline on both targets. Nothing reads the design repository. |

Font registration happens in `workspace_ui::initialize`, before the launcher opens a window. The views keep their current fonts until task 1.3 applies the theme, which names both families.

### Apple Silicon, macOS, neither font installed

- `cargo test -p workspace-ui --test fonts` uses the platform text system, as the launcher does. Each weight resolves to its own face, with the bundled file's advances and units per em. Heavier weights draw more ink. JetBrains Mono resolves and spaces a 24-character gateway time evenly. Record cells turn ligatures off, so `->`, `!=` and `=>` keep one glyph per character, while the default shaping joins them.
- Thai and Japanese names shaped with Host Grotesk 600 fall back to platform fonts. Every character has a real glyph with visible pixels, and the two scripts use different fonts.
- Removing the 600 file makes the weights share a face, and removing JetBrains Mono stops it resolving. Both fail the test. A changed byte in a font fails the digest test, which names the file.
- An offline rendering of the three weights, a record line and the Thai and Japanese names showed each as intended.
- Locked build, formatting, Clippy, workspace tests, isolation and both script tests passed. The candidate built and verified, with a 35,172,304-byte executable. Task 4.1 records the size comparison.

### x86-64 Linux

Pending the CI run for this revision. CI installs `fonts-thai-tlwg` and `fonts-noto-cjk` as fallback fonts, as a Linux desktop would have.

Not covered here: installed products, VoiceOver and Orca, native Wayland on hardware and the views in the new fonts, which follow from task 1.3.
