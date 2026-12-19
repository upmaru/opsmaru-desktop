# Adopt the Upmaru design system

## Why

The Upmaru website already uses the colors, type and logo from [upmaru/design](https://github.com/upmaru/design). The desktop has its own palette, system fonts and a letter in place of a logo, so Macus and Omacus look unrelated to the product they belong to. Two existing defects also make the workspace harder to use. The focus ring on a sidebar page is too faint in Light, and Access history cuts off the end of every request time, or most of it beside a loss marker.

## What Changes

- Use the Upmaru Light and Upmaru Dark themes, Host Grotesk, JetBrains Mono and the flat mark from `upmaru/design` v0.1.1. Copy the files into this repository so builds stay offline and a design change arrives only with a reviewed update.
- Give each color one meaning. Cyan is work in progress, green is healthy, amber is stale, red is failed, denied or offline. **Offline** changes from amber to red. **Connection lost** stays amber because it still shows last known facts.
- Use the shared icon for each thing, including this device, history and stale data.
- Draw a solid focus ring on sidebar pages. Show the full request time in Access history, with or without a loss marker.
- Add the new icons, fonts, themes and mark to the candidate inventory that Macus checks.

The first usable result is the existing workspace in the new themes and fonts, in both appearances and on both platforms.

## Capabilities

### New Capabilities

- `upmaru-design` covers the pinned design files, themes, type, status colors, product mark, focus ring and request times.

### Modified Capabilities

None. No spec has been archived yet. This change replaces the starting colors, sizes and system fonts in the [desktop design system design](../add-desktop-design-system/design.md) and the sizes in the [Overview design](../align-workspace-overview/design.md). Their requirements still apply.

## Impact

Most of the work is in `workspace-ui`. Production and design review share it, so both change together. `scripts/candidate.py` gets a new resource list. Macus pins that list exactly in `Packaging/app/assemble.py`, so it needs a matching change when it takes the new desktop. Its current pin keeps working until then.

[Check the Macus installation](../check-macus-installation/proposal.md) also adds to the Macus window and has not been built. Whichever lands second adapts to the other.

App icons and bundle metadata stay with Macus and Omacus. Following the Omarchy theme, the glass orb, a menu bar mark and any orchid approval state are separate changes. No protocol, stored preference or service behavior changes.
