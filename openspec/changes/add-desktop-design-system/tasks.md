# Tasks

## 1. Theme and shared controls

- [ ] 1.1 Enable GPUI Kit component and asset features in the shared launcher. Verify locked builds and feature trees on Apple Silicon and x86-64 Linux, and render a bundled icon offline in both executables.
- [ ] 1.2 Define the semantic palette, typography and spacing in workspace-ui. Test every text, focus and meaningful indicator pair against the contrast thresholds in both modes, including interactive states and invalid palette fallback.
- [ ] 1.3 Add the System, Light and Dark toolbar control. Test initial and unknown appearance, live system changes, explicit overrides, return to System, hide and show, and reset on launch. Document the session lifetime.
- [ ] 1.4 Add the labeled offline component gallery and document how to open it. Exercise default, hover, pressed, focused, selected, disabled, empty and diagnostic examples where applicable. Run `python3 scripts/check-isolation.py` after a locked workspace build.

## 2. Workspace and diagnostics

- [ ] 2.1 Migrate navigation and grouped facts to Kit controls. Test 800 × 540 and 960 × 640 layouts, long names, keyboard activation, focus order, accessible labels and capability removal on Macus and status-only fixtures.
- [ ] 2.2 Apply shared status styles to Overview and Connection. Replay starting, healthy, interrupted, recovered, missing, offline, unavailable, incompatible, denied and upgrading states in both themes. Verify stale announcements and no additional subscriptions during appearance changes.
- [ ] 2.3 Expose paired workspace scenarios in design-review. Document the comparison steps and verify identical sample inputs in both modes, a visible sample banner and continued graph inspection without a service.

## 3. Access history

- [ ] 3.1 Preserve structured request fields and stable IDs through the existing adapter. Test legacy records, spaces, missing fields, loss markers, rotation, deduplication and search parity with current fixtures.
- [ ] 3.2 Bind Kit Input and DataTable to the existing cancellable search and virtualized results. Test the 5,000 initial and 50,000 retained limits, bounded rendering, arrow selection, empty searches, Escape and selection by ID across appends and eviction.
- [ ] 3.3 Exercise pending, saved, catching-up, live, unsafe and denied states. Test revocation and A to B to A switches during filtering. Assert no superseded rows, query, selection or accessible values survive. Document source labels and keyboard behavior.
- [ ] 3.4 Add the shared history view to the offline scenarios. Switch themes during a 50,000-row search and verify focus, query, selected ID, scroll position and cancellation. Retain the existing log stress exercise.

## 4. Integrated verification

- [ ] 4.1 Run the documented locked workspace build, tests, formatting, Clippy and isolation checks on both native targets. Record fixture results separately from installed product evidence.
- [ ] 4.2 On Apple Silicon, check the synthetic views with VoiceOver, including appearance changes, contrast, focus and status announcements. Record OS and revision, and compare filtering and graph interaction with the previous build on identical inputs.
- [ ] 4.3 On x86-64 Linux, repeat the review with Orca on native Wayland without XWayland or a shell plugin. Record fallback behavior, font layout, focus and announcements independently of live Omacus support.
