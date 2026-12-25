# Follow the Omarchy theme

## Why

Omarchy gives every app the colors of one theme, and people switch it often. Omacus follows only whether the theme is light or dark, so its window stands out on a desktop where the terminal, bar and editor match.

## What Changes

- On Omarchy, take the background, text and accent of the workspace from the current desktop theme while the appearance choice is **System**. **Light** and **Dark** keep the built-in Upmaru themes.
- Keep Upmaru's colors for ready, working, stale and failed. Several themes give those names another color, so a warning could look healthy.
- Follow a theme change within a second, without moving focus or reconnecting.
- Check the contrast of every color pair first. Adjust the colors that can be adjusted. Use the built-in theme as a whole when the theme is too faint, incomplete or missing.

## Capabilities

### New Capabilities

- `omarchy-theme` covers which colors come from the desktop, how they are read, checked and followed, and when the built-in theme is used.

### Modified Capabilities

- `upmaru-design` allows a checked desktop theme in place of the built-in themes on Omarchy.

## Impact

The first usable result is the design review with invented desktop palettes. The Linux app then reads the real theme.

The color mapping goes in `crates/workspace-ui`. Reading and watching the file belongs to the Linux part of `crates/desktop`, which gets the `notify` crate that Macus already uses. macOS and the design review do not read the file. Omarchy itself is not changed, and no plugin, hook or command is needed.

This is separate from the [Now screen](../add-omacus-now-screen/proposal.md) because it reads a file from another project, changes the colors of every page and needs its own checks on real themes. Neither change needs the other. The Linux adapter also edits `crates/desktop`, so start this after it merges.

Fonts, text size, window corners, wallpaper, blur and other Linux desktops are not included.
