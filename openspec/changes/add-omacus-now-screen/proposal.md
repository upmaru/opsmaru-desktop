# Add the Now screen on Omacus

## Why

The Omacus desktop will soon receive its first live data, the selected ExOS host and the health of the local service. The current workspace spreads those two facts over an Overview, a Connection page, three readings and a link between them. An owner has to combine them to learn whether Omacus works. The owner's design for the next desktop starts with one screen, Now, that says what is going on.

## What Changes

- Replace Overview and Connection on Omacus with **Now**. Its heading says what is true, such as "Omacus is ready" or "Omacus isn't answering". One sentence says what that means or what to do.
- Show the ExOS host below it once it is verified. After a lost connection, keep the host and the last status, marked as last known, with the time the connection was lost.
- Show nothing else. There is no map, activity, approval count or empty section, because Omacus reports none of these yet.
- Start the sidebar with Now alone. Map, History, Projects and Agents each wait for real data and a change of their own.
- Keep this computer and its state at the bottom of the sidebar. The state joins the connection and the service health in one word.
- Fold the sidebar to icons when a tiling window manager makes the window narrow.

Macus keeps its pages, sidebar and wording. The [design](design.md#macus-keeps-its-workspace) explains why.

## Capabilities

### New Capabilities

- `now-screen` covers what Now says in each state, which sidebar entries may appear, the machine at the bottom of the sidebar, keyboard use and narrow windows.

### Modified Capabilities

- `upmaru-design` lets Now show its heading with the content instead of in the header, gives Omacus one status color for connection and health together, and says how the folded sidebar shows the product and the open page.
- `desktop-design-system` requires Overview and Connection on Macus only.
- `workspace-overview` requires the page and target in the header on Macus only.

## Impact

The first usable result is Now in the offline design review, in every state. The production app shows it with live data once the Linux adapter for the [owner contract](https://github.com/upmaru/omacus/tree/8679aa160c699b8720a400f47fe502e0da7922278b373dd3f5b36babccba14bb/openspec/changes/publish-owner-contract) is merged. That adapter is separate work. Omacus has [merged the service](https://github.com/upmaru/omacus/blob/596cb97f87c7df87d3618232706f31fe736eae5a8942e5e6e98f92528ed43e0f/docs/status.md) that follows the contract. It can be built and tested from source, but there is no installable release yet, so a check of an installed Omacus has to wait.

The change touches `crates/workspace-ui` and `crates/design-review`, and adds a typed reason to `crates/observation` that `crates/omacus` fills in. No protocol, permission or stored setting changes. `crates/workspace-ui` names `jiff` as a direct dependency to show local time. GPUI Kit already links it.

Following the colors of the Omarchy theme is a [separate change](../follow-omarchy-theme/proposal.md). It is large enough to review alone, and either one can land first.

Approvals, a machine selector, search, a settings window, the orb and Now on Macus are not included.
