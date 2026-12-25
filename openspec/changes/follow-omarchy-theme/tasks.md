# Tasks

Implementation starts after the owner approves this plan and the choice of status colors.

## 1. Palette

- [ ] 1.1 Build a palette from a background, text color, accent and mode in `crates/workspace-ui`. Test each mix, both modes and a missing mode, with invented colors.
- [ ] 1.2 Adjust and check it. Test palettes that pass, need each adjustment, miss 7:1 by a little and cannot be repaired. Verify that a rejected palette leaves no color behind and that status colors keep their hue.
- [ ] 1.3 Extend the supplied palette to every GPUI Kit color the workspace draws, including hover. Test that none keeps a built-in value and that returning to a built-in theme restores all of them.

## 2. Reader

- [ ] 2.1 Read the theme file in the Linux part of `crates/desktop`. Test quoted, bare and commented values, wrong, repeated and missing keys, older names, binary and oversized files. Verify that logs contain no path or content.
- [ ] 2.2 Watch for changes in a temporary directory. Test the delete, rename and write order of a theme change, several quick changes, a file missing for less and more than two seconds, a removed theme and no Omarchy. Verify that nothing is read on a timer while the theme stays the same.
- [ ] 2.3 Connect it to System. Test Light and Dark overrides, return to System, a late portal update and a hidden window. Verify that focus, scroll position, page and connection survive, and that nothing is announced.
- [ ] 2.4 Extend the isolation check so that macOS, `workspace-ui` and design review contain no reader.

## 3. Review build

- [ ] 3.1 Add invented desktop palettes to the design review: dark, light, low contrast, gray only and rejected. Render the workspace states with each and compare contrast and hierarchy. Verify that production contains none of them.
- [ ] 3.2 Run every check in `README.md` on both native targets and record the revision as fixture evidence. Verify that macOS frames are unchanged.
- [ ] 3.3 Update the workspace guide with what System means on Omarchy and when the built-in theme appears.

## 4. Live desktop

Ask the owner first, because these change the theme of a real desktop. Restore it afterwards.

- [ ] 4.1 On x86-64 Omarchy, switch through every installed stock theme with the app open. Record the Omarchy version, which themes were adjusted or rejected and the time each switch took.
- [ ] 4.2 Look at Catppuccin Latte, Everforest, Rose Pine, White and Hackerman with the owner. Record whether secondary text and statuses are easy to tell apart.
- [ ] 4.3 Check focus, one switch during keyboard use and silence in Orca. Record the results separately from sections 3 and 4.1.
