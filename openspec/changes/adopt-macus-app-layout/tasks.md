# Tasks

The frame, the artwork (1.3) and the canvas of the map (first half of 5.1) are built while this plan is reviewed. The other tracks start after the owner approves it. A task is ticked when its work and its checks are done.

Each numbered task is one pull request to `develop`, unless it says otherwise. Every pull request leaves a working app, passes the checks in `README.md` for macOS and Linux, and shows its pages in the review app in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540. Rendered pictures with invented data are fixture evidence only.

A task with a visible result is done only when those pictures were compared with the approved screens that the [design](design.md#matching-the-approved-design) names for it, at 1,280 × 820 first. The design gives the sizes for setup and Settings. The pull request lists every difference, small ones too, with its reason.

Section 1 comes first. Sections 2 to 5 can then be built at the same time. The [design](design.md#build-order-and-files) lists the files of each. A track changes only its files and its own section here.

## 1. Frame

- [x] 1.1 Split without a visible change. Move the workspace out of `lib.rs` into `workspace.rs`, the Omacus page from `now.rs` to `omacus.rs`, and the instance pages with their list, actions, creation and shells into one view of their own. Split the shared tests by file. Verify that rendered pages of both products are identical before and after, and that the names used by `crates/desktop` still work.
- [ ] 1.2 Split the review app into one file for each scene under `crates/design-review/src/scenes`, and `docs/overview.md` into the guides that the design names. Start after the open pull request for the Omarchy themes is merged or closed. Verify that every scene still exists by name, that production contains none of them, and that links in the documentation work.
- [x] 1.3 Add the artwork in `scene/`, on a branch of its own beside the frame: the ring, the orb, the instances and the setup scenes, shown in the review app only. Draw nine sheets with `scripts/artwork.py` from the colors and orb files of `upmaru/design`, with the orb as a PNG and a new drawing for a virtual machine. Teach `scripts/copy-design.py` the orb files. Update `design.json`, `NOTICE`, the asset guide, `scripts/candidate.py`, its tests and the candidate guide with the right number of files. Test a missing, damaged and wrongly sized picture, a picture that does not decode, all files below 4 MB, and one orb drawing below 16 ms at 1× and 2×. Record the size of the executable before and after. The times are in [the guide](../../../docs/pictures.md#checks).
- [x] 1.4 Let the adapter read what is needed instead of what page is open: the list while the window is visible, one instance while its panel or page is shown, history while History is shown. Add the attempt for **Try Again** and the one read of agent access for each launch. Test each with the recorded messages: a hidden window, another installation, removed access, a held arrow key, ten presses of **Try Again**, a failed read of access, a launch without an answer from Macus and a launch during setup. Test that a shell, a form and a confirmation end exactly as before. If the owner declines the read, leave it out and change its requirement and scenarios first.
- [x] 1.5 Add `icons.rs` with every icon the tracks need, and its entries in `icons.json` and `scripts/candidate.py`. Give Macus one state for connection and health, and add the shared parts: title bar controls, state label, notice line, fact list, small panel and details panel. Show them in the gallery. Test every combination of connection and health, the words and colors, contrast in both appearances, increased contrast, and that Omacus is unchanged.
- [x] 1.6 Add the Settings window with General, Agents and This Mac, the menus, and one appearance for both windows. Give its title area the material of the sidebar. Move the status facts, access to workloads and the installation check into it. Remove the appearance switch from the pages of Macus, also during setup, where the app follows the system. Omacus keeps it. Overview and Connection stay for now. Test one window at a time, focus, closing in every order with and without the menu bar item and with a used shell, a check that runs while Settings closes, an announcement once with both windows open, and the disabled menus during setup.
- [x] 1.7 Open the main window of Macus at 1,280 × 820, or at the largest size that fits the screen. Show the new sidebar, title bar and places on Macus, and remove Overview, Connection and Instances there. The appearance switch left with 1.6 and does not come back. Now shows its heading, notices, workloads access and lists without a picture. Project pages show the present table and instance view. Ready covers the page beside the sidebar. Map and Find start as files that say "not ready" and are not mentioned anywhere. Test every row of [Where everything goes](design.md#where-everything-goes) by keyboard and by accessible name, the size on a large, a small and a very small screen, every way to leave a used shell, 60 projects, the projects of Docker, long names, and rendered Omacus pages that are identical to those before 1.1.
- [x] 1.8 Prepare the tracks. Give each page its own view with the narrow connection to the frame that the design describes, and write that connection down in `docs/workspace/README.md`. Verify with a small sample page that a track can add a title, controls, an announcement and focus without changing a file of the frame.

## 2. Now

Needs section 1.

- [x] 2.1 Say one true thing. Finish the heading, sentence, main button and notices for every state in the design. Test each state, the time of a lost connection and its absence, that no text claims anything about work or requests, one announcement for each change, and focus when a button goes away.
- [x] 2.2 Draw the ring from the list and the agents with access, with the orb, the labels and the dots behind the picture, in the three layouts of the design. Test 0, 1, 5, 6, 17 and 10,000 instances, 0 to 3 agents, equal names in two projects, every status, an instance that starts elsewhere, names of 63 characters, both sides of each width, the smallest orb, and a missing picture.
- [x] 2.3 Finish the two lists and the small panel, also from the picture. Test by keyboard and accessible name, a deleted instance with its panel open, the edges of the window, and that no panel starts a reading.
- [x] 2.4 Write the guide for Now and compare each scene with the approved picture in both appearances. List every difference that the design does not name.

## 3. Setup

Needs section 1, except 3.1 and 3.2. They started before it, because these pages take the whole window and use neither the new sidebar nor the title bar. The appearance switch is gone from them since 1.6, and the window has its new size since 1.7.

- [x] 3.1 Give Welcome, the review and the answers instead of setup the new layout, with the material of the sidebar behind the page. Test the contrast of text on it over light and dark backdrops, the solid page with reduced transparency or increased contrast, every answer, changed figures, that nothing runs before the first press and nothing changes before **Set Up**, that every figure and step can be read without another press, and that text and buttons stay when the picture leaves.
- [x] 3.2 Give Setting up its heading, bar, five marks and **Show all steps**. Replay the recorded setups: a full run, a cached download, a slow step, a failure in each of the eight stages, an interruption and a silent start. Test the marks, the opened list after a failure, one announcement for each step, and a bar that never moves back.
- [x] 3.3 Give Connect and Ready the new layout, for the whole window in the first run and beside the sidebar later. Test every state of access and every failure, copying, the switch, opening for one agent, a shell below that gets no key, and the smallest window.
- [x] 3.4 Write the guide for setup and compare each scene with the approved picture in both appearances. List every difference that the design does not name.

## 4. Projects

Needs section 1.

- [x] 4.1 Add tiles, the list and the switch between them. Test the same order and selection in both, arrow keys after a change of width, drawing only what is visible with 10,000 instances, unknown statuses, an empty project, a list that is not current, and Docker's projects.
- [x] 4.2 Add the details panel with the live reading, the names of detected agents, **Open**, **Open terminal** and the actions with their confirmation. Test each state of the reading, a held arrow key, a deleted instance, selecting another during a confirmation, the smallest window, and that no request is sent without a confirmation.
- [x] 4.3 Give the instance page and the terminal the new title bar and look, and keep the rest. Test each fact, agent, process and hidden value, the step from the panel without joining again, Escape level by level, and a shell through every way to leave.
- [x] 4.4 Move the form for a new instance and its progress to the page of `default`. Test the form from Now, Find and the page, leaving and coming back, each result, and that other projects do not offer it.
- [x] 4.5 Write the guide for projects and compare each scene with the approved picture in both appearances. List every difference that the design does not name.

## 5. Map, Find and History

Needs section 1. If the owner does not want a map before there is network data, leave out 5.1 and 5.2.

- [x] 5.1 Draw the map with its cards, lines, legend, zoom and dragging. The canvas starts on a branch of its own beside the frame, shown in the review app only. Turn the page on after section 1. Test the layout with 0, 1, 100, 101 and 10,000 instances, 60 projects, names of 63 characters, the size at which it opens, a list that changes while it is dragged, and that no line joins an agent and an instance. Measure 500 cards while dragging in a release build on Apple Silicon.
- [x] 5.2 Finish the map for the keyboard and assistive technology, and its panel. Test the order of the cards, arrow keys at every edge, a deleted focused card, bringing a card into view, and the states without access and without an answer.
- [x] 5.3 Add Find and turn it on. Test the order of the results, letter case, other scripts, 256 characters, 10,000 instances, a chosen instance that disappears, each command when it cannot be used, focus after closing, a used shell, Command-K in the terminal, and that typing sends and reads nothing.
- [x] 5.4 Give History the filter in its title bar, day groups and the details panel. Test the 50,000 record limit, each source label, the gap marker, a day change, a changed time zone, a selected request that leaves the results, lost access during a search, and Escape step by step.
- [x] 5.5 Write the guides for the map, Find and History, and compare each scene with the approved picture in both appearances. List every difference that the design does not name.

## 6. Finish together

Needs sections 1 to 5.

- [x] 6.1 Remove views, words, icons and pictures that nothing uses. Verify the final list of files, the isolation check, and that no text or link names a page that is gone.
- [x] 6.2 Run every check in `README.md` on Apple Silicon and on both Linux targets at one revision. Record it as fixture evidence. The results are in [the guide](../../../docs/workspace/README.md#checks-at-one-revision). Both Linux targets ran in CI. The check on a real Linux desktop was not done and is still open.
- [ ] 6.3 In a review build on Apple Silicon, go through every page by keyboard and with VoiceOver, in both appearances and all three sizes, with increased contrast, reduced transparency and reduced motion. Test Settings and the main window on two screens, and an app that is in the background when a question appears. Ask the owner before the app opens on their screen or a setting of the Mac changes.
- [ ] 6.4 Measure a release build with 10,000 instances: opening each page, typing in Find, dragging the map, and processor use of an idle Now page over one minute. Record the numbers and the Mac. Left: the processor use of the whole app, idle in a window on the screen, together with 6.3. The rest is in [the guide](../../../docs/workspace/README.md#speed).
- [ ] 6.5 Let the owner compare the review build with the approved design before section 7.

## 7. Macus integration

This is product evidence and is recorded apart from section 6. It needs the merged result of section 6.

- [ ] 7.1 Take one candidate of the merged revision. In one Macus pull request, change its list of files, its pin and its notices as the [candidate guide](../../../docs/candidates.md#update-macus) says. Verify that the previous candidate fails against the new list and that the new one passes.
- [ ] 7.2 With the packaged app and an isolated Macus, check setup, connecting to workloads, the list, the actions, creation, a shell, agent access, a stopped and restarted gateway and an upgrade. Verify the first read of agent access and that nothing else runs at launch. Ask the owner first, use no data of theirs and remove only what the check made.
- [ ] 7.3 Repeat the main steps on a real Mac as Macus defines its hardware check. Record the revisions, macOS version and redacted results. Signing, notarization and release evidence stay with Macus.
