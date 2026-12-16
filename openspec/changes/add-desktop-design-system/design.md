# Design

## Context

See the [proposal](proposal.md) and [requirements](specs/desktop-design-system/spec.md). At desktop revision `8870d4d`, `workspace-ui` uses fixed colors and a hand-built sidebar, input handling and virtual list. The separate review executable exercises status, graphs and logs. Macus owns the menu and observation adapter. Linux currently reports an unavailable adapter.

## Goals / Non-Goals

Keep the compact Macus layout familiar on both platforms and use GPUI Kit for standard interaction. Let a reviewer compare the same data, selection and focus across appearances. Leave host permissions, product identity, native window chrome, service management and logo design with their existing owners.

## Decisions

### One appearance policy per application

Keep GPUI Kit 1.0.0 with defaults disabled and explicitly enable `component` and `assets` alongside `gpui-pre`. Enabling all defaults would also select unrelated features including X11. Register bundled assets before the shared launcher's existing `gpui_kit::init` and retain the root that `gpui_kit::open_window` provides. Use the same initialization in tests. Check the resolved dependency features on both targets.

Place a labeled System / Light / Dark selector in the workspace toolbar. Store the choice in memory across window hide and show. Persistent settings would add a new storage contract. In System mode, read the window appearance at creation, on platform updates and when shown again. Explicit choices ignore platform changes. On return to System, read the current value immediately.

Resolve one palette, apply it to the Kit theme and shared styles together, then repaint. Keep the workspace, text input, table state and observation bindings alive. A theme event must never act like a page change. A platform palette is optional. Reject incomplete or low-contrast mappings as a unit and use the matching built-in palette. Unknown appearance defaults to light. Native Wayland needs no plugin.

### Shared visual values

Use these starting values in one semantic palette. Views consume roles so a change to a surface also updates its paired text, focus and state colors.

| Role | Light | Dark |
| --- | --- | --- |
| Canvas | `#F5F7FA` | `#191F29` |
| Sidebar | `#EDF1F6` | `#151B25` |
| Surface | `#FFFFFF` | `#232C39` |
| Text | `#18283B` | `#F0F4FB` |
| Secondary text | `#536578` | `#AFBED1` |
| Decorative divider | `#D9E1EB` | `#394558` |
| Action and selected text | `#225AC8` | `#98C0FF` |
| Selection fill | `#DBE8FF` | `#213D65` |
| Focus ring | `#4E84FF` | `#82B3FF` |
| Primary button text on action fill | `#FFFFFF` | `#102643` |
| Current text / fill | `#08745A` / `#E0F5ED` | `#70DFB7` / `#143F38` |
| Stale text / fill | `#8A4A04` / `#FFF0D6` | `#FFD28A` / `#49341A` |
| Denied text / fill | `#AE3045` / `#FDE9EC` | `#FFADB7` / `#532734` |

Use frosted glass for the macOS workspace sidebar in both appearances. Extend the same tint under the window buttons. Apply the sidebar color at 78% opacity in Light and 89% in Dark over native blur. Keep text, keyboard focus, selected and hover fills, and the main canvas opaque. Use the solid sidebar on Linux or when reduced transparency or increased contrast is requested at launch. Test contrast against both black and white backdrops.

Use a 2 px focus ring with a 2 px surface gap. In light mode the default ring reaches only 2.80:1 against selection fill. Where they touch, use the action color for the ring to reach 5.05:1. Pair selection with a leading bar and accessible selected state. Pair each status with text and a distinct icon. Check actual foreground and background pairs, including hover, pressed, selected and focused combinations. Use a contrasting edge for controls whose shape conveys meaning.

Use system type with 28–30 px page titles, 18 px group headings, 14 px controls and 13 px monospaced record values. Start with a 224 px sidebar, 22 px gutters, 12 px gaps, 11 px card corners and 7 px controls. Treat these as logical pixels. Keep the 960 × 640 default and 800 × 540 minimum. At narrow widths, stack fact groups, wrap identities and allow content scrolling. Confine horizontal scrolling to the table and keep the focused cell in view.

### Compose the workspace from Kit controls

| Area | GPUI Kit building blocks | Workspace behavior |
| --- | --- | --- |
| Navigation | Sidebar, SidebarMenuItem, ButtonGroup | Keep product identity and local connection in the sidebar. Use the group for appearance. |
| Overview | GroupBox, DescriptionList, Tag, Button | Group health, connection and freshness above installation, target and scope. Link only to supported pages. |
| Connection | Alert, DescriptionList, Tag | Explain interruption above last-known facts. Keep upgrade phase and closed instance access visible even when health reads Ready. |
| Access history | Input, Kbd, DataTable, Empty | Keep search, source label and count above ordered rows. Distinguish no records, no matches and access diagnostics. |

Let Kit manage input, keyboard focus and control semantics. Keep product-specific state mapping in `workspace-ui`. Preserve Tab, Enter and arrow navigation, route editing keys to the focused input and announce status transitions once. If an active destination disappears, clear its protected state and move focus to a supported destination with an explanation. Keep the native Mac menu and its shared subscription lifetime independent of theme updates.

### Preserve history identity and access

The current `observation::Access` rows are ID and display-string pairs. Splitting the string would corrupt fields containing spaces. Retain structured fields from the existing parser alongside stable IDs in immutable shared rows. Display time, protocol, method, path, status and outcome, preserving optional admission context, absent fields and loss markers. Derive searchable text from those fields. Keep malformed or legacy data handling in the adapter.

Use `DataTable` with a `TableDelegate` and persistent `TableState` for virtual scrolling. The static `Table` would lay out the entire log. Preserve the 5,000 initial and 50,000 retained limits, cancellable background filtering and selection by ID across appends and rotation. Discard obsolete results and clear selection when its ID leaves the result set.

Drive history presentation from adapter state. Distinguish product support for a history view from permission to display its contents. A status-only product omits the view. On Macus, preserve the independent owner check even when the gateway is offline. A pending check hides records. A verified offline owner can see saved history. Catch-up and live states carry distinct labels. Denial, unsafe ownership or context replacement invalidates pending searches and clears affected rows, input, selection and accessible values before repaint. A runtime health tag never grants history access.

### One gallery, shared views

Extend `design-review` with a gallery of controls and a synthetic workspace using the same presenters as production. Inject synthetic updates through a review-owned source so history can be exercised without a Macus observer. Keep the sample banner visible throughout. Preserve the graph inspector and log stress exercise. Document the appearance and scenario controls, including the connected and interrupted pair. Keep samples, scenario selection and the gallery entry point out of production.

## Risks / Trade-offs

- **Focus loss during repaint.** Retain entities and test a theme switch during filtering and a live append.
- **Native differences.** Check keyboard order, announcements, font metrics and clipping on both platforms. Headless checks cannot establish screen reader usability.
- **Dependency growth.** Inspect locked feature trees and resource inventories. Check that required icons work offline and fixture markers remain isolated.

## Migration Plan

Introduce the theme and gallery first, then migrate the shared pages and history in separate increments. Compare identical synthetic inputs before and after each migration. Revert the affected view and its related dependency or row changes together if checks regress. There is no saved preference, wire or installation migration. Keep product integration, hardware qualification and candidate distribution under the shared desktop plan.
