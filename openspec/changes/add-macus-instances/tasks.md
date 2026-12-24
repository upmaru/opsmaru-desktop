# Tasks

Implementation starts after the owner approves this plan. Sections 1 and 2 are one pull request, section 3 another.

## 1. Live list

- [x] 1.1 Add the `instances` topic to the channel machine, with fixtures written from the server source at a pinned Macus revision. Test each join reply, `upsert` with and without `complete`, `remove`, `unavailable`, recovery, wrong versions, missing fields and late replies after leaving.
- [x] 1.2 Add the product-neutral list and its states to `crates/observation`. Test containers and VMs, equal names in two projects, the `macus-containers` project, an empty list, unknown types and statuses, unsafe characters and the 10,000-row limit.
- [x] 1.3 Join only while the page is visible, and rejoin alone after losing the topic. Test page changes, a hidden window, the menu alone, a reconnect and backoff. Verify that Overview stays current and that nothing is requested on a timer.

## 2. Instances page

- [x] 2.1 Replace fixed page numbers with named pages and add Instances for Macus only. Test keyboard navigation, focus and that Omacus is unchanged.
- [x] 2.2 Build every state in decision 6. Test text, icon, accessible names and announcements in both themes at 960 × 640 and 800 × 540. Test that selection and focus follow an instance as rows are added, removed and reordered.
- [x] 2.3 Add a review scenario for each state with synthetic instances. Update the icon record, candidate inventory and workspace guide. Verify that production has no sample data and does not show the page before section 3 is done.

## 3. Identity and enrollment

- [x] 3.1 Confirm that the [Macus task](design.md#macus-task) is merged, and pin redacted replies from that revision as helper fixtures. Add the issue and revoke requests. Test exact arguments, a non-default state, invalid input, wrong scope, fingerprint, state or output, an older helper, deadlines and cancellation. Verify that setup, removal and inspection still refuse a non-default state.
- [x] 3.2 Add the identity. Test modes, reuse, two copies starting at once, an interrupted write, links, wrong modes, a mismatched key and an expired certificate. Verify that a refused identity is not changed.
- [x] 3.3 Add the enrollment attempt against a local TLS server. Test every answer in decision 3, a wrong pin, a changed selection, a second click and a certificate that is already trusted. Verify that the request is sent at most once, carries no bearer credential, and that an unredeemed token is revoked and its file deleted. Search logs, errors and presentation data for the token and key.
- [x] 3.4 Present the certificate on `/live` and handle removal. Test a missing identity, a refused join, an ordinary close followed by admission, one followed by 403, and removal while another page is open. Verify that the list clears, Overview recovers and nothing enrolls again. Verify that the reconnect after enrolling announces no lost connection.
- [x] 3.5 Connect the button to the adapter in the macOS desktop and show the page. Test that launching, opening the page and reconnecting create no identity, start no helper and send no enrollment. Extend the isolation check so that Linux and design review contain neither the identity nor the enrollment code.

## 4. Client checks

- [ ] 4.1 Run every check in `README.md` on Apple Silicon and x86-64 Linux, plus the candidate checks. Record revisions and results in `docs/macus.md` as fixture evidence.

## 5. Isolated Macus, only with the owner's explicit OK

Use a temporary home, an isolated state directory and a build that has `/live` and the Macus task. Never use the owner's installation.

- [x] 5.1 Assemble the packaged app with its matching helper. Connect once and check that trust gains one `Macus.app` entry with the `incus` scope and that the token is redeemed. Relaunch and check that nothing enrolls again.
- [x] 5.2 Start, stop, create and delete a container and a VM in two projects with the `incus` command, and check each change on the page. Repeat across a server restart and an upgrade.
- [x] 5.3 Remove the certificate while the page is open. Check that the list clears within 5 seconds and that only a new click connects again.
- [ ] 5.4 Check the page with VoiceOver. Record the hardware, OS, both revisions and redacted results apart from section 4.

Results for 5.1 to 5.3, with three faults found in Macus: [hardware check](../../../docs/macus.md#hardware-check). VoiceOver is still to be checked.
