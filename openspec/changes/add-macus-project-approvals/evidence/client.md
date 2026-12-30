# Client tests

With fixtures and sample data only. Nothing here was run against Macus or on hardware for this record.

| Task | Date | Checked | Not checked |
| --- | --- | --- | --- |
| 2.1 | 30 December 2026 | On Apple Silicon macOS: the words of each kind and reason, and the layout, in `crates/workspace-ui/src/request/tests.rs`. Every state was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
| 2.2 | 31 December 2026 | On Apple Silicon macOS: the words and numbers of a first and a later normal, each total empty, too small, too large and with letters, **Back** with changed numbers, the end during the second step, that only the last button sends, that the answer has what the step shows, and that a suggestion for something else is withheld, in `crates/workspace-ui/src/request/tests.rs`. The second step was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
