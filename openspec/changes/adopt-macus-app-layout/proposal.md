# Match the Macus app to its approved design

## Why

The owner approved a design for the Macus app with one calm screen called Now, a page for each project, a map and a separate Settings window. The app does not look like it. [The design change](../adopt-upmaru-design/proposal.md) brought only the colors, fonts, icons, mark and header, and left the new layout for later. Features were then added to the old layout. It still has Overview, Instances, Connection and Access history in the sidebar, an appearance switch on every page and plain checklists for setup.

## What Changes

- **Frame.** The window opens at the size of the approved screens if there is room. The sidebar gets Now, Map, History, then Projects, then Agents, with This Mac and its state at the bottom. The product name row and the appearance switch leave the pages. Settings opens in a window of its own with Command-comma.
- **Now.** The first page shows the ring picture with the real instances inside and the connected agents outside, one heading that says what is true, and lists of the same things.
- **Setup.** Welcome, Setting up, Connect and Ready get the approved pictures and layout. Every number, failure and review step stays.
- **Projects.** Each project gets a page with picture tiles or a list, and a details panel. An instance still opens to its processes, agents and terminal.
- **Map and Find.** Map shows agents, this Mac, projects and instances, and how they belong together. Command-K finds any of them and the main commands.
- **History.** The requests recorded on this Mac keep their page, in the new look with a details panel.
- **Pictures.** The ring, the objects, the setup scenes and the orb ship as ready-made files with a record of their source.

The app shows only what it has data for. Approvals, agent tasks, the history of what agents did, permissions, models and shared folders wait for exOS. The network view of the map waits for network data from Macus. None of them appears as an empty or disabled part.

Omacus keeps its sidebar, its Now screen and its appearance switch.

## Following the design

Each task with a visible result names the approved screens it matches, and is done only when its pictures in both appearances were compared with them, first at 1,280 × 820, the size of the screens, and then at 960 × 640 and 800 × 540. Every difference is listed with its reason. A later feature that needs a look the design does not cover gets it agreed with the owner first. The [design](design.md#matching-the-approved-design) has the details.

## Capabilities

### New Capabilities

- `macus-app-frame` covers the sidebar, the title bar, moving between pages, notices, the menus, window sizes and keyboard use.
- `macus-settings` covers the Settings window and the facts that were on Overview and Connection.
- `macus-now` covers what Now says and shows in each state.
- `macus-projects` covers project pages, tiles, the list and the details panel.
- `macus-map` covers the map, its lines, zoom and keyboard use.
- `macus-find` covers Command-K.

### Modified Capabilities

No earlier change is archived yet, so these replace requirements of changes that are still open.

- `upmaru-design` gives Macus its own window layout and sidebar, one status for connection and health together, and rules for pictures and the orb.
- `desktop-design-system` moves the appearance choice on Macus to Settings, and moves the status facts and the steps of Escape in History.
- `workspace-overview` loses Overview and Inspect.
- `desktop-workspace` names the new pages.
- `now-screen` no longer says that Macus stays as it was.
- `macus-instances`, `macus-instance-detail`, `macus-instance-agents`, `macus-instance-actions`, `macus-instance-terminal` and `macus-instance-creation` move from the Instances page to Now, project pages and instance pages. The app now reads the list while its window is visible.
- `macus-first-run` and `macus-agent-connection` get the new layout, and lead to Now. The app may read which agents have access once by itself, if the owner agrees.
- `macus-installation` and `macus-enrollment` name the new places of their messages.

## Impact

The first usable result is the frame with today's features inside it. The artwork and the canvas of the map are built beside it. After the frame, four tracks can be built at the same time. The [design](design.md#build-order-and-files) names the files of each.

The work changes `crates/workspace-ui`, `crates/design-review` and, in the frame step only, `crates/observation`, `crates/macus`, `crates/desktop` and `scripts`. It adds no dependency, protocol, permission or stored setting. `crates/omacus`, `crates/macus-helper` and `crates/terminal` do not change.

The pictures are nine sheets that `scripts/artwork.py` draws in this repository, from the colors and orb files of `upmaru/design` v0.5.0. The orb ships as a PNG. `upmaru/design` needs no new version for them.

A desktop candidate gets a new list of embedded files. Macus keeps working with its current pin and changes its list, pin and notices together, once, after the whole layout is merged. A signed release and the check on a real Macus come after that and are recorded separately.

## Not included

- Anything that waits for exOS or for network data, listed in the [design](design.md#what-waits)
- Choosing another machine, a panel in the menu bar and opening a project's web address
- Any new action on an instance
- Remembering the appearance choice after the app quits
