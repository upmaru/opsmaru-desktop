# Proposal

## Why

The Overview and Connection pages currently present nearly the same two groups of facts. An owner should be able to tell which machine is selected, how fresh its status is and where to inspect a problem at a glance.

## What Changes

- Show the local workspace, current page and verified target in the window header. Keep the product, navigation and connection state together in the sidebar.
- Give Overview a distinct summary, three status readings, a Workspace section and an Inspect section with links to supported pages.
- Keep the layout readable in Light and Dark at 800 × 540 and 960 × 640 logical pixels. Preserve keyboard access, status announcements and native window controls.
- Compare both appearances with identical inputs in the offline design review build.

## Capabilities

### New Capabilities

- `workspace-overview` defines the hierarchy, status context and inspection links of the local landing page.

### Modified Capabilities

None.

## Impact

The first usable result lets an owner inspect local health and open Connection or supported Access history from Overview. Use the current observation model and GPUI Kit controls in `workspace-ui`, shared by production and design review. This builds on the [shared desktop](../add-shared-desktop/design.md) and [design system](../add-desktop-design-system/design.md).

Connection and Access history page redesigns, runtime actions, installation and packaging remain separate. This change needs no new service, credentials, helper or protocol.
