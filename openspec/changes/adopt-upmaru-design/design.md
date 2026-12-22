# Design

## Context

At `b219e8d`, `crates/workspace-ui/src/theme.rs` holds a hand-written light and dark palette and copies it over about 30 GPUI Kit colors. Text uses the system fonts. The views, appearance control and frosted sidebar already take their colors from that one palette. Above each page sit a 42 px strip with the appearance selector, a context line and the page title.

We tried the v0.1.1 files in a disposable copy of that revision on Apple Silicon with sample data. The themes loaded and rendered in both appearances at 960 × 640 and 800 × 540. Of 29 `workspace-ui` and `design-review` tests, 27 passed. The other two assert values of the old palette. Linux, native blur, screen readers and a packaged app were not covered. Version 0.2.0 adds the window and glass rules, the `glass` and `radius-xl` tokens and new title bar colors. The trial did not cover those or the new header.

## Goals / Non-Goals

Make the desktop recognizably Upmaru and at home on each platform, while keeping its pages, navigation, observation and access rules. Keep platform integration in this repository and shared visual choices in `upmaru/design`. Product packaging stays with Macus and Omacus.

## Decisions

### Copy files from a version tag

Copy the files below into `crates/workspace-ui/assets/` and record the tag and source path of each beside them. Add a script that takes a tag, copies the `upmaru/design` files and changes nothing else, as the website does.

| File | Source |
| --- | --- |
| `upmaru.json`, `mark.svg`, `tokens.json` | `upmaru/design` v0.5.0. The work began with v0.2.1, and only the mark has changed since. |
| Host Grotesk 400, 500 and 600, JetBrains Mono 400 | Full TTF files from each font project, with its OFL text |

`upmaru/design` is private, so a Cargo or Git dependency would break builds for anyone outside Upmaru and in CI. This repository is public and has no license yet. Add a notice that the names and logos identify Upmaru products and are not covered by any license the project adopts.

### Let the theme file drive GPUI Kit

Register `upmaru.json`, set its two entries as the Kit light and dark themes, then change the mode. Registering alone has no effect. This replaces the copied color assignments.

Keep the small semantic palette for views, because Kit has no slot for status tints. Take its values from `tokens.json` and test that they match the theme file. The current `action` role does two jobs and must split. `action` becomes the ink fill of a primary button. `link` takes links, and `focus` takes the focus ring and the bar of a selected history row. Selected text and icons use ink.

Keep the rule that a supplied palette is accepted or rejected as a unit. A rejected palette falls back to the Upmaru theme for that mode.

| Size | Now | New |
| --- | ---: | ---: |
| Page title | 29 | 20 |
| Group heading and reading | 18 | 15 |
| Text / records / small labels | 14 / 13 / 12 | unchanged |
| Gutter | 22 | 16 |
| Gap | 12 | unchanged |
| Card / control radius | 11 / 7 | 12 / 8 |
| Sidebar row height | 34 | 32 |
| Header | 42, then a context line and a title | 52 |

The Overview breakpoint still works. Two cards need 572 px. The pane offers 704 px at 960 and 544 px at 800, so cards sit side by side and stack as before.

### Put one header on the content

Join the title strip, context line and page title into one 52 px header.

| Part | Content |
| --- | --- |
| Title | The page heading in use today, such as Runtime overview |
| Subtitle | Local workspace and the target, with **Last known** or **Unverified** as now |
| Right side | The System, Light and Dark selector, without its visible "Appearance" label |

The header uses `page`, like the content below it, with no border. It stays in place while the page scrolls. Its accessible name still gives the local workspace, page and target, and the selector keeps the name Appearance. The explanatory line and connection badge stay at the top of Overview. The subtitle can shorten a long target, because Workspace shows it in full.

On macOS keep Kit's `TitleBar` without a fill or border, so empty space still drags the window and a double-click still follows the system setting. Center the native buttons in the new height, over the sidebar. On Linux the header does not move the window, and the window manager's decorations stay as they are.

Keep this device and its connection at the bottom of the sidebar, without the divider above it. There is no status bar to remove, and none is added.

AppKit rounds the macOS window and the compositor decides on Linux, so the app draws no window radius. A custom frame was the alternative, but it would fight both.

### Keep the frosted sidebar

Keep the 78% light and 89% dark tint, now over `panel`, and take both values from the `glass` token. Labels on frosted glass must use `ink`. macOS blends the tint over the blur in sRGB, which we measured on a disposable window. Over the worst backdrop `muted` then reaches only 3.91:1 in Light, while `ink` reaches 9.57:1 in Light and 11.18:1 in Dark. On a solid sidebar, labels use `muted`. The status icon beside the connection may use its status color, which stays above 3:1 there.

GPUI blurs what is behind the window, not content inside it. Anything that floats within the window stays solid `raised` with `radius-xl` corners.

When macOS asks for increased contrast at launch, also draw `line` as `control` and `muted` as `ink`.

### Embed fonts under one family name

Register the fonts before the first window opens. Two failures are silent, so test for both.

- Some packages name each weight as a separate family, such as `Host Grotesk SemiBold`. GPUI then finds only the regular weight. The website's font files do this.
- If JetBrains Mono is missing, records fall back to a proportional font.

Use the full files so names and paths in other scripts still display, with the platform font as a fallback for anything they lack. Turn ligatures off in record values and paths.

### Compose one asset source

Kit's `Assets` embeds 107 icons. An icon outside that set draws nothing and reports no error. Embed only the extra icons we use with `icon_assets!` and fall back to `Assets`. `AllAssets` would add about 1 MB for icons we never show.

| Thing | Icon | In `Assets` |
| --- | --- | --- |
| Access history | `rotate-ccw-clock` | No |
| This Mac / this Linux device | `laptop` / `monitor` | No |
| Stale | `clock-alert` | No |
| Failed, denied, offline | `circle-x` | Yes |
| Lost records | `triangle-alert` | Yes |

Use the same source in production, design review and the headless renderer. Test that every icon the views name loads and draws at least one visible pixel.

### Give each state one color

| Connection | Color | Icon |
| --- | --- | --- |
| Connected | `ok` | `circle-check` |
| Connecting | `live` | `info` |
| Connection lost | `warn` | `clock-alert` |
| Offline, access denied, incompatible version | `danger` | `circle-x` |
| Setup required, adapter unavailable | `muted` on `panel` with a `line` border | `info` |

Connection lost still shows retained facts, so it is stale. Offline has nothing to show and the service is unreachable. Setup and adapter states are neither progress nor failure and stay neutral. Text and icon continue to carry the meaning without color. Wording, announcements and access rules do not change. Do not use `ask` in this change, because nothing here waits for an approval.

### Replace the letter with the mark

Show the flat mark beside the product name on both platforms, without a box, ring or recoloring. It is decorative. The product name stays the accessible heading. The mark has gradients, so draw it as an image. GPUI's `svg` element uses a single color.

### Mark the open page in gray

Fill the open page with `nav-selected` and set its label in semibold `ink`. Remove today's blue bar and blue label. The fill is `ink` at 8% in Light and 11% in Dark, so it works on the frosted and the solid sidebar. A page under the pointer gets half that strength. The label reaches 8.22:1 in Light and 8.08:1 in Dark over the worst backdrop.

The fill is soft, so the weight carries the state without color, and assistive technology still hears which page is open. The blue `selected` fill with a bar was the alternative. It stays in Access history, but in the sidebar it competes with the content and looks foreign on macOS.

### Draw our own ring on sidebar pages

Kit 1.0.0 draws its focus ring at a fixed 50% opacity. In Light that gives about 2.3:1, below the required 3:1. Controls with a border also get a solid border in the `focus` color and pass. Sidebar pages have no border, and the sidebar clips the sides of their ring.

Turn off Kit's ring on sidebar pages and draw a solid 2 px `focus` ring inside the row, shown only for keyboard focus as Kit does. On the open page it reaches 5.12:1 in Light and 6.56:1 in Dark on a solid sidebar, and 3.06:1 and 4.66:1 over the worst backdrop on the frosted one. A stronger fill in Light would fall below 3:1. Check every other borderless control for the same problem. A darker `ring` color was the alternative, but it would tint every input border too.

### Show the full request time

The Macus gateway writes every time in one form, UTC with milliseconds, such as `2026-11-23T10:15:02.412Z`. That is 24 characters, about 187 px in the record font. With 16 px of cell padding it already exceeds the 202 px Time column, so each time loses its end today. Beside a loss marker the time also wraps to a second line and is cut off.

Lay out the marker and the time in a row. Size the column for the marker, its gap, a 24-character time and the padding, which comes to 222 px. Use 224 px, which showed both cases in full in the trial. Reserve the marker's space in the column width only, so times without a marker keep their left edge. The table already scrolls sideways for the columns this moves.

The adapter passes the time through unchanged, so an older or unexpected record can hold a longer value. Shorten that with an ellipsis. The owner can widen the column, and assistive technology reads the whole value. Measuring 50,000 rows to fit a value the gateway never writes is not worth the cost.

Use the `triangle-alert` icon in `warn` instead of a text symbol, whose shape depends on the font. Keep the accessible cell value and search text as they are. The marker needs its own accessible label.

### Change the candidate inventory with its consumer

List every icon the workspace draws, including those in Kit's own controls, and every embedded font, theme and mark in the candidate manifest. Kit embeds the rest of its default icons too, which no view shows, so the manifest leaves them out. The verifier looks for each path and its exact bytes in the executable, so serve them all through the asset source by path. Remove icons the views no longer use.

Macus accepts only its own exact list and its own pinned hashes. An old pin keeps working with an old archive. A new archive fails until Macus updates its list and pin together, which is the intended result. Product bundles also need the OFL texts, because the archive holds only the executable.

## Risks / Trade-offs

- Font metrics can wrap or clip text that fits today. Check long names and the history columns at both sizes on both platforms.
- Full fonts make the executable larger. Record the size before and after.
- Linux resolves fonts differently from macOS. Test weights there before migrating the views.
- The title and target now share a row with the selector. Check long names at 800 × 540, and that each page shows at least as much as before.
- A future design tag can change contrast. Keep the contrast tests here, because the app blends the glass itself.

## Migration Plan

Land the design files, fonts and themes first, then icons, mark and status colors, then the header, then the ring and request times, then the candidate inventory. Each step leaves a working app and can be reverted alone. Compare the same synthetic scenarios before and after each step. Macus takes the result in a separate pull request and can return to its previous pin.

Run the open [VoiceOver check](../add-desktop-design-system/tasks.md) (4.2) on the finished result so it covers the colors and focus ring that ship.
