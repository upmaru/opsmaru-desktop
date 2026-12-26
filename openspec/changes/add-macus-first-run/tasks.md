# Tasks

This change covers tasks 4.1 to 4.3 of `add-first-run-onboarding` in Macus. Sections 1, 2 and 3 are one pull request each. Connect and Ready follow in their own tasks after agent tokens exist in Macus. Sections 4, 5 and 6 are recorded apart from each other.

## 1. Contract

- [x] 1.1 Add the plain types for the stages, the plan and a run to `crates/observation`. Test the times of a step, the order of steps, and that unknown stages do not appear.
- [x] 1.2 Decode the start plan. Use the examples recorded by Macus for a fresh Mac, a cached download and an existing runtime. Test another version, another state, missing and repeated fields, contradictions and additional fields.
- [x] 1.3 Decode the progress file. Use the recorded examples for running, ready, cached, failed and interrupted runs. Test a half-written last line, unknown lines and stages, a missing or newer header, a failure without a failed stage, an oversized file, and a message with control characters.

## 2. Setup run

- [x] 2.1 Decide from files what to show. Test every row of design decision 2 with temporary folders, links, wrong modes and a selection that is not the default state. Verify that nothing is written and no program runs.
- [x] 2.2 Follow a run. Test a live process, a gone one, one with the same ID that started at another time, a result that is written between the two reads, a file that is replaced by a new run, and that the thread ends with its reader.
- [x] 2.3 Start the detached run with a recording program. Verify the exact arguments and environment, its own session, no input, the log, the modes of the created files, refusal of links and foreign folders, that it survives the end of the process that started it, and that a second start is refused. Verify each failure before a progress file exists, and that a run of another process is followed.
- [x] 2.4 Remove the attached setup requests with their decoder. Verify that no other request changed.
- [x] 2.5 Add diagnostics. Put markers for a token, a password and the home folder in the status and the log, and verify that none is copied. Test the limit of 200 lines and a failed status request.
- [x] 2.6 Extend the isolation check. Verify that the Linux app, design review and the shared crates contain no part of the setup code, and that no code names the private sockets.

## 3. Screens

- [ ] 3.1 Add Welcome, the checks after Get Started and the review. Test every answer in design decision 4, that opening the window asks for nothing, that a refused location offers no button, a double press, an answer that arrives late, and an endpoint that appears meanwhile.
- [ ] 3.2 Add Set Up and the progress view. Test that each press repeats the checks, that changed figures ask again, each state of a step, the download, the phases of the first boot, and that the bar never moves back and the time left never reaches zero while a step runs.
- [ ] 3.3 Add failure, interruption, Try Again, Copy Diagnostics and the end. Test that nothing starts without a press, what is said about the download, Continue with and without an endpoint, and leaving when the app is connected and the runtime is ready.
- [ ] 3.4 Test names and roles for assistive technology, tab order, focus after each change and the announcements.
- [ ] 3.5 Add review scenarios with invented data for every screen. Check them at 960 × 640 and 800 × 540 in both themes.
- [ ] 3.6 Update the README and the guides for the helper and Macus.

## 4. Client checks, fixtures only

- [ ] 4.1 Run every check in `README.md` on Apple Silicon and both Linux targets, plus the candidate checks. Record revisions and results in `docs/macus-helper.md` as fixture evidence.

## 5. Packaged app, without changing an installation

- [ ] 5.1 Assemble the app from a verified candidate and a Macus helper that has these commands. Verify that it opens and runs nothing by itself, and that Get Started shows the plan of that helper. Record the exact pair.
- [ ] 5.2 In the native design review on macOS, go through every screen with VoiceOver and with the keyboard alone. Record the OS and revision.

## 6. Isolated Mac, only with the owner's explicit OK

- [ ] 6.1 Set up Macus on a Mac or account without it. Quit the app during the download and open it again, then quit it during the first boot. Record the duration of each step and use it for the weights.
- [ ] 6.2 Interrupt the network during the download, restart the Mac during setup, and start setup from a terminal at the same time. Verify what the app shows and that Try Again finishes.
- [ ] 6.3 Open the app on a Mac where Homebrew's Macus is set up. Verify that nothing changes.
