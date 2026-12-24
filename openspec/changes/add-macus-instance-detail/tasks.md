# Tasks

Implementation starts after the owner approves this plan. Section 1 is one pull request, sections 2 and 3 another.

## 1. Live reading

- [ ] 1.1 Add the `instance` topic for one project and name to the channel machine, with fixtures written from the server source at a pinned Macus revision. Test each join reply, `snapshot`, every reason in the design, an unknown reason, `watch_limit`, `invalid_topic`, a server without the topic, wrong versions, missing fields, names the server refuses, a project name containing `:`, and late replies after leaving or opening another instance.
- [ ] 1.2 Add the product-neutral reading, process tree and states to `crates/observation`. Test missing parents, a parent loop, a repeated PID, a PID reused with another start time, deep nesting, missing figures, more than 4,096 processes, a command line at 4 KiB and unsafe characters. Test every state, including that only a new snapshot makes a reading current and that time alone never makes it old.
- [ ] 1.3 Join and leave as in decision 2. Test going back, page changes, a hidden window, the menu alone, a stopped instance that starts, deletion, losing only this topic, losing the connection and removed access. Test that a new instance with the same name is not joined after a reported removal, including after a reconnect and a hidden window. Test a replacement made while the connection is down, one made while the window is hidden and one the server never reports. In each, verify that the app follows the name and that the new snapshot replaces the whole reading. In the first two, verify that no reading from before the gap is shown as current. Verify that at most one `instance` topic is joined, that nothing is requested on a timer, and that the list and Overview stay current.
- [ ] 1.4 Keep arguments and working directories in a type with no readable debug output. Run every message and failure of 1.1 to 1.3 with marker values and verify that no error, detail text, debug output, standard output or file contains them. Verify that production installs no logger, and that leaving, hiding, stopping and losing access drop the reading.

## 2. Instance view

- [ ] 2.1 Open and close the view from the list. Test **Open**, Enter, double-click, **Back to Instances**, Escape, Command-[ and the sidebar. Test the focus, accessible names and single announcement in decision 1, the return to the same row, and the return when that instance is gone. Verify that Omacus is unchanged.
- [ ] 2.2 Build the summary and process tree. Test at 960 × 640 and 800 × 540 in both themes. Test that selection, focus and scroll position hold while processes start, exit and reorder, and that row labels give the level and parent.
- [ ] 2.3 Show the selected process's details. Test a long command line, quoted arguments, no arguments and no working directory. Verify with marker values that arguments and directories appear for that process only, and in no other text or accessible label.
- [ ] 2.4 Build every state in decision 4. Test text, icon, accessible name and announcement, that old readings are marked or cleared as listed, and that no control changes an instance or process.
- [ ] 2.5 Add review scenarios with invented processes for a live container, a live VM, 4,096 processes and each other state. Update the README, workspace guide, `docs/macus.md`, icon record and candidate inventory. Say in the guide that an instance is identified by project and name, so a replacement can go unnoticed.

## 3. Boundaries

- [ ] 3.1 Extend the isolation check so that Linux and design review contain no instance subscription and production contains no invented processes. Verify that no dependency or permission was added.
- [ ] 3.2 Review every committed fixture, screenshot and record for real process data before opening each pull request. Record how each fixture was written.

## 4. Client checks, fixtures only

- [ ] 4.1 Run every check in `README.md` on Apple Silicon and x86-64 Linux, plus the candidate checks. Record revisions and results in `docs/macus.md` as fixture evidence.
- [ ] 4.2 In a release build, apply a changed snapshot of 4,096 processes with the largest accepted message every 2 seconds for 10 minutes. Verify that reading and building stay off the UI thread and take under 500 ms, that the UI update takes under 16 ms, and that memory stops growing. Record the machine and the measurements.

## 5. Packaged app and native window, without a real Macus

- [ ] 5.1 Assemble the packaged app from a verified candidate. Start it with a temporary home and an empty state directory. Verify that it opens, offers no instance to open, leaves the state directory as it was and contains no sample data.
- [ ] 5.2 In the native design review on macOS, open an instance, read the tree and one process, and go back with VoiceOver and with the keyboard alone. Verify that live readings do not interrupt VoiceOver. Record the OS and revision.

## 6. Isolated Macus, only with the owner's explicit OK

Use a temporary home, an isolated state directory and test instances whose processes the test starts. Never use the owner's installation. Do section 5 of `add-macus-instances` first, because it connects the app. Record counts, states and timings, never a process list from another instance.

- [ ] 6.1 Open a container with BusyBox, a container with systemd and a VM. Compare processes, start time, CPU, memory and addresses with `ps` and `incus info`. Start and end a process and check that the tree follows.
- [ ] 6.2 Go back, change page, hide the window and quit. After each, check that the script inside the instance ends within 10 seconds.
- [ ] 6.3 Stop, start, freeze, rename and delete the open instance. Replace it with one of the same name while the window is visible, while it is hidden and while the server is stopped, and record what the view shows. Open one without a shell and a VM without the agent. Repeat across a server restart and an upgrade. Check each state against decision 4.
- [ ] 6.4 Measure the script's CPU use in an idle instance and in one with 1,000 processes. Search the app's output, the server log and the state directory for a marker argument, and report any match in Macus as a separate issue.
- [ ] 6.5 Repeat 5.2 in the packaged app with a live instance. Record the hardware, OS, both revisions and redacted results apart from sections 4 and 5.
