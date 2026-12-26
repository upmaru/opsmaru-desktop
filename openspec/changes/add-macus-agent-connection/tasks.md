# Tasks

This change covers task 4.4 of `add-first-run-onboarding` in Macus, without the link to the command line tool and without tokens for clients that connect to an address. Sections 1 and 2 are one pull request each. Section 2 needs the screens of `add-macus-first-run`. Sections 3 to 5 are recorded apart from each other.

## 1. Requests

- [x] 1.1 Add the plain types for an agent, its access and its tokens to `crates/observation`. Test every row of design decision 4 with tokens that work, expired, were revoked, are not in the file and are there twice, and that no token that works is left out.
- [x] 1.2 Decode the replies of `mcp client add`, `list` and `remove`. Test another agent, state, access or bridge command, scopes that are missing, repeated or more than allowed, entries of other clients, a repeated key, an older helper and server, each error code, and that no token ID or text of a reply appears in debug output.
- [x] 1.3 Send the three requests through the existing runner. With a recording program, verify the exact arguments for the default and another state, the deadlines, a request beside other work, cancellation, and refusal outside a bundle.
- [x] 1.4 Write the command for each agent. Compare the words with examples from Macus. Run a shell on paths with spaces, quotes, `$` and non-ASCII letters, and verify that it reads the same words. Verify that a control or invisible character gives no command.
- [x] 1.5 Extend the isolation check to the new requests, and describe them in `docs/macus-helper.md`.

## 2. Screens

- [x] 2.1 Add Connect. Test each state of the enrollment, that Continue needs the list, a copy that is already connected, a gateway that is not reachable, a double press, Not Now, and that every Continue of the setup flow leads here.
- [x] 2.2 Add Ready with its tabs and the switch. Test that the switch is off at first, changes one agent only and shows only what Macus reported, for each row of design decision 4.
- [x] 2.3 Add Copy, Try Again and Remove Access. Test that Copy adds an agent only when it has no access, a double press, a change of tab and leaving while a request runs, a late answer, access that was changed or removed elsewhere, each failure, and that the clipboard holds the command and nothing else.
- [x] 2.4 Bind both to the helper and the observer. Test that opening the app and showing its window run nothing, and that an app outside Applications gives no command.
- [x] 2.5 Add the menu bar. Test that Connect an Agent… opens Ready and returns to the open page, that it is disabled during setup, and that Quit asks about an open shell, also from Ready. With an unused and a used shell, test that it stays open with its output, gets no key from Ready, and that Done says what happened if the shell, the instance or the access went meanwhile.
- [x] 2.6 Test names, roles and states for assistive technology, tab order, focus after each change and the announcements.
- [x] 2.7 Add review scenarios with invented data for every state. Check them at 960 × 640 and 800 × 540 in both themes.
- [x] 2.8 Update the README and the guides.

## 3. Client checks, fixtures only

- [ ] 3.1 Run every check in `README.md` on Apple Silicon and both Linux targets, plus the candidate checks. Record revisions and results in `docs/macus-helper.md` as fixture evidence.

## 4. Packaged app, without changing an installation

- [ ] 4.1 Assemble the app from a verified candidate and a Macus helper that has these commands. With an isolated state directory, verify the three requests and the command against that helper and its server. Record the exact pair.
- [ ] 4.2 In the native design review on macOS, go through both steps with VoiceOver and with the keyboard alone. Record the OS and revision.

## 5. With agents, only with the owner's explicit OK

- [ ] 5.1 Paste the command for Claude Code and for Codex, each at a recorded version, and make the first request. Verify that a look-only agent cannot run a command, that it can after the switch without a new setup, and that its next request fails after Remove Access.
