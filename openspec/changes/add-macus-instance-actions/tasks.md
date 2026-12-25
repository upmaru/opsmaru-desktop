# Tasks

Implementation starts after the owner approves this plan and after `allow-app-instance-actions` is merged in `upmaru/macus`. Section 1 is one pull request, sections 2 and 3 another. Sections 4, 5 and 6 are recorded apart from each other.

## 1. Requests and rules

- [x] 1.1 Add the rules of decision 1 to `crates/observation`. Test every listed status, an empty and an unknown one, both instance types, a list that is not current, and both Docker projects, with similar project names that must not match.
- [x] 1.2 Add the read of one instance and the five state requests to `crates/macus`. Use a local TLS server with synthetic replies. Verify the exact path, encoded names, project and body of each request, that `timeout` is 0 only with `force`, that the pin and certificate are used, and that the owner-local credential never appears.
- [x] 1.3 Read replies with limits. Test a body with a length, a chunked one, one that is cut, one that is too large, a redirect, wrong JSON, a missing or invalid operation ID and a slow server.
- [x] 1.4 Send each request at most once. End the connection before the first byte, after it, after the whole request and during the reply. Return every 4xx, 502, 503 and 504. Count the requests at the server and verify the meaning given in decision 3 for each.
- [x] 1.5 Compare the instance before sending. Test a new UUID, a new creation time with no UUID, a changed type, flag and status, a missing instance and a failed read. Verify that no `PUT` is sent in any of them, and that saved memory is asked for only when both reads show it.
- [x] 1.6 Follow the operation. Test success, failure, a clean stop and a clean restart that run out of time, a lost wait, 404 after the end, a wait that never ends, a hidden window, lost access, another installation and quitting. Test failures after more than 60 seconds that are not out of time: a start, the start phase of a restart, a stop that fails while cleaning up, and a changed message. Verify that they are ordinary failures, and that a lost wait never leads to a second `PUT`.
- [x] 1.7 Put marker values in the configuration, names and error text of the synthetic replies. Verify that no log, debug output, error or file contains the configuration, and that a message from Incus reaches the screen only, shortened and cleaned.

## 2. Buttons, confirmation and result

- [x] 2.1 Add the buttons and the reasons for their absence to the instance page. Test every row of decision 1, tab order, accessible names, focus when a button goes away, and that there is no shortcut or menu item.
- [x] 2.2 Add the confirmation. Test the text of each action for a container and a virtual machine, with and without a live process count, for a temporary instance and one with saved memory. Test that focus starts on **Cancel**, that Escape cancels, that Enter confirms only on the confirm button, and that a double press sends one request.
- [x] 2.3 Keep the dialog on one instance. Remove, rename, replace and change it while the dialog is open, lose the list, lose access, change the installation and hide the window. Verify that **Confirm** never becomes available again and that no request is sent.
- [x] 2.4 Show progress and results. Test each result in decisions 4 and 5, one announcement for each step, the line on the Instances page after leaving, a change from another client during an action, and that a second action is not possible.
- [x] 2.5 Add force as in decision 7. Test that it is offered only after a clean request ran out of time and a read shows the same instance running, that no other late failure in 1.6 offers it, that it needs its own confirmation, and each event that ends the offer.
- [x] 2.6 Change the texts in decision 8, the README, the workspace guide and `docs/macus.md`. The guide explains the short gap in decision 2, what an unknown result means and how the actions look in the access history.
- [x] 2.7 Add review scenarios with invented instances for each dialog, an action under way, each result and each reason for no action. Check them at 960 × 640 and 800 × 540 in both themes and with Increase Contrast.

## 3. Boundaries

- [x] 3.1 Extend the isolation check so that the Linux app and design review contain no state request. Verify that the shared crates have no Incus path in them, that no permission was added, and that the only new direct dependency is one already in the lock file.
- [x] 3.2 Verify that the live client still sends only joins, leaves and heartbeats, and that no code path outside a confirmation reaches the state request.

## 4. Client checks, fixtures only

- [ ] 4.1 Run every check in `README.md` on Apple Silicon and x86-64 Linux, plus the candidate checks. Verify that the Linux app is unchanged for its user. Record revisions and results in `docs/macus.md` as fixture evidence.

## 5. Packaged app and native window, without a real Macus

- [ ] 5.1 Assemble the packaged app from a verified candidate. Start it with a temporary home and an empty state directory. Verify that it opens, offers no action and sends no request.
- [ ] 5.2 In the native design review on macOS, do each action, cancel each dialog, and reach a failure, an unknown result and force, with VoiceOver and with the keyboard alone. Verify that VoiceOver reads the title and text of the dialog and each step once. Record the OS and revision.

## 6. Isolated Macus, only with the owner's explicit OK

Use a temporary home, an isolated state directory and test instances made for this. Never use the owner's installation. Record the hardware, OS, revisions, Incus version and redacted results apart from sections 4 and 5.

- [ ] 6.1 Start, stop and restart a container and a virtual machine. Compare the page with `incus list` and `incus operation list`. Record the time of each, and whether a virtual machine still shows Running after its stop has ended.
- [ ] 6.2 Stop and restart an instance that ignores the request to shut down. Verify the failure after 60 seconds and its exact message for a container and a virtual machine, then force. In another run let it shut down later, and record what the list shows after a stop and after a restart.
- [ ] 6.3 Freeze an instance, and record what a clean stop from the `incus` command does to it. Check the page for frozen and error, for a temporary instance and one that was started from saved memory. Verify that the app never deletes an instance or saved memory.
- [ ] 6.4 Delete an instance and create one with the same name while the dialog is open, and again with the list interrupted. Verify that the new one is not touched.
- [ ] 6.5 Stop the server and cut the connection before, during and after a request. Quit the app during an operation. Verify from the access log that there is one `PUT` for each confirmation.
- [ ] 6.6 With Docker set up, verify that the engine and a native container offer no action. Run an action from the `incus` command during one from the app and record both answers.
- [ ] 6.7 Read the rows in the access history and compare them with the design. Remove the app's access during an operation and check the page.
- [ ] 6.8 Repeat 5.2 in the packaged app with a live instance.
