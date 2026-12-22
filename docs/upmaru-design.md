# Upmaru design adoption · verification

Evidence for [`adopt-upmaru-design`](../openspec/changes/adopt-upmaru-design/tasks.md), recorded per task. These are fixture and build results. Installed product, screen reader and hardware checks stay with their own tasks.

## Design files and fonts (1.1, 1.2)

Apple Silicon results are from `ccdd025`, and the stricter mark check from `eadd3c2`. Sources and digests are in [`crates/workspace-ui/assets`](../crates/workspace-ui/assets/README.md).

| Item | Result |
| --- | --- |
| `upmaru/design` | v0.2.1 is tagged, commit `fb8849d7…cb0b`. `upmaru.json`, `tokens.json` and `mark.svg` copied by `scripts/copy-design.py`. They contain design values and the public `upmaru.com` URL only. |
| Copy script | The script reads the mark as an XML document and requires an SVG root. A second run reported no changes and left every byte and modification time alone. `v9.9.9` failed with HTTP 404 and changed nothing. `scripts/test_copy_design.py` repeats both, plus malformed tags, invalid JSON, truncated or non-SVG marks, a mark with an XML declaration and a missing file, against a fake GitHub CLI. |
| Fonts | Host Grotesk 1.002 (release archive) 400, 500 and 600, and JetBrains Mono v2.304 400, unmodified, with both OFL texts. Each static Host Grotesk file names its own legacy family, such as `Host Grotesk SemiBold`, and all three carry the typographic family `Host Grotesk`. |
| Offline build | `cargo build --locked --offline --workspace` on Apple Silicon. CI fetches crates and then builds offline on both targets. Nothing reads the design repository. |

Font registration happens in `workspace_ui::initialize`, before the launcher opens a window. The views keep their current fonts until task 1.3 applies the theme, which names both families.

### Apple Silicon, macOS, neither font installed

- `cargo test -p workspace-ui --test fonts` uses the platform text system, as the launcher does. Each weight resolves to its own face, with the bundled file's advances and units per em. Heavier weights draw more ink. JetBrains Mono resolves and spaces a 24-character gateway time evenly. Record cells turn ligatures off, so `->`, `!=` and `=>` keep one glyph per character, while the default shaping joins them.
- Thai and Japanese names shaped with Host Grotesk 600 fall back to platform fonts. Every character has a real glyph with visible pixels, and the two scripts use different fonts.
- Removing the 600 file makes the weights share a face, and removing JetBrains Mono stops it resolving. Both fail the test. A changed byte in a font fails the digest test, which names the file.
- An offline rendering of the three weights, a record line and the Thai and Japanese names showed each as intended.
- Locked build, formatting, Clippy, workspace tests, isolation and both script tests passed. The candidate built and verified, with a 35,172,304-byte executable. Task 4.1 records the size comparison.

### x86-64 Linux, Ubuntu 24.04, neither font installed

CI run [50811163786](https://github.com/upmaru/opsmaru-desktop/actions/runs/50811163786) at `eadd3c2` installed `fonts-thai-tlwg` and `fonts-noto-cjk` as fallback fonts, as a Linux desktop would have.

- The font test used the platform text system and reported neither font installed. Each weight resolved to its own bundled face with heavier weights drawing more ink. Records were monospaced and shown without ligatures. Thai and Japanese names fell back to platform fonts with visible glyphs.
- The workspace built offline after fetching crates. Formatting, Clippy, workspace tests, isolation, both script tests and candidate verification passed.

Not covered here: installed products, VoiceOver and Orca, native Wayland on hardware and the views in the new fonts, which follow from task 1.3.

## Themes and palette (1.3)

Apple Silicon results are from `d1f9d8d`. These are fixture and build results on one machine. Linux results follow from CI.

| Item | Result |
| --- | --- |
| Theme file | `theme::apply` registers `upmaru.json` with Kit, makes Upmaru Light and Upmaru Dark the Kit light and dark themes and changes the mode. The copied color assignments are gone. Kit takes its colors and both font families from the file. Radius and type sizes still come from `theme.rs` until task 1.4. |
| View palette | Values come from `tokens.json`. `action` is the ink fill of a primary button, `link` takes links, and `focus` takes the focus ring and the bar of a selected history row. Selected text and icons use ink. |
| Match | A test reads `tokens.json` and checks every palette role and the `glass` token against it. Another loads the file into Kit and checks each Kit color a role stands for, 73 in all, against the palette in both modes. |
| Contrast | Ink, muted and focus on `page`, `panel`, `raised` and `selected`. Link and the three status colors on `page`, `panel` and `raised`, and each status color on its tint, at 4.5:1. Focus, `control` and `action` at 3:1, and `on-action` on `action` at 4.5:1. All pass in both modes, with and without increased contrast. A failing pair is reported by name and value. |
| Frosted sidebar | The tint is `panel` at 78% in Light and 89% in Dark, as the `glass` token says. Over black and white backdrops, with sRGB and linear blending, ink labels stay at 4.5:1, and focus and the status icons at 3:1. Other palettes and reduced transparency get a solid sidebar with muted labels. |
| Increased contrast | Requested at launch, it gives a solid sidebar and draws `line` as `control` and `muted` as `ink`, in the view palette and in Kit, including when Kit reloads the theme after registration. |
| Supplied palettes | An unreadable palette falls back to the Upmaru theme for that mode in full, views and Kit. An accepted one is written over the matching Kit colors, so views and controls change together. |
| Appearance changes | Switching between System, Light and Dark keeps the open page, its focus and its scroll offset. In Access history the filter text, its focus, the selected request and the visible rows stay the same. |
| Offline review | Healthy, Interrupted, Missing and Denied rendered in both modes at 960 × 640 and 800 × 540 in the new colors and fonts. Sizes are unchanged until task 1.4. |
| Checks | Locked offline build, formatting, Clippy, workspace tests, isolation, both script tests and strict OpenSpec validation passed. The candidate built and verified, with a 35,189,664-byte executable. |

Not covered here: Linux, native blur on a real backdrop, a launch with Increase Contrast or Reduce Transparency, screen readers and the rendered focus ring, which Kit draws at half opacity until task 3.2.

## Icon asset source (2.1)

Apple Silicon results are from `539e962`. The extra icons, their sources and digests are in [`crates/workspace-ui/assets`](../crates/workspace-ui/assets/README.md#icons).

| Item | Result |
| --- | --- |
| Source | `workspace_ui::assets::Source` serves `rotate-ccw-clock`, `laptop`, `monitor` and `clock-alert` through Kit's `icon_assets!` and falls back to Kit's `Assets` for everything else. `AllAssets` is not used. The launcher, and so production and design review, and the headless renderer use it. |
| Provenance | The SVGs are the Lucide 1.43.0 files bundled with `gpui-kit-assets` 1.0.0, read from the crate that `Cargo.lock` pins. Nothing is downloaded or copied. `icons.json` records the crate, its checksum, each file's path and SHA-256, and the licence: ISC, plus MIT for `monitor`, which derives from Feather. `Lucide-LICENSE.txt` is the crate's unmodified `LICENSE-LUCIDE`. |
| Views | The views name 11 icons today, all in Kit's `Assets`: `check`, `chevron-right`, `circle-check`, `circle-x`, `file-text`, `globe`, `info`, `layout-dashboard`, `refresh-cw`, `square-terminal` and `triangle-alert`. They switch to the extra icons in task 2.2. |

### Apple Silicon, macOS

- `cargo test -p workspace-ui --lib assets` finds every `IconName::` the views and design review name, adds the four extra icons, loads each through the source and rasterizes it at 16 px with GPUI's SVG renderer, the one `svg()` elements use. Each draws at least one pixel with half or more coverage. The record test checks each embedded icon's SHA-256, the crate version and checksum against `Cargo.lock`, that no extra icon shadows one of Kit's, and the licence digest.
- Dropping `ClockAlert` from the source fails both tests: the record no longer matches and `icons/clock-alert.svg` is not embedded. A view naming `ClockFading`, which neither source embeds, fails with its path. Serving only Kit's icons, serving a blank SVG and changing a recorded digest each fail.
- `scripts/check-isolation.py` now requires the four extra icon paths in both executables. Registering Kit's `Assets` in the launcher instead fails it.
- The release executable contains each extra icon's exact bytes. The candidate built and verified, with a 35,167,200-byte executable. Its manifest does not list the extra icons yet; task 4.1 changes the inventory.
- The headless renderer wrote all 16 overview frames with the composed source, and the Denied frame shows every icon the views draw today.
- Formatting, the locked offline build, workspace tests, Clippy with warnings denied, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed. The CI step's `cargo clean` was not repeated locally.

Not covered here: x86-64 Linux, which CI runs on the pull request, the extra icons drawn by a view through the GPU renderer, which follows from task 2.2, and installed products.

## Status colors and icons (2.2)

Apple Silicon results are from `5e66c1c` on macOS 27.2.1. These are fixture and headless rendering results.

| Connection | Tokens | Icon |
| --- | --- | --- |
| Connected | `ok` on `ok-tint` | `circle-check` |
| Connecting | `live` on `live-tint` | `info` |
| Connection lost | `warn` on `warn-tint` | `clock-alert` |
| Offline, access denied, incompatible version | `danger` on `danger-tint` | `circle-x` |
| Setup required, adapter unavailable | `muted` on `panel`, with a `line` border | `info` |

The badge on Overview and Connection shows the text, icon and fill. The icon beside the device takes the same color and its label keeps the sidebar's. The Freshness reading on Overview repeats the color on its value and icon. Access history uses `rotate-ccw-clock` in the sidebar and on its card, and this device uses `laptop` on macOS and `monitor` on Linux.

The palette has a `live` pair. It is checked like the other status pairs: against `tokens.json`, for contrast on every surface and on its tint, on frosted glass, as part of a supplied palette that is accepted or rejected as a unit, and against Kit's `info`, `cyan` and `cyan_light` in the theme file on its own and after the palette is applied.

On frosted glass a neutral icon is `ink`, like its label. `muted` reaches 3.89:1 in Light and 5.82:1 in Dark over the worst backdrop with the sRGB blending macOS uses, but 2.94:1 in Dark over white if the blend were linear, which the glass test also covers.

### Apple Silicon, macOS

- `cargo test -p workspace-ui --test status` replays the ten review scenarios in order, then Connecting, which none of them shows, and returns to Healthy. It does so on Overview and Connection, in both appearances. For each state it checks the labels, that its icon is drawn exactly twice and no other status icon is drawn, and the badge's painted fill and border against `tokens.json`.
- The same test renders 48 frames with GPUI's Metal renderer at 960 × 640 and scale 2. The badge text, the badge icon and the icon beside the device contain solid pixels of the state's color and none of another status color. No pixel in any frame has the `ask` or `ask-tint` color.
- Every state change gives the one live region one new text, equal to its text at `e0e7434`. Switching appearance or receiving the same state again changes nothing, and the region stays the same node.
- The accessibility tree of all ten scenarios and Connecting on Overview, Connection and Access history, dumped at `e0e7434` and at this revision, is identical.
- Changing a color, icon, border, word or the region's id, adding a second live region, leaving out the badge text or using `ask` for `live` each fail a test. Those changes were reverted.
- The headless example wrote 44 frames: the ten scenarios and Connecting at both sizes in both appearances. Each state was legible with its color, icon and text, and nothing moved or wrapped compared with the frames at `e0e7434`. At 14 px the alert mark inside `clock-alert` is small, so the text and color carry that state more than the icon's detail.
- Formatting, the locked offline build, Clippy with warnings denied, workspace tests, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed. The candidate built and verified, with a 35,295,984-byte executable. Its manifest still lists `file-text` and `square-terminal`, which no view uses now, and none of the four extra icons. Task 4.1 changes the inventory.

Not covered here: x86-64 Linux, which CI runs. The status test prints that it skips the text and icon pixels where no headless renderer is available, and still checks labels, icons and the badge's fill and border there. A unit test covers the text and icon color of every connection on both platforms. Also not covered are native blur on a real backdrop, speech from VoiceOver and Orca, and installed products.

## Full request time (3.3)

Apple Silicon results are from `149105f` on macOS 27.2.1, with neither bundled font installed. These are fixture and headless layout results.

The Time column is 224 px. The loss marker is the `triangle-alert` icon at 14 px in the palette's warn colour, which `stale` holds until task 1.3 replaces the palette. It sits 4 px before the time on the same line, and has its own accessible label, "Records lost before this request". Times without a marker start at the cell's left edge. A longer value ends in an ellipsis and the cell label keeps it whole. The cell label and the search text are unchanged. Record cells now name the bundled JetBrains Mono, so the column fits the same text before and after task 1.3 sets the theme's monospace family. The design review sample writes gateway times and has dropped records, both together and a sequence gap in rows 2 to 4.

`cargo test -p workspace-ui --test history_times` lays out Access history in the desktop window with the platform text system and the fonts `initialize` registers, at 960 × 640 and 800 × 540 and scale factors 1 and 2, with 50,000 rows:

| Row | Marker | Time box | Shaped width |
| --- | --- | --- | --- |
| `2026-11-23T10:15:02.412Z` | none, dropped, gap, both | 188 px, starting at the cell's edge or after the 14 px marker | 187.2 px, equal to 24 bundled advances |
| 35 characters | none | 208 px, shortened | 273 px |
| 35 characters | dropped and gap | 190 px, shortened | 273 px |

The cell's content box is 208 px at every size and scale, so a marked gateway time needs 206 px. Every marker shares its time's line box, each marked row exposes one labelled image node, and rows 100 and 49,999 are not laid out. The test fails with a 202 px column for an unmarked time (186 of 187.2 px) and with 221 px for a marked one (187 of 187.2 px), and also fails if the time is not truncated or the marker stacks above the time. Those changes were reverted.

Unit tests cover 50,000 gateway rows with dropped records, gaps and both at both window sizes in the default test platform: one marker label per visible marked row, at most 2,000 cell renders, unchanged search text, the filter `dropped` returning 25,000 rows in their original order, selection by id, and no match for the marker's label. The design review test checks the full sample times, the three loss texts and three marker labels at both sizes.

Locked build, formatting, Clippy, workspace tests, isolation, both script tests and candidate verification passed on Apple Silicon.

Not covered here: the same layout on x86-64 Linux, which CI runs with the platform text system there; widening the column by dragging; screen reader speech for the marker; and pixel rendering of the icon, which task 2.1 covers.
