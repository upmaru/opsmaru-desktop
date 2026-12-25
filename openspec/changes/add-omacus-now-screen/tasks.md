# Tasks

Implementation starts after the owner approves this plan.

## 1. Reasons and words

- [x] 1.1 After the Linux adapter for the owner contract is merged, add typed reasons for offline, denied, incompatible and stale to `crates/observation`, and the time a connection was lost. Test that the time survives failed retries and is cleared with the status, and that late replies cannot set either.
- [x] 1.2 Let `crates/omacus` choose the reason. Replay every sample in [`contracts/owner/v1`](https://github.com/upmaru/omacus/tree/596cb97f87c7df87d3618232706f31fe736eae5a8942e5e6e98f92528ed43e0f/contracts/owner/v1), a hidden and shown window and a replaced socket, and check the reason of each. Verify that Macus observations and texts are unchanged.
- [x] 1.3 Map every connection, health and reason to one situation. Test each row of the [table](design.md#say-one-thing), that the match has no default case, and that no text claims anything about agents, requests or work.

## 2. Now and the sidebar

- [ ] 2.1 Show Now in place of Overview and Connection on Omacus. Test the heading, sentence and facts of each situation in both themes, that the host is absent without a verified response, and that a changed host clears the old one first.
- [ ] 2.2 Add the rule for sidebar entries and test it with a synthetic entry: absent without support, present when supported, kept while stale, removed on denial with focus moved to Now. Verify that Omacus shows only Now.
- [ ] 2.3 Show this computer with one state word, icon and color. Test the accessible name, and that a failed Omacus service is never green while the Macus badge keeps its color.
- [ ] 2.4 Fold the sidebar below 640 px. Test 480 × 320, 639, 640, 800 × 540 and 960 × 640 with a 128 character host. Check wrapping, tooltips, accessible names, the outline of the open page beside the focus ring, one announcement of the product name, scrolling, and focus and appearance while the width changes.
- [ ] 2.5 Test focus at start, Tab order, arrows with one entry, scroll keys and the focus ring. Test one announcement per change, none for repeats, retries, appearance or a quick recheck, and one level 1 heading.
- [ ] 2.6 Compare rendered Macus pages before and after in both themes and sizes. Verify that they are identical and that the Macus tests pass unchanged.

## 3. Review build

- [ ] 3.1 Add a labeled Omacus scenario for each situation to the design review, with invented hosts and no Macus pages. Render each in Light and Dark at 960 × 640, 800 × 540 and 480 × 320. Verify with the isolation check that production contains none of it.
- [ ] 3.2 Update the workspace guide, `docs/omacus.md` and the README with what Now shows and what it does not know.
- [ ] 3.3 Run every check in `README.md` on Apple Silicon and x86-64 Linux. Record the revision as fixture evidence.
- [ ] 3.4 On x86-64 Linux with native Wayland, go through the review scenarios by keyboard and with Orca, tiled and floating. Record how small the window manager makes the window. Record this as review-build evidence, separate from 3.3.
- [ ] 3.5 Let the owner look at the review build before section 4.

## 4. Service built from source

These use a build of the merged Omacus service with a fixture router and separate test accounts, isolated from the host. Ask the owner first. They are product integration evidence, not evidence for an installed Omacus.

- [ ] 4.1 Run the production build against the service. Check starting, ready and failed, a stopped and restarted service, a frozen service, a service without a host, a hidden window, another account and an impostor. Compare each heading with `omacus status` and the service log.
- [ ] 4.2 Verify that quitting the app leaves the service running. Record both revisions, the OS and redacted results in `docs/omacus.md`.

## 5. Installed Omacus

These wait for an installable Omacus release and an isolated Omarchy computer. Ask the owner first.

- [ ] 5.1 Repeat 4.1 and 4.2 with the installed service. Repeat ready, failed and lost with Orca on native Wayland.
- [ ] 5.2 Record both revisions, the OS and redacted results in `docs/omacus.md` as live evidence, separate from section 4. Leave packaging and release evidence to Omacus.
