# Client tests

With fixtures and sample data only. Nothing here was run against Macus or on hardware for this record.

| Task | Date | Checked | Not checked |
| --- | --- | --- | --- |
| 2.1 | 30 December 2026 | On Apple Silicon macOS: the words of each kind and reason, and the layout, in `crates/workspace-ui/src/request/tests.rs`. Every state was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
| 2.2 | 31 December 2026 | On Apple Silicon macOS, 50 request tests passed at `e646c9a`. Compared [the second step](#22-the-second-step) in Light and Dark offscreen. The [Desktop run for `c98585d`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52889721489) passed on macOS 26 arm64 and Ubuntu 24.04 x86-64 and arm64. | VoiceOver, a window on a screen, product integration, hardware qualification and release |

## 2.2 The second step

The [request tests](../../../../crates/workspace-ui/src/request/tests.rs) cover a first and a later normal. Each field rejects empty text, letters and numbers outside its range. **Back** keeps edits, expiry prevents an answer and only the last button sends. The tests also reject an overflowing sum or entry.

For [#127](https://github.com/upmaru/opsmaru-desktop/issues/127), a mismatched or incomplete suggestion leaves **Deny** and **Approve once**. Adding image B keeps image A. Two images of the same release and day show distinct fingerprints. The tests compare every displayed image, the exact per-container limits and the edited totals with the captured answer.

Compared *Second step* at 1280 × 820, 960 × 640 and 800 × 540. All 64 synthetic frames across eight scenes, including increased contrast at 1280, matched the earlier client samples byte for byte. The card is solid because GPUI cannot blur its own window. The review app uses its sample workspace and standard focus ring. In short windows the middle scrolls so the choices stay in view and a field error appears beside the totals. The drawing shows one image. Additional image rows, **New** and fingerprint prefixes identify exactly what changes.
