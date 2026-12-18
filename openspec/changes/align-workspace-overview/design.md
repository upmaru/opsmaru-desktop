# Design

## Context

At `8270bde`, `workspace-ui` renders Overview and Connection through the same summary and facts groups. The sidebar footer is static. Production and the offline reviewer already share a workspace and appearance policy. See the [proposal](proposal.md) and [Overview requirements](specs/workspace-overview/spec.md).

## Goals / Non-Goals

Help owners answer three questions in order. Which local installation am I viewing? Can I trust this reading? Where can I inspect it? Keep the existing read-only adapter, subscription lifetime, window controls and page destinations. Leave the contents of Connection and Access history unchanged.

## Decisions

### One source for visible status

Derive a presentation from the current workspace selection, accepted observation and diagnostic detail. Reuse it for the header, sidebar, badge and readings. Separate subscriptions in each region would introduce conflicting update times and unnecessary traffic. Keep one live region for changes.

| Reading | Display |
| --- | --- |
| Selected installation | Always use the current local selection. Show the product name above navigation. |
| Verified target | Show the target in the header and Workspace facts. Mark retained values as last known on interruption. Use Unverified when there is no accepted snapshot. |
| Service health | Show Ready, Starting, Stopped or Failed from the snapshot. Use Unknown without a reading. Keep reported upgrade and instance restrictions visible. |
| Connection | Use the existing diagnostic text and icon consistently in the footer, badge and summary. Label the local device This Mac on macOS and This device on Linux. |
| Freshness and scope | Read freshness from observation state. Show the last verified scope from the snapshot or Unavailable. Only a fresh authenticated response restores current state. |

Clear obsolete target, scope and detail on context change or runtime denial, including accessible text. Keep an explicit diagnostic for missing setup, offline startup, connecting, incompatible version, unavailable adapter and denial. History denial affects the protected history view independently.

### Shared chrome and page hierarchy

Keep the platform title bar and its System, Light and Dark selector. Continue the 224 px sidebar through the macOS title bar, using the existing frosted tints in both appearances. Preserve the solid surface on Linux and on macOS with reduced transparency or increased contrast. Keep the main pane opaque. Place a compact context line at the top of the content pane with Local workspace, page and target. This keeps long identities clear of drag regions and window buttons.

Within Overview, use the shared 29 px title style for Runtime overview on Macus and Service overview on Omacus. Pair the explanatory line with a connection tag, then group three labeled readings in one row. Follow with Workspace and its description list, then Inspect. Use Kit groups, icons, tags and buttons with the existing 22 px gutters, 12 px gaps and 11 px card radius. Give each Inspect card a destination, a short description and a single named button.

Use available pane width to lay out the cards. Two cards at least 280 px wide plus a 12 px gap need 572 px after gutters. At 960 px the pane offers 692 px. At 800 px it offers 532 px, so stack them in reading order. A single card uses the full row. Wrap long facts and allow vertical scrolling. A compact target in the context line can elide its tail because the full value remains readable in Workspace and available to assistive technology. Fixed columns throughout would clip narrow layouts.

The standard Macus layout below uses illustrative values. The status and all three readings come from the same observation. The appearance selector stays in the title bar.

```text
Macus                 │ Local workspace  /  Overview                   Target
                      │
Workspace             │ Runtime overview                          Connected
  Overview            │ Summary of the current local service
  Connection          │
  Access history      │ Service health       Connection          Freshness
                      │ Ready                Connected           Current
                      │
                      │ Workspace
                      │ Installation         Selected installation
                      │ Target               Verified target
                      │ Last verified scope  Available scope
                      │
                      │ Inspect
                      │ Connection                   Access history
                      │ Check service and scope      Review local requests
This Mac              │ View connection              View history
Connected             │
```

### One route per destination

Use the same supported pages and selection path as the sidebar. View connection is always present. Show View history for a bound Macus history destination, including when the gateway is offline. A status-only product gets no history shortcut. Scope and runtime health cannot authorize requests. Rendering Overview never requests history. On navigation the existing independent owner check protects saved and live records.

Support Tab and Enter, preserve sidebar arrow navigation and bring focused controls into view. Keep focus distinct from selection. On loss of the focused destination, remove its protected content and focus the Overview item with an explanation. Preserve focus and selection across appearance changes.

## Risks / Trade-offs

- Repeated status text could cause duplicate announcements. Check the accessibility tree and announce each transition once.
- A visually correct sample can hide production drift. Exercise both layouts through the same views and keep sample data, banners and scenario controls in the offline reviewer.
- Extra sections increase vertical scrolling. Check keyboard reachability through the last card and back at both sizes.

## Migration Plan

Land the shared header and footer before the Overview groups and links. Compare identical synthetic scenarios in both appearances after each step. Revert the affected presentation and its tests together if navigation, focus or observation checks regress. No stored preferences or service contracts change.
