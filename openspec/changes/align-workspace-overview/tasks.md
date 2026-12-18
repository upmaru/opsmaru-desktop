# Tasks

## 1. Workspace context

- [ ] 1.1 Derive the header, footer and connection badge from the same observation. Replay missing setup, connecting, offline startup, unsupported adapter, incompatible version, verified response, interruption, recovery and denial. Check consistent text, one status announcement per transition, no retained protected values after denial or identity change and no extra subscriptions.
- [ ] 1.2 Add the page and target context line and the local device footer. Document the layout in the workspace guide. Test selection changes and long names at 800 × 540 and 960 × 640 in both appearances. Verify unobstructed window controls, continuous sidebar tint under the macOS title bar, solid fallbacks and an opaque content pane.

## 2. Overview and navigation

- [ ] 2.1 Build the summary, three readings and Workspace facts. Test their reading order and accessible names in both appearances, including stale health, unverified target, unavailable scope and a ready service with upgrade restrictions.
- [ ] 2.2 Add Inspect cards through the sidebar navigation path. Verify two cards side by side at 960 × 640, stacked cards at 800 × 540 and a single full-width card for a status-only product. Test pointer and keyboard activation, visible focus through scrolling, destination removal and appearance changes.
- [ ] 2.3 Document navigation and history access. Test that showing Overview makes no history request. Open history with a verified offline owner, then exercise pending, unsafe and denied access and a late reply after switching identities. Verify only authorized records reach the display and accessibility tree.

## 3. Integrated comparison

- [ ] 3.1 Compare identical healthy, interrupted, missing and denied synthetic views in Light and Dark at both sizes. Capture the synthetic workspace at each size and appearance. Compare the header, sidebar, readings, Workspace facts and Inspect cards side by side with the reference layout. Record discrepancies and resolve unintended differences before sign-off. Record the tested revision and results for hierarchy, overlap, full identity access, keyboard reachability and contrast against the design system thresholds. Verify the sample banner stays visible and only the review build includes sample controls.
- [ ] 3.2 Run the documented locked build, tests, formatting, Clippy and isolation checks on both native targets. Record fixture results separately from installed product integration, opt-in hardware and screen reader checks, and distribution evidence.
