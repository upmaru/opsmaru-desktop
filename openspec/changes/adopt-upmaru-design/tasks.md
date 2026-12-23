# Tasks

## 1. Design files, themes and fonts

- [x] 1.1 Confirm that `upmaru/design` v0.2.1 is tagged. Add the copy script, its theme, tokens and mark, the four font files, their OFL texts and the logo notice. Record the tag and font sources. Verify that a second run changes nothing, an unknown tag leaves the files alone, and both native builds succeed without network access or the design repository.
- [x] 1.2 Register the fonts before the first window. Test on Apple Silicon and x86-64 Linux, with neither font installed, that 400, 500 and 600 resolve to different faces of Host Grotesk and records are monospaced. Render sample names in Thai and Japanese and confirm they display.
- [x] 1.3 Load the Upmaru themes and replace the palette, splitting `action`, `link` and `focus`. Test that view colors match the theme file, every text and indicator pair meets its contrast threshold, invalid palettes fall back as a unit and appearance changes keep focus, filter, selection and scroll. Cover the frosted sidebar over black and white backdrops and the increased contrast colors, and check that its tint matches the `glass` token.
- [x] 1.4 Apply the type sizes, spacing and radii. Render the Overview, Connection and Access history scenarios in both appearances at 960 × 640 and 800 × 540. Compare them with `b219e8d` and check long names, stacked cards and history columns on both platforms.

Evidence for 1.1 and 1.2: [design files and fonts](../../../docs/upmaru-design.md#design-files-and-fonts-11-12).

Evidence for 1.3: [themes and palette](../../../docs/upmaru-design.md#themes-and-palette-13) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

Evidence for 1.4: [sizes, spacing and radii](../../../docs/upmaru-design.md#type-sizes-spacing-and-radii-14) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

## 2. Icons, mark and status

- [x] 2.1 Compose the extra icons with `Assets` and use the source in production, design review and the headless renderer. Test that every icon named by the views loads and draws visible pixels.
- [x] 2.2 Apply the status colors and icons. Replay all ten review scenarios in both appearances. Verify the color, icon and text of each state, unchanged wording and one announcement per change. Update the workspace guide.
- [x] 2.3 Replace the letter with the flat mark for both products. Test its colors in both appearances and that the accessibility tree contains the product name once.

Evidence for 2.1: [icon asset source](../../../docs/upmaru-design.md#icon-asset-source-21) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

Evidence for 2.2: [status colors and icons](../../../docs/upmaru-design.md#status-colors-and-icons-22) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

Evidence for 2.3: [product mark](../../../docs/upmaru-design.md#product-mark-23) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

## 3. Header, focus and Access history

- [ ] 3.1 Join the title strip, context line and page title into one header and remove the divider above the local device. Update the affected accessible-name tests without losing the local workspace, page or target. Test that one page heading is announced, the selector keeps its name, long targets shorten without overlap at 800 × 540 and the header stays in place while a page scrolls. On Apple Silicon verify dragging, double-click, full screen and the button position. On Linux verify square and rounded compositor corners.
- [x] 3.2 Mark the open page with `nav-selected` and semibold text, remove its bar, use half strength under the pointer, and draw the solid ring. Audit the remaining focusable controls in production and the gallery. Measure rendered ring pixels at 3:1 or better in both appearances and check that no edge is clipped, with the solid and frosted sidebar.
- [x] 3.3 Put the loss marker and time on one line with an accessible label and widen the Time column. Give the sample history full gateway times. Test that a 24-character time is complete with and without a marker, in the bundled font on both platforms, and that a longer time is shortened with its full accessible value. Cover dropped records, sequence gaps and both together at both window sizes. Verify unchanged search text, order, selection and bounded rendering with 50,000 rows.

Evidence so far for 3.1: [header](../../../docs/upmaru-design.md#header-31) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results). [Square corners](../../../docs/upmaru-design.md#native-wayland-and-orca-52) passed on Linux. Rounded corners are still to be checked.

Evidence for 3.2: [open page and keyboard focus](../../../docs/upmaru-design.md#open-page-and-keyboard-focus-32) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

Evidence for 3.3: [full request time](../../../docs/upmaru-design.md#full-request-time-33) and [Linux](../../../docs/upmaru-design.md#x86-64-linux-results).

## 4. Candidate inventory

- [x] 4.1 List the icons the workspace draws and the embedded fonts, themes and mark in `scripts/candidate.py`, and remove unused icons. Extend the fixtures to reject a missing, damaged or unlisted file of each kind. Build and verify a candidate on both native targets and record the executable size before and after.
- [x] 4.2 Document the new inventory, the OFL texts that products must ship and the order of the Macus update in the candidate guide. Verify that the current Macus assembly still accepts its existing pin and, given a pin with the new hashes, refuses the new inventory.

Evidence for 4.1: [candidate inventory](../../../docs/upmaru-design.md#candidate-inventory-41).

Evidence for 4.2: [candidate guide](../../../docs/candidates.md#embedded-design-files) and [current Macus assembly](../../../docs/upmaru-design.md#current-macus-assembly-42).

## 5. Client verification

- [x] 5.1 Run the documented locked build, tests, formatting, Clippy, isolation and candidate checks on both native targets. Record the revision and results as fixture evidence.
- [x] 5.2 On x86-64 Linux, open the offline review on native Wayland without XWayland. Check font weights, the mark, focus and announcements with Orca, and record the results separately.
- [ ] 5.3 On Apple Silicon, check native blur over light and dark backgrounds and launches with Reduce Transparency and with Increase Contrast. Complete VoiceOver task 4.2 of `add-desktop-design-system` on the same revision and record both.

Evidence for 5.1: [locked checks](../../../docs/upmaru-design.md#locked-checks-51).

Evidence for 5.2: [native Wayland and Orca](../../../docs/upmaru-design.md#native-wayland-and-orca-52).

Evidence so far for 5.3: [blur and accessibility settings](../../../docs/upmaru-design.md#blur-and-accessibility-settings-on-apple-silicon-53). VoiceOver is still to be checked.

## 6. Product integration

- [x] 6.1 In a separate Macus pull request, update the resource list, the desktop pin and the bundled font licenses together. Verify assembly, signature checks and rollback to the previous pin, and link the evidence here.
- [ ] 6.2 Record any installed hardware checks and distribution evidence with the product that owns them. Keep them apart from the results in section 5.

Evidence for 6.1: [upmaru/macus#109](https://github.com/upmaru/macus/pull/109), merged as `03e2bf0`, pins desktop `cc7d07f`. Macus records the [assembly, signature and rollback results](https://github.com/upmaru/macus/blob/03e2bf004cec5b073c0afdae69e5fa3247bcdc5c/Packaging/app/README.md#results-for-the-december-22-development-pair). The app was not opened or installed there, which stays with 6.2.
