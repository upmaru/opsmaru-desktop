# Tasks

## 1. Executable and request boundary

- [x] 1.1 Add a macOS-only adapter with fixed request types and document their arguments and allowed environment. Test refusal of a non-default selection. Test both setup modes, both removal modes and capabilities with a recording fixture. Verify no caller-supplied path, state, shell, arbitrary arguments or fixture switches reach the child.
- [x] 1.2 Resolve and bind the enclosing helper on Apple Silicon. Exercise a bundle with spaces, a hostile PATH, a second installed copy, missing or non-executable files, links, traversal and executable replacement. Verify every refusal leaves the substitute unexecuted.
- [x] 1.3 Extend dependency isolation checks and verify the Linux, offline review and shared presentation builds have no helper access. Test that opening a window, subscribing and reconnecting never spawn a child.

## 2. Protocol and process lifetime

- [x] 2.1 Pin redacted request and response examples against the Macus CLI tests. Document and test each typed success, including skipped setup, no-op removal and unsupported host. Reject malformed, duplicate, mismatched and cross-state results.
- [x] 2.2 Implement the error mapping in the design. Exercise all eight codes, exits 1, 2 and 130, unknown codes, unexpected signals, stderr progress before an error and invalid UTF-8. Verify output and logs contain no raw child text or credential canary.
- [x] 2.3 Drain both pipes off the UI thread. Exercise simultaneous writes, split lines, slow progress consumers and each stream at its limit and one byte over. Verify bounded memory, a responsive UI and one outcome.
- [x] 2.4 Implement deadlines, cancellation and reaping. Test overlapping requests, context changes, ignored signals, a descendant retaining a pipe and late success. Verify cleanup stays bounded, independent services survive and no mutation repeats.

## 3. Packaged compatibility

- [x] 3.1 Add the explicit read-only diagnostic and document its output and exit behavior. In a synthetic bundle, verify it uses the same adapter, rejects extra arguments, reports incompatible helpers and never opens a window, reads credentials or starts services.
- [x] 3.2 Run the locked build, tests, formatting, Clippy and isolation checks on both native targets. Produce and verify the Apple Silicon candidate from a clean revision. Record fixture coverage separately from product results.
- [x] 3.3 With Macus, qualify the exact candidate in the product assembly check. Record the desktop and Macus revisions, target, reviewed digests, helper and server identity, diagnostic result and failed replacement preserving the previous pair. Leave Macus task 4.1 open until the product verifies the pair and CLI fixtures. Track installed hardware and distribution acceptance separately.
