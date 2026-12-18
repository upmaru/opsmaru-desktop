# Read your local workspace

The sidebar names the product, marks the selected page and shows the local device and its connection at the bottom. The line below Appearance keeps the page and target in view while you scroll. On macOS the sidebar continues behind the window buttons in both appearances. The sidebar uses a solid tint on Linux and when macOS requests reduced transparency or increased contrast. The content pane stays opaque.

## Overview

**Runtime overview** on Macus and **Service overview** on Omacus show three readings from the same observation.

| Reading | How to interpret it |
| --- | --- |
| Service health | The service reports Ready, Starting, Stopped or Failed. Read any upgrade and instance restrictions above the readings even when the service is Ready. |
| Connection | The badge and sidebar repeat the same connection state. Check the accompanying diagnostic if the client cannot verify the service. |
| Freshness | Current means a verified response arrived. If the connection drops, retained health and target become last known and freshness becomes Stale until another verified response arrives. |

**Workspace** shows the selected installation, full target and last verified scope. A long target can shorten in the header. Use Page Up, Page Down, Home and End to read the wrapped values in Workspace. Without a verified response the target is Unverified, health is Unknown and scope is Unavailable. A runtime denial clears previously verified values.

## Inspect

**View connection** opens the same page as Connection in the sidebar. **View history** appears for a bound Macus workspace, even offline. Both cards fit side by side at 960 × 640 and stack at 800 × 540. A workspace that supports only status has one full-width card.

Click a button or Tab to it and press Enter or Space. Focus brings the buttons into view. Up and Down switch pages from Overview and Connection. If history disappears while you use it, focus returns to Overview with an explanation.

Displaying Overview requests no history. Opening Access history starts a separate ownership check. A verified owner can read saved requests while the gateway is offline. Pending, unsafe or denied checks hide the records. The scope on Overview describes the last service response and grants no access. See [Macus access history](macus.md).

## Compare synthetic screens

Run the [interactive offline review](../README.md#offline-design-review) for the sample controls. To render just the shared workspace with a sample marker, run the following from the repository root with a fresh output directory.

```sh
cargo run --locked -p design-review --example overview -- target/overview
```

The example uses GPUI's headless renderer and bundled icons. It writes 16 PNGs covering Healthy, Interrupted, Missing and Denied at both sizes in Light and Dark. File names use logical width. Pixel dimensions depend on the renderer scale. Compare the same scenario and size across appearances, then check the stacked cards by scrolling in the interactive review.

The frames use the solid sidebar fallback and exclude native window controls. Check blur, window dragging, screen readers and installed product behavior separately.
