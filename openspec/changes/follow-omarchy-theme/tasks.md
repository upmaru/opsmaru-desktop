# Tasks

Implementation starts after the owner approves this plan and the choice of status colors.

## 1. Palette

- [x] 1.1 Build a palette from a background, text color, accent and mode in `crates/workspace-ui`. Test each mix, both modes and a missing mode, with invented colors.
- [x] 1.2 Adjust and check it. Test palettes that pass, need each adjustment, miss 7:1 by a little and cannot be repaired. Verify that a rejected palette leaves no color behind and that status colors keep their hue.
- [x] 1.3 Extend the supplied palette to every GPUI Kit color the workspace draws, including hover. Test that none keeps a built-in value and that returning to a built-in theme restores all of them.

Evidence: the tests from `a_desktop_theme_gives_every_surface_and_no_status` on in [`theme_tests.rs`](../../../crates/workspace-ui/src/theme_tests.rs), with invented colors. With the three colors and the mode of the 24 themes that the design names, the mapping gives the same results as its table: Rose Pine is refused, and no status color moves.

The design left these points open.

- A primary button under the pointer is `foreground` at 90%, close to `action-hover` in the built-in themes.
- A status color moves at most halfway to the text color and stays within 20 degrees of its hue. If that is not enough, the built-in theme is used.
- On hovered and selected rows a status needs 3:1, because rows show it only as an icon. A view that writes status text on a row has to raise this to 4.5:1.
- The border of a selected button is not checked against the button's own fill. The built-in themes do not reach 3:1 there either.

## 2. Reader

- [x] 2.1 Read the theme file in the Linux part of `crates/desktop`. Test quoted, bare and commented values, wrong, repeated and missing keys, older names, binary and oversized files. Verify that logs contain no path or content.
- [x] 2.2 Watch for changes in a temporary directory. Test the delete, rename and write order of a theme change, several quick changes, a file missing for less and more than two seconds, a removed theme and no Omarchy. Verify that nothing is read on a timer while the theme stays the same.
- [x] 2.3 Connect it to System. Test Light and Dark overrides, return to System, a late portal update and a hidden window. Verify that focus, scroll position, page and connection survive, and that nothing is announced.
- [x] 2.4 Extend the isolation check so that macOS, `workspace-ui` and design review contain no reader.

Evidence for 2.1 and 2.2: [`omarchy_tests.rs`](../../../crates/desktop/src/omarchy_tests.rs), with real files and file events on Linux. For 2.3: `a_desktop_theme_keeps_page_focus_scroll_and_connection` and `only_system_follows_the_desktop_theme` in [`appearance.rs`](../../../crates/workspace-ui/src/appearance.rs).

The Linux app also ran on a headless native Wayland compositor on 25 December 2026, in a private namespace with a temporary home, invented themes and a stand-in for the Omacus service. A replaced theme was on screen about 0.16 seconds later, and no captured frame mixed two themes. The open page, the focus ring and the one connection to the service stayed. A missing or wrong color, faint text, a binary file, a file over 64 KiB and a removed theme each gave the built-in theme. The next valid theme was adopted without a restart. This is no evidence for a real desktop, which section 4 covers. The light or dark setting of a real portal was not part of it.

For 2.4, `scripts/check-isolation.py` passes on Linux and [on macOS in CI](https://github.com/upmaru/opsmaru-desktop/actions/runs/51803460588/job/160151806284), at `d1df8d68`.

## 3. Review build

- [ ] 3.1 Add invented desktop palettes to the design review: dark, light, low contrast, gray only and rejected. Render the workspace states with each and compare contrast and hierarchy. Verify that production contains none of them.
- [ ] 3.2 Run every check in `README.md` on both native targets and record the revision as fixture evidence. Verify that macOS frames are unchanged.
- [ ] 3.3 Update the workspace guide with what System means on Omarchy and when the built-in theme appears.

## 4. Live desktop

Ask the owner first, because these change the theme of a real desktop. Restore it afterwards.

- [ ] 4.1 On x86-64 Omarchy, switch through every installed stock theme with the app open. Record the Omarchy version, which themes were adjusted or rejected and the time each switch took.
- [ ] 4.2 Look at Catppuccin Latte, Everforest, Rose Pine, White and Hackerman with the owner. Record whether secondary text and statuses are easy to tell apart.
- [ ] 4.3 Check focus, one switch during keyboard use and silence in Orca. Record the results separately from sections 3 and 4.1.
