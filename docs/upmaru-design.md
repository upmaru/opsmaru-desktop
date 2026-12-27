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

## Type sizes, spacing and radii (1.4)

Apple Silicon results are from `e3bad4c` on macOS 27.2, with neither bundled font installed. These are fixture and headless rendering results. Linux results follow from CI.

| Item | Result |
| --- | --- |
| Sizes | Page title 20, group headings and readings 15, text 14, records 13 and small labels 12. Gutter 16, gap 12, card radius 12, control radius 8, sidebar row 32. Names and headings use weight 600. The App installation section uses the same sizes. A test checks each against `tokens.json`. The sidebar's 224 px width has no token. |
| Kit sizes | Kit reads its two radii and its text and record sizes from `upmaru.json`, so `theme::refine` no longer writes them. A test loads the file alone in both modes and requires the same values as the views. |
| Smallest text | Kit draws key labels at 10.5 px, so the history hints set 12 px. The review gallery's tags had the same size and now use 12 px too. |
| Page edges | Every page now has the 16 px gutter on all sides. Overview and Connection had 14 px above and below, so their title sat higher than the one in Access history. |

### Comparison with `b219e8d`

`cargo run --locked -p design-review --example overview` now renders Overview, the end of Overview, Connection and Access history for Healthy, Interrupted, Missing, Denied and long names, in both appearances at 960 × 640 and 800 × 540. The same example and sample data were rendered from a temporary checkout of `b219e8d`, without the App installation section, which it does not have. All 80 frames of a second run were identical.

- Overview: two cards side by side at 960 and stacked at 800, as before. The page is about 26 px shorter, so all of it still fits at 960 and more of the first card shows at 800.
- Long names: installation and target wrap in full on Overview and Connection. The header shortens the target with an ellipsis and does not touch the page name.
- Access history: one more row at 960 and part of another at 800. Full gateway times with and without a marker, where `b219e8d` cut every one off.
- At 960 the Status heading loses its last letter at the table's edge, although its values show. The Time column from task 3.3 is 22 px wider, and the smaller gutters give back 12 px. The table scrolls sideways to show the column in full. At 800 the edge cuts through Path, as before.

Two defects turned up and are fixed:

- A long **Registered executable** path ran past its card and the window instead of wrapping.
- The Loss column could not hold a dropped count and a sequence gap together, which need 266 px. It is now 284 px instead of 264.

### Layout tests

`cargo test -p workspace-ui --test layout` uses the platform text system and the bundled fonts at both window sizes, both appearances and scale factors 1 and 2. It checks the title's width at 20 px, the gutter, gap, row height and painted radii, that no part of Overview overlaps the next, that a long installation, target and executable path wrap in full and keep their whole accessible value, that the cards sit side by side at 960 and stack at 800, and that key labels are 12 px. `--test history_times` now also checks that each column holds its heading and the sample's longest value.

Each of these fails a test: the old title, gutter, row height or radii; a changed radius in `upmaru.json`; a card width that never stacks or always does; an unwrapped name or path; Kit's own key label size; and the old Loss width. The changes were reverted.

Locked build, formatting, Clippy, workspace tests, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed.

Not covered here: x86-64 Linux, which CI runs with the platform text system there; the weight of names and headings, which no test measures because all Host Grotesk weights have the same widths, and which was checked in the frames; the native window, blur and screen readers; and the header, which keeps its size until task 3.1.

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

## Product mark (2.3)

Apple Silicon results are from `72a3ee3` on macOS 27.2.1. These are fixture and headless rendering results.

The flat mark replaces the letter box in the sidebar for Macus and Omacus, without a box, ring or recoloring. It is 28 px, where the box was 24.5 px, so it falls on whole pixels and the product name starts 3.5 px further right. The asset source serves the committed `mark.svg` by path, and a test compares its bytes with the digest in `design.json`. The mark has no role or label. The product name beside it stays the heading.

`upmaru/design` v0.5.0 redraws the mark: the two upright pills looked like a pause button, so the eyes are now larger ovals that lean outward and sit further apart. `scripts/copy-design.py v0.5.0` changed `mark.svg` and its record only. The themes and tokens are the same as in v0.2.1. The rendered mark matches the new file in all 8 test frames on Apple Silicon, and the test now also checks the color of each eye and of the disc between them. Of the 108 headless example frames, each differs from the same frame at `6b2c1f3` only inside the mark. The dated results below used the v0.2.1 mark.

GPUI rasterizes an embedded SVG image at twice its own size, 458 px here, and shrinks it without mipmaps. At 28 px that left color values at the edges up to 125 of 255 away from the file drawn at that size. The mark is therefore rasterized once for each size in device pixels.

- `cargo test -p workspace-ui --test mark` renders both products in both appearances at scale factors 1 and 2 with GPUI's Metal renderer. All 8 frames match the committed file, drawn over the sidebar's fill, within 2 of 255 on every channel. The corners show the sidebar's fill. The disc and both arcs have the colors worked out from the file's gradients.
- The same test finds the product name on one node of the accessibility tree, a heading, for each product. No node has the image role or names Upmaru.
- Drawing the mark in grayscale, giving it a box, wrapping it in a labelled image and using GPUI's own scaling each fail the test. Those changes were reverted.
- `scripts/check-isolation.py` now requires the mark's exact bytes in both executables.
- The headless example wrote 108 frames. The mark is legible in both appearances at both window sizes. Compared with the frames at `1e96c61`, only the mark and the product name differ.
- Formatting, the locked offline build, Clippy with warnings denied, workspace tests, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed.

Not covered here: [x86-64 Linux](#x86-64-linux-results). The test prints that it skips the pixels where no headless renderer is available, and still checks the size, the embedded file and the accessibility tree there. Also not covered are the mark over native blur, speech from VoiceOver and Orca, and installed products. The candidate manifest does not list the mark until task 4.1.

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

- `cargo test -p workspace-ui --test status` replays the review scenarios in order (ten when this was recorded), then Connecting, which none of them shows, and returns to Healthy. It does so on Overview and Connection, in both appearances. For each state it checks the labels, that its icon is drawn exactly twice and no other status icon is drawn, and the badge's painted fill and border against `tokens.json`.
- The same test renders 48 frames with GPUI's Metal renderer at 960 × 640 and scale 2. The badge text, the badge icon and the icon beside the device contain solid pixels of the state's color and none of another status color. No pixel in any frame has the `ask` or `ask-tint` color.
- Every state change gives the one live region one new text, equal to its text at `e0e7434`. Switching appearance or receiving the same state again changes nothing, and the region stays the same node.
- The accessibility tree of all ten scenarios and Connecting on Overview, Connection and Access history, dumped at `e0e7434` and at this revision, is identical.
- Changing a color, icon, border, word or the region's id, adding a second live region, leaving out the badge text or using `ask` for `live` each fail a test. Those changes were reverted.
- The headless example wrote 44 frames: the ten scenarios and Connecting at both sizes in both appearances. Each state was legible with its color, icon and text, and nothing moved or wrapped compared with the frames at `e0e7434`. At 14 px the alert mark inside `clock-alert` is small, so the text and color carry that state more than the icon's detail.
- With the sizes from task 1.4 merged in, the same tests pass and the example writes 108 frames: every state on Overview, and Healthy, Interrupted, Missing, Denied and long names on the other pages too.
- Formatting, the locked offline build, Clippy with warnings denied, workspace tests, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed. The candidate built and verified, with a 35,295,984-byte executable. Its manifest still lists `file-text` and `square-terminal`, which no view uses now, and none of the four extra icons. Task 4.1 changes the inventory.

Not covered here: x86-64 Linux, which CI runs. The status test prints that it skips the text and icon pixels where no headless renderer is available, and still checks labels, icons and the badge's fill and border there. A unit test covers the text and icon color of every connection on both platforms. Also not covered are native blur on a real backdrop, speech from VoiceOver and Orca, and installed products.

## Header (3.1)

Apple Silicon results are from `9200f82` on macOS 27.2.1, with neither bundled font installed. These are fixture, layout and headless rendering results. Later the selector left the pages of Macus for [Settings](workspace/settings.md), and their title and target now use the whole width. Omacus keeps it.

| Item | Result |
| --- | --- |
| Header | One 52 px row replaces the 42 px strip, the 40 px context line and the page title. The page heading is 20 px. The subtitle below it is 12 px and reads "Local workspace · target", with **Last known** or **Unverified** as before. The group's label still gives the workspace, page and target. |
| Selector | It keeps the name Appearance without the visible word. Each choice is 88 px wide instead of 96, so an ordinary target such as "Last known · Cedar Lab 07" fits at 800 × 540. |
| Surface | The header has the page's color, no border and no fill of its own. The app paints no window radius. |
| Overview | The explanation and the connection badge share the first line of the page. The explanation can wrap beside the badge. |
| macOS | Kit's `TitleBar` lies over the header and the top of the sidebar, without a fill or border. The 14 px buttons are placed 19 px from the top, and the sidebar's content starts at 52 px. |
| Linux | The header has no window handling, and the sidebar's content starts at the top. |
| Sidebar | It fills the window height. The divider above the local device is gone. |
| Design review | It keeps its own toolbar, now also 52 px, above the workspace. The workspace there leaves no room for the selector or window buttons. |

### Tests

- Every page of Macus and Omacus, in all eight connection states, exposes one level 1 heading with the page's title, one group with the workspace, page and target, and one group named Appearance. The header has the same position and size each time. Access history had no heading for assistive technology before.
- Scrolling Overview and Connection to the end moves the readings and leaves the header, title, subtitle and selector in place.
- The sidebar and the page each paint one fill from the top of the window to the bottom, in both appearances with the frosted sidebar. Only the selector draws a border in the header.
- A press and move beside the title asks the platform to move the window on macOS and does not on Linux. The selector and the page do not move it, and the selector still takes the click.
- `cargo test -p workspace-ui --test layout` uses the platform text system at 960 × 640 and 800 × 540, scale factors 1 and 2 and both appearances. The title is whole, a long target, current or last known, is shortened at least 12 px before the selector, and its full value stays in Workspace and in the header's label. A target of ordinary length is not shortened. Rendered pixels show that the long target ends in an ellipsis and that nothing else is drawn beside the text or at the header's edges.

Each of these fails a test: a missing ellipsis; text that runs under the selector; a border or fill on the header or the title bar; a height that depends on the connection; a header that scrolls; a missing or second page heading; a label without the target; an unnamed selector; buttons at their old position; sidebar content under the buttons; and a strip above the content. The changes were reverted.

### Frames

The headless example wrote its 108 frames. A sample covering every state, page, size and appearance was viewed, with matching frames from `8e5a253` for Interrupted and Access history. The Access history table starts 72 px higher and shows 13 rows at 960 × 640 instead of 11. The Overview readings start 52 px higher when the explanation wraps beside the badge. With ordinary names all of Overview fits at 960, and the first Inspect card shows in full at 800. The title, subtitle and selector did not touch in any frame viewed. The design review's Status and Gallery pages were also rendered once at both sizes in both appearances, with **SAMPLE DATA** visible. The example now draws that label above the local device, because on Linux the product name takes its old place.

Locked offline build, formatting, Clippy with warnings denied, workspace tests, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed.

### In a window on Apple Silicon

Checked at `4018102` on macOS 27.2.1 with real pointer input. A temporary program opened the shared workspace window with sample data, through the same launcher as the product. It is not in the repository. The window's frame was read from macOS every 50 ms.

| Action | Result |
| --- | --- |
| Drag the empty part of the header | The window followed the pointer. |
| Drag an empty part of the page | The window stayed where it was. |
| Double-click the header, with the system setting at its default | The window filled the screen. A second double-click restored the same frame. |
| Enter full screen with the green button | The header moved to the top edge and the buttons hid. At the top of the screen, macOS showed its own bar with the buttons over the header, and hid it again when the pointer left. |
| Leave full screen | The window returned to the same frame. |
| Button position | Over the sidebar, centered in the 52 px header. The position was the same after a drag, with the window filling the screen, and after full screen. |

This was one Dark appearance on one display. The product itself was not opened.

Not covered here: rounded corners from a Linux compositor; [x86-64 Linux](#x86-64-linux-results) test pixels; [square corners and Orca](#native-wayland-and-orca-52), which are recorded separately; speech and reading order in VoiceOver; and installed products.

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

## Open page and keyboard focus (3.2)

Apple Silicon results are from `b6e72d7` on macOS 27.2.1. These are headless rendering and fixture results.

The open page has the `nav-selected` fill, `ink` at 8% in Light and 11% in Dark, and a semibold `ink` label. Its bar and `selected` fill are gone. A page under the pointer gets half that strength, and the open page keeps its full fill there. `nav-selected` joins the view palette as a translucent role. A supplied palette whose label or ring is too weak on it is rejected as a whole. Access history keeps the `selected` fill and bar on its selected row. The open page is still exposed as toggled.

Kit's ring is off on sidebar pages. A solid 2 px ring in `focus` is drawn inside the row instead, for keyboard focus only, as Kit does.

### Contrast

The lowest calculated ratio over opaque black and white backdrops, for both sRGB and linear blending of the glass. Labels need 4.5:1 and the ring needs 3:1.

| Sidebar | Page | Light label | Light ring | Dark label | Dark ring |
| --- | --- | --- | --- | --- | --- |
| Solid | open | 13.74 | 5.12 | 11.37 | 6.56 |
| Solid | under the pointer | 6.05 | 5.52 | 6.99 | 7.77 |
| Solid | other | 6.55 | 5.98 | 8.08 | 8.98 |
| Frosted | open | 8.22 | 3.06 | 5.32 | 3.07 |
| Frosted | under the pointer | 8.88 | 3.31 | 5.55 | 3.20 |
| Frosted | other | 9.57 | 3.56 | 5.67 | 3.27 |

The Dark frosted figures come from linear blending. With sRGB blending, which the design uses, the open page's label is 8.08:1.

The ring was also measured in rendered frames at scale 2. The lowest ratio against the colors on either side of it, with all four edges and corners complete:

| Sidebar | Page | Light | Dark |
| --- | --- | --- | --- |
| Solid | open | 5.12 | 6.56 |
| Solid | other | 5.98 | 8.98 |
| Frosted over black | open | 3.09 | 6.86 |
| Frosted over black | other | 3.56 | 9.28 |
| Frosted over white | open | 5.22 | 4.67 |
| Frosted over white | other | 6.14 | 6.46 |

The frosted frames draw the sidebar's tint over an opaque backdrop in GPUI. No native blur is involved.

### Focusable controls

Every control that Tab reaches in the workspace and in the design review, before and after the change:

| Control | Before | Now |
| --- | --- | --- |
| Sidebar pages | Half-opaque band only, clipped at both sides | Own ring |
| System, Light, Dark | The selected option had no solid border, and the edge two options share was incomplete | Own ring around the option |
| Requests table | Solid 1 px border, with the band clipped away by its container | Own ring |
| View connection, View history, Check installation | Complete solid border and band | Unchanged |
| Filter requests | The same, also after a click, as for any text field | Unchanged |
| Design review buttons | Complete when not selected. A selected button had no solid border | The solid border stays when selected |

The filter's clear button and the disabled gallery button are not Tab stops. In the workspace the lowest ratio is 5.12:1 in Light and 6.26:1 in Dark. The design review test requires 3:1.

For controls that keep Kit's ring, these ratios compare the solid border with the control and with the color beyond the band. The border against the band itself is 2.6:1 to 3:1 by calculation. The design accepts these controls because of their solid border.

### Tests

`cargo test -p workspace-ui --test focus` opens each page with a click, checks its fill, weight and open state, then walks both pages with Tab and measures every ring. A semibold label inks 23% to 25% more pixels than the same label at normal weight. Unit tests cover the token, supplied palettes, the frosted sidebar, clicks without a ring and the exposed state. `cargo test -p design-review` walks the review's own buttons. A machine without a GPU adapter prints that it skips the pixels.

Nineteen deliberate faults were tried and reverted, among them Kit's ring, a ring after a click, a ring outside the row, normal weight, the old fill, the old bar and a wrong token. Eighteen failed a test. The other, a label check that used the wrong fill for supplied palettes, led to a new test that catches it.

Locked build, formatting, Clippy, workspace tests, isolation and both script tests passed on Apple Silicon.

Not covered here: [x86-64 Linux](#x86-64-linux-results) pixels, native blur on a real backdrop, scale factor 1, and VoiceOver or Orca speech.

## x86-64 Linux results

CI ran these on Ubuntu 24.04 with neither bundled font installed. Each run also passed the clean offline build, formatting, Clippy with warnings denied, workspace tests, isolation, both script tests and candidate verification.

| Task | Run | Result |
| --- | --- | --- |
| 1.3 | [50980989332](https://github.com/upmaru/opsmaru-desktop/actions/runs/50980989332) at `7717085` | Kit loaded the theme file, and its colors matched the palette in both modes before and after the palette was applied. The contrast, frosted sidebar, supplied palette and appearance tests passed. |
| 1.4 | [50997833309](https://github.com/upmaru/opsmaru-desktop/actions/runs/50997833309) at `1e96c61` | The layout test passed with the platform text system at both window sizes, both appearances and scale factors 1 and 2: sizes, gutter and radii, wrapped long names and stacked cards. The column test found every heading and value it laid out within its column: 7 of 7 other columns in a 1600 px window, 5 at 960 and 4 at 800, as on Apple Silicon. |
| 2.1 | [50845524086](https://github.com/upmaru/opsmaru-desktop/actions/runs/50845524086) at `60657fd` | Every icon the views name and the four extra icons loaded and drew visible pixels. The recorded digests matched. |
| 2.2 | [50997833309](https://github.com/upmaru/opsmaru-desktop/actions/runs/50997833309) at `1e96c61` | Every state in both appearances showed its label, icon, badge fill and border, and made one announcement per change. The unit test of each connection's text and icon color passed. |
| 2.3 | [51031737998](https://github.com/upmaru/opsmaru-desktop/actions/runs/51031737998) at `6b2c1f3` | The mark matched the recorded design file and was laid out at its size. For both products the accessibility tree had the product name once, as a heading, and no image. Its colors were not checked. |
| 3.1 | [51031737998](https://github.com/upmaru/opsmaru-desktop/actions/runs/51031737998) at `6b2c1f3` | Every page in every state had one heading, one label with the workspace, page and target, and one Appearance group, and the header stayed in place while a page scrolled. A drag on the header left the window to its manager. The layout test passed at both window sizes and scale factors 1 and 2. |
| 3.2 | [51031737998](https://github.com/upmaru/opsmaru-desktop/actions/runs/51031737998) at `6b2c1f3` | The contrast tests passed for every sidebar and page. Only the open page was exposed as open, only keyboard focus drew a ring, and Tab reached every expected control. The rings and label weight were not measured. |
| 3.3 | [50980973930](https://github.com/upmaru/opsmaru-desktop/actions/runs/50980973930) at `31b3d5b` | The platform text system gave the same widths as Apple Silicon at both window sizes and scale factors: a 208 px cell, 187.2 px for a gateway time in a 188 px box with and without the marker, and longer values shortened to 208 px or 190 px. |

The Linux runner has no graphics adapter, so the tests for 2.2, 2.3, 3.1 and 3.2 skipped rendered pixels. Those were checked only on Apple Silicon, including the macOS job of the same run. No Linux job rendered the scenarios as images.

The mark was redrawn after `6b2c1f3`. The same test passed with the new mark in run [51057103908](https://github.com/upmaru/opsmaru-desktop/actions/runs/51057103908) at `cc7d07f`.

These are fixture, layout and build results. They do not cover [native Wayland and Orca](#native-wayland-and-orca-52), which are recorded separately, or installed products.

## Candidate inventory (4.1)

Unless noted, results are from Apple Silicon on macOS 27.2.1, built with the standard release profile and a macOS 15.0 deployment target.

The manifest lists 14 icons, four fonts, `upmaru.json` and `mark.svg`, 20 files in all. The [candidate guide](candidates.md#embedded-design-files) names them. `file-text`, `chevron-right` and `square-terminal` are gone from the list because the workspace no longer draws them. The asset source now serves the fonts and themes by path too, from the same bytes that the text system and Kit's theme registry read.

### Executable size

| Revision | Bytes | Change |
| --- | ---: | ---: |
| `b219e8d`, before the design change | 34,615,440 | |
| `46025de`, design change with the old inventory | 35,358,480 | +743,040 |
| The commit that adds this section | 35,357,648 | −832 |

The four font files take 509,436 bytes of the growth, about 69%. The build now prints the size on both targets.

CI measured both targets before and after the inventory. Its macOS builds differ slightly in size from the local ones above.

| Revision | macOS bytes | Linux bytes |
| --- | ---: | ---: |
| `46025de`, old inventory, [run 51049843196](https://github.com/upmaru/opsmaru-desktop/actions/runs/51049843196) | 35,358,960 | 62,724,656 |
| `d46462a`, new inventory, [run 51049876092](https://github.com/upmaru/opsmaru-desktop/actions/runs/51049876092) | 35,358,128 | 62,740,696 |
| Change | −832 | +16,040 |

The first Linux attempt at `46025de` failed on a race in the Macus client tests that was later fixed. The size is from a second attempt at the same revision.

### Scope of the icon list

The list has the 12 icons that production views name and two that Kit's controls draw. Kit's `Assets` embeds 107 icons whether or not they are used, and the four extra icons bring the total in the executable to 111. The Kit controls in the workspace draw some icons themselves:

| Control | Icon |
| --- | --- |
| Notices | `info`, `triangle-alert`, which views also name |
| Clear button in the history filter | `close` |
| Installation check in progress | `loader` |

The request table draws no sort icons because no column can be sorted, and it is not shown when empty. The macOS title bar uses the system's buttons.

### Release executable

- Each of the 20 files is present byte for byte, exactly once. Changing its first, middle or last byte makes the verifier reject the executable and name the file.
- Each path is present. For `mark.svg` that proves little, because icon paths such as `icons/bookmark.svg` contain the same text. The digest covers the mark, and a unit test covers its path.
- The candidate built from the inventory commit and passed `scripts/check-candidate.py`.

### Tests

`scripts/test_candidate.py` removes, damages and renames each of the 20 files in turn, and omits one file and adds an unlisted one of each kind. Every error names the file. The builder rejects a file of each kind that differs from its committed record. Another test compares the list with the icons the production views name and with the fonts in `fonts.rs`. The two icons from Kit's controls are listed by hand, and a unit test checks that they draw visible pixels. The reviewed fixture pins were updated for the new list.

Fifteen faults in the scripts and views were tried and reverted, among them skipping the digest, path, inventory or record check, listing an old icon, leaving out an icon or a font, and a view naming an unlisted icon. Four more in the asset source left out the fonts or the theme, embedded a second copy of the theme and put a font under the wrong path. Each failed a test.

Locked build, formatting, Clippy, workspace tests, isolation, both script tests, the unchanged lock file, strict OpenSpec validation and `git diff --check` passed.

On x86-64 Linux the [CI run at `d46462a`](https://github.com/upmaru/opsmaru-desktop/actions/runs/51049876092) passed the same checks. Its candidate built with the new inventory and passed the round trip. The byte changes and the reverted faults above were tried only on Apple Silicon.

### Current Macus assembly (4.2)

Checked on Apple Silicon with Macus `f717d0d` and two real pairs: the archive that Macus pins, from desktop `1b9b48d`, and a local candidate with the new inventory. Only its checks on the archive ran. Nothing was built, signed or installed.

| Archive | Pin | Result |
| --- | --- | --- |
| Pinned | Existing | Accepted |
| New | Existing | Refused, archive digest mismatch |
| New | The new revision and hashes | Refused, missing or unexpected desktop assets |

In the last case assembly stopped before it ran any command. It created no output, and an existing app stayed as it was.

Not covered here: assembly, signatures and rollback with the new inventory. Macus has since [recorded those results](https://github.com/upmaru/macus/blob/03e2bf004cec5b073c0afdae69e5fa3247bcdc5c/Packaging/app/README.md#results-for-the-december-22-development-pair) for task 6.1.

## Client verification (5.1, 5.2, 5.3)

All three use `cc7d07f`, the merged revision with every view change in this file.

### Locked checks (5.1)

CI run [51057103908](https://github.com/upmaru/opsmaru-desktop/actions/runs/51057103908) built the merged revision from a clean checkout on both targets. The same checks also passed locally on Apple Silicon.

| Check | Apple Silicon, macOS 15 runner | x86-64 Linux, Ubuntu 24.04 |
| --- | --- | --- |
| Locked offline build, formatting, Clippy with warnings denied, isolation and both script tests | Passed | Passed |
| Workspace tests | 138 passed | 124 passed |
| Candidate build and round trip | Passed, 35,358,112 bytes | Passed, 62,740,568 bytes |

The counts come from the test harness. The six platform test programs in `workspace-ui` also passed, and they skip rendered pixels on the Linux runner. These are fixture and build results.

### Native Wayland and Orca (5.2)

Checked at `cc7d07f` on x86-64 Omarchy with Linux 7.3 and an NVIDIA GPU. The debug build used the system's Rust 1.100.1, not the pinned 1.100.0. Each run had its own Sway 1.12 session with a headless output, XWayland disabled and no shell plugin. Sway reported the window as `xdg_shell`. Orca 51.2 ran over AT-SPI 2.62.2, and Speech Dispatcher sent its audio to a silent device. The announcements below come from Orca's speech log. Nobody listened to them. Host Grotesk was not installed, so the text used the embedded files.

| Item | Result |
| --- | --- |
| Fonts | Regular, Medium and SemiBold looked distinct in names, headings and body text. Times used JetBrains Mono. By eye only. |
| Mark | The current mark was drawn beside the product name in Light and Dark, at scale factors 1 and 2. By eye only. |
| Square corners | A temporary program, not in the repository, opened the shared workspace window. In Light at scale 1 and Dark at scale 2, the corner pixels were the plain sidebar and page colors, and the pixels just outside were the backdrop. |
| Focus | Tab visited every control on Overview once, in the order Orca announced, and returned to the start. The controls viewed had a visible ring. |
| Names | Orca named the Workspace landmark, the Appearance group and each control with its role. It said which page and appearance were selected. |
| Status changes | At 800 × 540, each of the nine steps from Starting to Upgrading was announced once with its connection, health and freshness. Switching to Dark while interrupted did not repeat the warning. |
| Filter | At 960 × 640, `post` announced 5,000 requests, and Down announced requests 1 and 2. `zzz` announced no matches. Escape restored 50,000, and a second Escape returned to Overview. At 1100 × 760, the query and the second selection survived a switch to Dark. |
| History access | Orca announced catching up, saved, live, cannot verify, checking access, incompatible version and access denied. It missed history [that returned](#returning-history-was-not-announced), which is now fixed. |
| Graph and Logs | Each selected node was announced with its description. Errors only announced the change from 50,000 to 5,000 samples. |

AT-SPI logged an unknown signature for AddAccessible during the run, as in the [earlier review](design-verification.md#native-wayland-and-orca).

#### Focus moves when history access changes

With Access history open and focus on **Next scenario**, losing history access moved focus to **Access history** in the sidebar. When access returned, focus moved to the filter. At `cc7d07f` the workspace did this without checking where focus was. This behavior predates the design change. In one of two runs Orca did not say "Saved history" after focus moved to the filter.

[#36](https://github.com/upmaru/opsmaru-desktop/pull/36) has since fixed the focus moves. Its tests cover **Next scenario** and the appearance selector. Checked again with Orca at `6d73d35`, which includes the fix, in the same kind of session at 1100 × 760. In each of three runs, **Next scenario** kept focus through all ten steps, and Orca said "Saved history" when the connection was interrupted.

#### Returning history was not announced

The same three runs showed another problem. When history came back after it had been removed, Orca said nothing. This happened both times in each run: from "Cannot verify local history" to saved history, and from "Access denied" to live history. In two further runs it also missed the connection status each time Overview opened again. The workspace did send these announcements. It removed the region that held them and later added it back under the same identity, and Orca's log shows it ignoring that region as a defunct object.

The workspace now has one announcement region that stays in place on every page. A test checks that it is the same one through each history state and page change. With that change on top of `6d73d35`, in the same kind of session, Orca announced all nine changes in each of two runs. In a third run it gave the connection status both times Overview opened again. It ignored no region as defunct.

Not covered here: rounded compositor corners, which task 3.1 still needs; reading the page with Orca's own navigation commands, including the heading and the loss marker; the live desktop session; and installed products.

### Blur and accessibility settings on Apple Silicon (5.3)

Checked on macOS 27.2.1 with the offline design review and its sample data, at 960 × 640 on one display. A plain window behind it was white, then black, then striped with a red band. macOS reported each setting before the app was launched with it.

| Launch | Result |
| --- | --- |
| Both settings off | The sidebar blurred the stripes and took a tint from the red band, in Light and Dark. The rest of the window stayed solid. |
| Reduce Transparency | The sidebar was solid in both appearances, with nothing of the backdrop in it. |
| Increase Contrast, with Reduce Transparency off | The sidebar was solid in both appearances. Dividers and card borders were stronger, and secondary text used the main text color. |

The sidebar's color, read from the screen captures, agreed with the `glass` token over white and black. The ratios use the captured fills and the theme's text and icon colors.

| Appearance and backdrop | Sidebar | Text | Text on the open page | Connected icon |
| --- | --- | ---: | ---: | ---: |
| Light over white | `#f4f6f9` | 16.5:1 | 14.1:1 | 6.0:1 |
| Light over black | `#bcbec1` | 9.6:1 | 8.3:1 | 3.5:1 |
| Dark over white | `#303543` | 11.3:1 | 8.1:1 | 7.1:1 |
| Dark over black | `#141927` | 16.2:1 | 11.9:1 | 10.2:1 |

Text needs 4.5:1 and icons 3:1. Afterwards both settings were turned off again, as they were before.

In the review app the toolbar covers the top of the window, so this does not show the blur behind the window buttons.

VoiceOver was not checked, so task 5.3 stays open.
