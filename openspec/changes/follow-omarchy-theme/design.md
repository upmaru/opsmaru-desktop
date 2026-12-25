# Design

## Context

The app has a built-in Upmaru Light and Upmaru Dark. `workspace-ui` can already check a supplied palette and reject it as a whole, but nothing supplies one. On Linux the app reads only light or dark from the desktop portal. Omarchy sets that from its theme.

Omarchy 4.6.3 keeps the current theme in `~/.local/state/omarchy/current/theme`. Its `colors.toml` names the colors, including `mode`, `background`, `foreground` and `accent`. Omarchy's own apps read the same file. It is not a documented interface, so a later release may move it.

`omarchy-theme-set` deletes that directory, renames a new one into its place and then writes `theme.generation` beside it. It updates light or dark for the portal later, in the background.

## Goals / Non-Goals

Make Omacus look at home on any Omarchy theme while text stays readable and each status color keeps its meaning. Do not write to Omarchy, run its commands or reproduce its themes in this repository.

## What a trial on the stock themes showed

We calculated the mapping below for the 24 themes that Omarchy 4.6.3 installs. This checks numbers only. No window was drawn.

| Check | Result |
| --- | --- |
| Text on background is at least 7:1 | 23 of 24. Rose Pine has 6.7:1 and gets the built-in theme. |
| Secondary text passes without adjusting | 11 of 24. In Catppuccin Latte and Everforest it has to move about three quarters of the way to the text color. |
| Focus ring passes without adjusting | 22 of 24 |
| Upmaru status colors on the theme's surfaces | All 24 without adjusting, 5.0:1 or better |

The status colors of the themes themselves are less useful:

- White and Vantablack use grays for all of them.
- In Hackerman, `red` is green.
- In Matte Black, `green` is amber and `yellow` is red.
- In Lumon, green, yellow and red are three similar blues.

## Decisions

### Take surfaces from the theme and keep the status colors

| Token | From the Omarchy theme |
| --- | --- |
| `page` | `background` |
| `ink` | `foreground` |
| `panel`, `raised`, `hover`, `line` | `background` mixed with 4, 7, 10 and 14% `foreground` |
| `nav-selected` | `foreground` at 8% in light and 11% in dark |
| `selected` | `background` mixed with 20% `accent` |
| `muted`, `control` | `background` mixed with 70 and 45% `foreground` |
| `link`, `focus` | `accent` |
| `action`, `on-action` | `foreground` and `background` |
| `live`, `ok`, `warn`, `danger`, `ask` and their tints | Not from the theme. Upmaru Light or Dark, by the theme's mode. |

| Status colors | Result |
| --- | --- |
| **Upmaru's (recommended)** | Green, amber and red mean the same on every theme and on macOS. They pass on all 24 stock themes. They can clash a little with a theme. |
| The theme's cyan, green, yellow, red and magenta | Matches the desktop better. A healthy service would be amber on one theme and gray on another. A contrast check does not notice. |
| The theme's, if the hue is close enough | Correct, but the same state then changes style from theme to theme for reasons nobody can see. |

`upmaru/design` lists the second option as a mapping to try. If the owner accepts the first, update its guide.

The mark, icons, sizes and fonts do not change.

### Check, adjust, then fall back

1. Read `background`, `foreground` and `accent` as six-digit hex colors. Read `mode`, or take it from the brightness of the background.
2. If text on the background is below 7:1, use the built-in theme.
3. Check every pair the built-in themes are checked for: text at 4.5:1, focus, borders and icons at 3:1, on each surface it is drawn on. Include hovered, selected and open rows.
4. Move `muted`, `control`, `link`, `focus` or a status color toward the text color in small steps until its pairs pass.
5. If any pair still fails, use the built-in theme.

Never mix a rejected theme with built-in surfaces. The built-in theme follows the theme's mode if that is known, then the system's, then Light.

Views and GPUI Kit controls have to change together. A supplied palette does not reach Kit's hover colors today, so add them. The test must list every Kit color the workspace draws and fail when one keeps a built-in value by accident.

### Read one file and watch its parent

The Linux app reads `colors.toml` from the path above. It takes at most 64 KiB, uses only the four keys and ignores the rest. Values can be quoted or bare and can have a comment, as Omarchy accepts them. Colors under older names, such as `bg` or `color0`, are not looked up. Those themes get the built-in one.

Watch the `current` directory, because the theme directory is deleted on every change. Wait 100 ms after the last event, then read. While the file is missing, keep the present colors for up to two seconds. If it is still missing, use the built-in theme. If Omarchy is not installed, watch nothing and do not look again until the next start.

Take light or dark from the theme file, not from the portal, while the theme is in use. The portal follows later and would cause a flash of mixed colors.

Alternatives:

- Run `omarchy-theme-color --all`. It knows the older names, but it starts a program from a desktop app and its options are marked as hidden.
- Install a `theme-set` hook. It would change the owner's Omarchy configuration.
- Use only the portal's accent color. It has no background or text color.

Only the resulting palette enters the shared view. The file's path, text and theme name do not appear on screen or in logs. An unusable file logs one line with the reason and no content.

### Keep the choice simple

The selector stays System, Light and Dark. On Omarchy, System means the desktop theme. Someone who prefers the Upmaru look chooses Light or Dark. A fourth option was the alternative, but System already means "like my desktop". As now, the choice lasts until the app quits.

A theme change is an appearance change. It keeps the page, focus, scroll position and connection, and announces nothing. Colors switch at once, without a fade.

## Risks / Trade-offs

- **Omarchy may move the file.** The app then shows the built-in theme, as today. Record the tested Omarchy version.
- **Adjusted secondary text can be close to normal text.** On low-contrast themes, size and weight carry the hierarchy. The owner should look at a few of those themes.
- **An accent can look like a status**, such as a red accent on a link. Statuses always have an icon and a word.
- **Themes from other people contain anything.** Only three colors and a mode are used, and each is checked.

## Migration Plan

Land the mapping with invented palettes in the design review, then the reader in the Linux app. Reverting the reader returns to the built-in themes. Nothing is stored. The names and measured results of the stock themes stay in this record, and their files are not copied.

This change edits a requirement of `adopt-upmaru-design`. Archive that one first.
