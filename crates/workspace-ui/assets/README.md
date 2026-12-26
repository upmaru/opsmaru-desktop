# Design assets

The desktop embeds these committed files. Builds and running apps never fetch them, so the workspace builds without network access or access to the design repository.

## Design files

`upmaru.json`, `tokens.json` and `mark.svg` come from a version tag of the private `upmaru/design` repository. [`design.json`](design.json) records the tag, its commit, the source path of each file and its SHA-256. Someone with access updates them, and nothing else, with:

```sh
python3 scripts/copy-design.py v0.5.0
```

The script fetches and checks every file before writing any. An unknown tag leaves the files alone, and a second run with the same tag changes nothing.

`workspace_ui::assets::Source` serves the themes, the mark and the fonts by their paths in this directory, such as `upmaru.json`, `mark.svg` and `fonts/HostGrotesk-Regular.ttf`. The executable holds one copy of each, and the [candidate manifest](../../../docs/candidates.md#embedded-design-files) lists them by the same paths. `tokens.json` is not embedded. The tests compare the palette with it.

The sidebar draws the mark unaltered beside the product name in both appearances.

## Fonts

| File | Project | Version | Source |
| --- | --- | --- | --- |
| `HostGrotesk-Regular.ttf`, `-Medium.ttf`, `-SemiBold.ttf` (400, 500, 600) | [Host Grotesk](https://github.com/Element-Type/HostGrotesk) | release 1.002 | `fonts/ttf/` in the release archive `HostGrotesk-1.002.zip` |
| `JetBrainsMono-Regular.ttf` (400) | [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) | tag v2.304 | `fonts/ttf/JetBrainsMono-Regular.ttf` |

[`fonts/fonts.json`](fonts/fonts.json) records the commit, source path and SHA-256 of each file. These are the full, unmodified files, so names and paths in other scripts still display. Both fonts are licensed under the SIL Open Font License 1.1. Products that ship the desktop must also ship [`fonts/HostGrotesk-OFL.txt`](fonts/HostGrotesk-OFL.txt) and [`fonts/JetBrainsMono-OFL.txt`](fonts/JetBrainsMono-OFL.txt).

The static Host Grotesk files name each weight as its own legacy family, such as `Host Grotesk SemiBold`, and give all three the typographic family `Host Grotesk`. The tests in `workspace-ui` check that each weight resolves under that one family on the build platform.

## Icons

The icons are Lucide 1.43.0 SVGs bundled with the `gpui-kit-assets` 1.0.0 crate, which `Cargo.lock` pins by checksum. Nothing is downloaded. `workspace_ui::assets::Source` serves Kit's default component icons (`Assets`) and adds only the extra icons the views use, embedded with Kit's `icon_assets!` macro:

| Icon | Use |
| --- | --- |
| `boxes` | Instances |
| `box` | Instance on the map |
| `rotate-ccw-clock` | Access history |
| `laptop` / `monitor` | This Mac / this Linux device |
| `clock-alert` | Stale connection |
| `activity` | Now |

The launcher, design review and the headless renderer all use this source. [`icons.json`](icons.json) records the crate, its version and checksum, the path of each extra icon in the crate and its SHA-256. The tests in `workspace-ui` check those digests against the embedded bytes and the lock file, and check that every icon the views name loads and draws visible pixels.

Lucide is licensed under the ISC License. Icons derived from Feather, such as `monitor`, `check`, `info` and `chevron-right`, are also under the MIT License. [`Lucide-LICENSE.txt`](Lucide-LICENSE.txt) is the crate's unmodified `LICENSE-LUCIDE` with both texts. Products that ship the desktop must also ship it.

See [NOTICE](NOTICE) for the names and mark.
