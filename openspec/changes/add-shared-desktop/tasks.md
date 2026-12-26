# Tasks

## 1. Shared application and review build

- [x] 1.1 Pin Rust, GPUI Kit and the dependency lockfile. Document and exercise clean locked builds for the macOS and Linux targets in native CI jobs.
- [x] 1.2 Define the observation model and context generation rules. Test delayed A → B → A replies, cancellation, denial, stale status and fresh recovery with injected events.
- [x] 1.3 Build the local overview, navigation and connection diagnostics. Test missing installation, offline startup, status-only capability sets, keyboard focus and semantic labels without network access.
- [x] 1.4 Add a labeled design review binary with synthetic status, graph inspection and log scenarios. Verify a production build excludes fixtures and review cannot access real endpoints or credentials. Document how to launch each safely.

## 2. Macus observation

- [x] 2.1 Pin the Macus discovery and channel fixture revision. Document reuse and verify synthetic or redacted inputs against the Swift tests before importing them.
- [x] 2.2 Implement selection, ownership checks, endpoint watching and pinned TLS. Exercise absent state, delayed publication, unsafe paths, wrong pins and credential failures without state writes or secret disclosure.
- [x] 2.3 Implement read-only runtime and access subscriptions. Replay join, heartbeat loss, bounded backoff, out-of-order frames, topic denial and revocation. Assert no polling or credential substitution.
- [x] 2.4 Bind the overview and menu to shared runtime observations. Verify upgrade phases with closed instance access and exactly one subscription until the last visible consumer leaves.
- [x] 2.5 Implement safe history reading and file-to-live handoff. Test rotation, missing and unsafe files, 5,000 initial records, a 305-record burst, duplicates, dropped records, boot changes and the 50,000-row bound.
- [x] 2.6 Add virtualized rows and asynchronous filtering. Test selection retention, cancellation and rejection of obsolete search results after scope changes. Document saved versus live history.

## 3. Omacus observation

- [x] 3.1 Model the status-only adapter with a fixture service. Test unavailable service, wrong peer, unsupported protocol and stale updates. Label fixture results separately from installed support. Fixture results are in [docs/omacus.md](../../../docs/omacus.md).
- [x] 3.2 Once Omacus publishes its owner contract, pin its revision and implement path, peer and version validation. Verify compatible status reads and rejection of unsafe sockets without any privileged or agent connection. The [pinned samples](../../../crates/omacus/tests/owner-v1/source.json) and the results over real sockets are in [docs/omacus.md](../../../docs/omacus.md). None comes from an installed service.
- [ ] 3.3 Render target and service health on native Wayland. Document optional shell integration and test built-in theme fallback, keyboard navigation and absence of VM controls without a plugin. The Linux app reads the owner socket. [What remains](../../../docs/omacus.md#not-done-yet) is a check against an installed service, a manual Wayland check and the shell integration.

## 4. Candidate archives and consumer checks

- [x] 4.1 Build each target's candidate independently. Check the executable and resource inventory excludes fixtures, installers, runtime services and an independent updater. Document target baselines and required libraries.
- [x] 4.2 Generate a manifest and external archive digest. Verify an independently pinned candidate and reject changed bytes, wrong revision or architecture, missing assets and incompatible contracts in consumer tests.
- [ ] 4.3 Test each available candidate with the corresponding product assembly workflow. Record the exact pair and demonstrate that an invalid candidate leaves the prior pair intact. Keep public release approval separate.
- [x] 4.4 Build, test and verify an ARM64 Linux candidate in its own native CI job. Check the ELF machine, dynamic loader, glibc limit, libraries and owner protocol, and reject an archive for the other Linux architecture in both directions. Verify that existing pins for the other two targets still pass.

Evidence for 4.4: the ARM64 job of [CI run 51835851155](https://github.com/upmaru/opsmaru-desktop/actions/runs/51835851155/job/160255023132) at `bcce9bb` built, tested and verified the candidate. `scripts/test_candidate.py` covers the rejections and the pins with fixtures. Its version from before this change also passes, unmodified, against the new verifier. [What CI does not show](../../../docs/candidates.md#build-on-the-target) stays with 5.4.

## 5. Opt-in platform qualification

- [ ] 5.1 On isolated Apple Silicon hardware, compare the shared workspace with the Swift reference on identical synthetic inputs. Record startup, idle energy, memory and median and p95 interaction latency during log filtering and graph inspection. Document the baseline and review regressions.
- [ ] 5.2 On a supported Macus installation, verify the packaged client with VoiceOver, menu visibility changes, service loss, reconnect and client exit during independent work. Record redacted results with OS and both revisions.
- [ ] 5.3 On an isolated x86-64 Omarchy host, verify the packaged client with Orca and native Wayland without XWayland or a shell plugin. Disconnect the service, restore it and close the desktop during a read. Confirm CLI continuity and record both revisions.
- [ ] 5.4 Repeat 5.3 on an isolated ARM64 Omarchy host. Record the hardware and graphics driver, and keep the evidence separate from x86-64.
