# Tasks

Implementation starts after the owner approves this plan and answers the [choices](proposal.md#owners-choices). Sections 2, 3 and 4 are one pull request each, in this order. They do not wait for 1.1: on 25 December 2026 the owner decided to build them while its six checks by a person are still open. A fault that those checks find is fixed in the component.

## 1. Prototype and limits

- [ ] 1.1 On a branch that is not merged, build `alacritty_terminal` with the pinned GPUI Kit and Rust 1.100.0 and draw a scripted session. Verify the list below on macOS, and building and tests on Linux. Record the added packages with their licenses, the size of the executable before and after, and the answers in `docs/macus.md`. If a point fails, fix it in the component. If the engine is the cause, update decision 2.
  - Typing, Tab, Escape, Control keys and key repeat reach the view before Kit's own shortcuts, and Control-Tab leaves it.
  - A Japanese input method and dead keys compose at the cursor.
  - VoiceOver reads the visible lines and the cursor's place.
  - 100 MB of output keeps UI updates under 16 ms, and memory stops growing.
  - A cell with endless zero-width characters stays limited, by a fixed release or by a limit before the engine.
  - Clipboard access is off, and no other event of the engine needs an answer that a program can choose.

  The prototype is built and [its results](../../../docs/macus.md#terminal-prototype) are recorded. They were measured with `alacritty_terminal`, and section 9 shows again what depends on the engine. The task stays open until the six [checks that need a person](../../../docs/macus.md#checks-that-need-a-person): typing in the active window, a real Japanese input method, dead keys and listening to VoiceOver, are done.
- [ ] 1.2 In the Macus repository and with the owner's OK, raise the lifetime of a native connection as [described](design.md#macus) and add the fixture for a connection that carries only pings. Verify both there. The other sections do not wait for this, but the Macus pin in 8.1 does.

## 2. Terminal component

What was checked is [recorded](../../../docs/macus.md#terminal-component), with `alacritty_terminal`. Section 9 repeats the parts of 2.1, 2.4 and 2.5 that depend on the engine.

- [x] 2.1 Add `crates/terminal` with the engine, pinned to an exact version, its guard and the view as in decision 2. Test colors, wrapping, resizing with text, the alternate screen, wide and combining characters, scrollback at its limit and a view that stays in place while output arrives. Test at 960 × 640 and 800 × 540 in both themes, and measure the contrast of the 16 colors. Verify that a screen full of characters never drawn before keeps each update under 16 ms.
- [x] 2.2 Add keyboard, selection, copy and the wheel as in decision 12. Test every row of its table, Kit's competing shortcuts, a composed and a cancelled input method text, and that nothing typed with Command is ever input.
- [x] 2.3 Add paste as in decision 10. Test control characters, the end sequence of a bracketed paste, line break forms, the question, the limit and a paste refused as a whole.
- [x] 2.4 Test every row of decision 10 with written sequences. Run random bytes and unfinished, nested and very long sequences through the engine. Verify that nothing panics, memory stays limited, and every answer has its fixed form with no text from the output. Only the numbers named in decision 10 may vary.
- [x] 2.5 Hold content in types without readable debug output. Verify with marker text, in input and output, that no debug output, error, announcement, standard output or file contains it.
- [x] 2.6 Show an invented session in design review, with states for ready, opening, open, paused, unavailable and each kind of end. Verify that typed text goes nowhere.

## 3. Connection

What was checked is [recorded](../../../docs/macus.md#shell-connection).

- [x] 3.1 Add the request, its answer and the two connections to `crates/macus`, with fixtures written from the pinned Macus, gateway and Incus sources. Test against a local TLS server: the exact request, names that need encoding, answers with a length and in chunks, oversized and malformed answers, each status from 400 to 503, a wrong certificate, a lost answer and one connection that never opens. Verify that at most one request is sent for each click and that the bearer credential is never sent.
- [x] 3.2 Add input, size and output as in decision 5. Test binary input, resizing during a burst, the size sent as text, a reader that stops, a full input queue, an oversized message and Control-C while output is held back.
- [x] 3.3 Add the end as in decision 6. Test every row, `exit` with 125, 126, 127 and 129 in a running instance, a stop that the list reports before, within and after the 5 seconds, a pause that is not taken for a stop, output that arrives with the end, `control` closing first, a missing status, and both close texts of the gateway. Verify that nothing connects or sends after the end.
- [x] 3.4 Follow the instance as in decision 8. Test stopping, restarting with and without a Stopped state in the list, pausing, resuming, deletion, replacement by the same name, a removed certificate, a server restart, another installation, and a lost `/live` connection that leaves the shell open. Verify that keys typed while paused are never sent.
- [x] 3.5 Run every message and failure of 3.1 to 3.4 with marker text and secrets. Verify that no error, debug output, standard output, standard error or file contains them.

## 4. Terminal tab

What was checked is [recorded](../../../docs/macus.md#terminal-tab).

- [x] 4.1 Add the tabs. Test them by pointer, keyboard and accessible press, that the page opens on Processes, that a shell and the instance topic both continue across tabs, and that Omacus has no tabs. Remove the sentence that nothing on the page changes the instance. Test the top row at 800 × 540 with the controls of every change for agents or for start, stop and restart whose code has merged.
- [x] 4.2 Add the user field, **Open shell**, the state line and every state in decisions 6 and 8. Test valid and invalid names, text, focus, accessible names and one announcement for each state, and that a double-click on the button opens one shell.
- [x] 4.3 Add leaving, hiding and quitting as in decision 7. Test every row with and without typed input, both answers, Escape, the menu text, and that a shell the server has already ended needs no question.
- [x] 4.4 Connect the parts in the macOS app. Update the README, workspace guide and `docs/macus.md` with how a shell opens and ends, what it can change, what Macus records, the time limit and the keys. Name the licenses a product must ship in `docs/candidates.md`.

## 5. Boundaries

- [x] 5.1 Extend the isolation check. The Linux app has no engine and no code that opens a shell, design review has the view but not the connection, and production has no invented session and no logger. Verify that the list of bundled files and the app's permissions are unchanged.
- [ ] 5.2 Review every fixture, screenshot and record for content from a real instance before each pull request. Record how each fixture was written.

## 6. Client checks, fixtures only

- [ ] 6.1 Run every check in `README.md` on Apple Silicon, x86-64 Linux and ARM64 Linux, plus the candidate checks. Record revisions, the size of both executables and the results in `docs/macus.md` as fixture evidence.
- [ ] 6.2 In a release build, print without pause for 10 minutes through the local TLS server, with 5,000 lines of scrollback. Verify that UI updates stay under 16 ms, that a typed key shows within 100 ms, that Control-C ends the output within 1 second and that memory stops growing. Record the machine and the measurements.

## 7. Packaged app and native window, without a real Macus

- [ ] 7.1 Assemble the packaged app from a verified candidate. Start it with a temporary home and an empty state directory. Verify that it opens, offers no shell, sends nothing, writes nothing and contains no sample data.
- [ ] 7.2 In the native design review on macOS, use the terminal with the keyboard alone, with VoiceOver, with an input method and with a non-US keyboard layout. Check copy, paste, scrolling, both themes, both window sizes, and hiding and showing the window. Record the OS and revision.

## 8. Isolated Macus, only with the owner's explicit OK

Use a temporary home, an isolated state directory and instances the test creates. Never use the owner's installation. Record states, counts and timings, never terminal content from another instance.

- [ ] 8.1 Pair the packaged app with a Macus that has the change from 1.2. Open a shell as root and as another user in a container with BusyBox, one with systemd and a VM. Run an editor, a process monitor and `tmux`, resize them, and use Control-C.
- [ ] 8.2 Open a shell in an image without `sh`, an image without `su`, a VM without the agent, and a stopped and a paused instance. Compare each state with decision 6 and 8.
- [ ] 8.3 Leave a shell quiet for 10 minutes and keep one open for over an hour. Let the Mac sleep and wake with a shell open. Record what ended it, if anything.
- [ ] 8.4 With a marked program running, go back, hide the window, quit from the menu, quit from the Dock and kill the app. Record whether the program and the connections ended, and how soon. Repeat with `tmux`.
- [ ] 8.5 With a shell open, stop, restart, pause and delete the instance, replace it with one of the same name, remove the certificate, restart the server and upgrade the runtime. Compare each result with decision 8.
- [ ] 8.6 Type and print a marker. Search the app's output, the server's log, the access log and the state directory for it and for the secrets. Check that the access log names the instance and the app's certificate. Report any match in Macus as a separate issue.
- [ ] 8.7 Repeat 7.2 in the packaged app with a real shell. Record the hardware, OS, both revisions and redacted results apart from sections 6 and 7.

## 9. The engine, before sections 6 to 8

This switches the merged component to `libghostty-vt` as in [decision 2](design.md#2-the-terminal-engine). 9.2 to 9.4 are one pull request, 9.5 to 9.9 another. [The engine document](engine.md) has the versions, digests, options and the change to each test.

- [x] 9.1 Get the owner's OK for [the downloads](engine.md#downloads). Nothing is fetched before that. The owner approved exactly these files on 26 December 2026.
- [ ] 9.2 Add the script that fetches and builds the library. Test it with small invented files: a wrong digest, a wrong size, a cut file and an archive with a path outside its directory are refused before anything is unpacked, and building never uses the network. Check the signatures of the real files once and record it.
- [ ] 9.3 Add `crates/ghostty-vt`. Compare the size and offsets of every declared type with the library's own list. Verify that its build script downloads nothing, runs no compiler, and stops with a clear text when the library is missing or has another digest.
- [ ] 9.4 Build the library in the three native CI jobs, on Apple Silicon, x86-64 Linux and ARM64 Linux, and add the crate to the isolation check. Record the build time, the size of the library and the libraries it needs on each platform.
- [ ] 9.5 Write the new guard and test it without the engine. Every sequence on the list arrives whole and in order wherever the input is cut. Every other one, and an unfinished one, does not arrive. Test each question that the engine would answer by itself.
- [ ] 9.6 Switch `engine.rs`, `guard.rs` and `colors.rs`. Keep the names and types that other crates use. Verify that the view, keyboard, paste, connection and design review need no change, that `paste.rs` and its tests are unchanged, and that every test passes with only the changes listed in the engine document. In the same pull request, replace the license texts, their list in `docs/candidates.md` and the engine in the isolation check. Verify that the Linux app links neither `crates/ghostty-vt` nor its library.
- [ ] 9.7 Show the limits again: a full scrollback, plain and at its worst, endless zero-width characters, and unfinished and very long sequences. Count the engine's memory too, which Rust's allocator does not see.
- [ ] 9.8 Show the safety again: the clipboard, titles, links, notifications, every fixed answer, random bytes over a longer time, resizing during output, and no content in output, errors or files.
- [ ] 9.9 Repeat the speed test with 100 MB and 1,000 MB on the Mac that measured the prototype. Verify that UI updates stay under 16 ms and memory stops growing, with the safety checks on. Measure without them too, and ask the owner only if the checked build misses the limits.
- [ ] 9.10 Record the results, the size of the app, the removed packages and the linked parts with their licenses in `docs/macus.md`. Verify that the list in `docs/candidates.md` names every text for the engine that is linked.
