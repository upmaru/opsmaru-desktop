# Read your local workspace

The sidebar shows the Upmaru mark and the product name, marks the open page with a gray fill and bold text, and shows the local device and its connection at the bottom. One header above the page gives its title, the local workspace and target, and the System, Light and Dark choice. It has the page's color and stays in place while you scroll. The sidebar fills the height of the window. On macOS it continues behind the window buttons in both appearances, and you can drag the window by the empty part of the header. The sidebar uses a solid tint on Linux and when macOS requests reduced transparency or increased contrast. The content pane stays opaque.

## Overview

**Runtime overview** on Macus and **Service overview** on Omacus show three readings from the same observation.

| Reading | How to interpret it |
| --- | --- |
| Service health | The service reports Ready, Starting, Stopped or Failed. Read any upgrade and instance restrictions above the readings even when the service is Ready. |
| Connection | The badge beside the explanation at the top and the sidebar repeat the same connection state with the same icon. Check the accompanying diagnostic if the client cannot verify the service. |
| Freshness | Current means a verified response arrived. If the connection drops, retained health and target become last known and freshness becomes Stale until another verified response arrives. |

Each connection state has one color and one icon, on Overview, on Connection and beside this device in the sidebar. The text always names the state, so you never need the color to read it.

| State | Color | Icon | Meaning |
| --- | --- | --- | --- |
| Connected | Green | Check in a circle | The service answers. |
| Connecting | Cyan | Information | Waiting for the first verified response. |
| Connection lost | Amber | Clock with an alert | Shows the last known facts, which are stale. |
| Offline, Access denied, Incompatible version | Red | Cross in a circle | The service is unreachable, refused access or cannot be read. |
| Setup required, Adapter unavailable | Gray with a border | Information | Nothing has been checked. This is neither progress nor failure. |

The Freshness reading repeats the state's color. In the sidebar only the icon takes it.

**Workspace** shows the selected installation, full target and last verified scope. A long target ends in an ellipsis in the header. Use Page Up, Page Down, Home and End to read the wrapped values in Workspace. Without a verified response the target is Unverified, health is Unknown and scope is Unavailable. A runtime denial clears previously verified values.

## Inspect

**View connection** opens the same page as Connection in the sidebar. **View history** appears for a bound Macus workspace, even offline. Both cards fit side by side at 960 × 640 and stack at 800 × 540. A workspace that supports only status has one full-width card.

Click a button or Tab to it and press Enter or Space. Focus brings the buttons into view. A solid outline marks the control that has keyboard focus. In the sidebar that can be a page other than the open one. Clicking a page shows no outline until you press a key. Up and Down switch pages from Overview and Connection. If history disappears while you use it, focus returns to Overview with an explanation.

Displaying Overview requests no history. Opening Access history starts a separate ownership check. A verified owner can read saved requests while the gateway is offline. Pending, unsafe or denied checks hide the records. The scope on Overview describes the last service response and grants no access. See [Macus access history](macus.md).

## Compare synthetic screens

Run the [interactive offline review](../README.md#offline-design-review) for the sample controls. To render just the shared workspace with a sample marker, run the following from the repository root with a fresh output directory.

```sh
cargo run --locked -p design-review --example overview -- target/overview
```

The example uses GPUI's headless renderer and the bundled icons and fonts. It writes 108 PNGs at both sizes in Light and Dark. Healthy, Interrupted, Missing, Denied and a scenario with long names each show Overview, the end of Overview, Connection and Access history. The other six review scenarios and Connecting show Overview. File names give the scenario, page, logical width and appearance. Pixel dimensions depend on the renderer scale. Compare the same scenario and size across appearances. The end of Overview shows the stacked cards at 800 × 540. The long names also show the App installation section.

The frames use the solid sidebar fallback and exclude native window controls. Check blur, window dragging, screen readers and installed product behavior separately.

## Comparison at `88c66c8`

The [native checks](https://github.com/upmaru/opsmaru-desktop/actions/runs/50366811054) cover locked workspace builds and tests, formatting, Clippy and isolation on Apple Silicon macOS and x86-64 Linux. The local macOS run passed 68 tests. The following comparison used GPUI's Metal renderer and the [reference layout](../openspec/changes/align-workspace-overview/design.md).

- Rendered Healthy, Interrupted, Missing and Denied at 960 × 640 and 800 × 540 in both appearances. All 16 frames reproduced byte for byte in a second render. Each retained the sample label, local context, selected row and footer. The initial footer divider stopped short and the ready explanation repeated the badge. The final frames use the full footer width and a single short summary.
- At standard width the readings, Workspace facts and two Inspect cards follow the reference without overlap. At compact width the cards stack below the facts and need vertical scrolling. The interrupted explanation wraps. The last known target and health remain labeled, while Missing and Denied show no target. The header can shorten a long target. Layout and accessibility tests retain its full value in Workspace, including after a resize or appearance change.
- GPUI interaction tests reached the last action by keyboard, scrolled focus into view, activated both destinations, recovered focus after loss of history and kept history inactive on Overview. Palette tests passed the 4.5:1 text and 3:1 focus and indicator thresholds. Chrome tests preserved native control space, continuous sidebar tint and opaque content. Binary checks kept the sample controls in the offline reviewer.
- These are synthetic layout, accessibility tree and palette checks. They do not qualify native compositor blur, screen reader speech, a live runtime, installed hardware or distribution.
