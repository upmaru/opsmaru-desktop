# Adopt the Upmaru design system

## Why

The Upmaru website already uses the colors, type and logo from [upmaru/design](https://github.com/upmaru/design). The desktop has its own palette, system fonts and a letter in place of a logo, so Macus and Omacus look unrelated to the product they belong to. Three stacked headers above every page also make the window feel less at home on the system it runs on. Two existing defects also make the workspace harder to use. The focus ring on a sidebar page is too faint in Light, and Access history cuts off the end of every request time, or most of it beside a loss marker.

## What Changes

- Use the Upmaru Light and Upmaru Dark themes, Host Grotesk, JetBrains Mono and the flat mark from `upmaru/design` v0.5.0. Copy the files into this repository so builds stay offline and a design change arrives only with a reviewed update.
- Replace the title strip, context line and page title with one header on the content, without a fill or a line. Keep the full-height sidebar, frosted on macOS, with this device and its connection at the bottom. The system keeps drawing the window corners and buttons.
- Give each color one meaning. Cyan is work in progress, green is healthy, amber is stale, red is failed, denied or offline. **Offline** changes from amber to red. **Connection lost** stays amber because it still shows last known facts.
- Use the shared icon for each thing, including this device, history and stale data.
- Mark the open page with a soft gray fill and semibold text instead of a blue bar, and draw a solid focus ring on sidebar pages. Show the full request time in Access history, with or without a loss marker.
- Add the new icons, fonts, themes and mark to the candidate inventory that Macus checks.

The first usable result is the existing workspace in the new themes and fonts, in both appearances and on both platforms. The header follows in its own step.

## Capabilities

### New Capabilities

- `upmaru-design` covers the pinned design files, themes, window layout, type, status colors, product mark, focus ring and request times.

### Modified Capabilities

None. No spec has been archived yet. This change replaces the starting colors, sizes and system fonts in the [desktop design system design](../add-desktop-design-system/design.md), and the sizes, title strip and separate context line in the [Overview design](../align-workspace-overview/design.md). Their requirements still apply.

## Impact

Most of the work is in `workspace-ui`. Production and design review share it, so both change together. `scripts/candidate.py` gets a new resource list. Macus pins that list exactly in `Packaging/app/assemble.py`, so it needs a matching change when it takes the new desktop. Its current pin keeps working until then.

[Check the Macus installation](../check-macus-installation/proposal.md) also adds to the Macus window and has not been built. Whichever lands second adapts to the other.

App icons and bundle metadata stay with Macus and Omacus. Following the Omarchy theme, the glass orb, a menu bar mark and any orchid approval state are separate changes. So are new destinations, a settings window, sheets and floating panels, because they need data or contracts the products do not supply yet. No protocol, stored preference or service behavior changes.
