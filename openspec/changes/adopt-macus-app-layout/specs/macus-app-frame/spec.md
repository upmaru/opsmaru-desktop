# Spec Delta

## Purpose

Give the Macus app one sidebar, one title bar and one way to move between its pages.

## ADDED Requirements

### Requirement: Sidebar of Macus

The Macus sidebar SHALL show Now, Map and History, then **Projects**, then **Agents**, and This Mac with one state at the bottom. An entry SHALL appear only when its page exists and has a data source. It MUST NOT show a count, a section or an entry for approvals, tasks or activity while the app has no data for them. This Mac SHALL stay visible when the entries scroll, and pressing it SHALL open Settings on This Mac.

#### Scenario: Connected to workloads

- **WHEN** the list has instances in the projects `default` and `shop`
- **THEN** **Projects** shows both, and a project that gets its first instance appears without a refresh

#### Scenario: No instances

- **WHEN** a current list is empty
- **THEN** **Projects** shows `default` alone, because new instances go there

#### Scenario: Not connected to workloads

- **WHEN** the app has no access to workloads
- **THEN** **Projects** is absent, and Now offers to connect

#### Scenario: Docker

- **WHEN** the list has instances in the projects that Macus keeps for Docker
- **THEN** those projects come last, and their pages say that Docker manages the instances

#### Scenario: Many projects

- **WHEN** there are 60 projects at 800 by 540 logical pixels
- **THEN** the entries scroll, the open one is in view, and This Mac does not move

### Requirement: Agents in the sidebar

**Agents** SHALL show only the agents of the owner that have access, as Macus reported it last. The section SHALL be absent when no agent has access or access is not known. The app MUST NOT say or suggest that one of them is connected, working, idle or waiting. After access was given or removed on Ready, the section SHALL follow at once.

#### Scenario: Access removed

- **WHEN** the owner removes the access of the only agent
- **THEN** the section disappears, and focus that was in it moves to Now in the sidebar

#### Scenario: Access expires

- **WHEN** the time at which the access ends passes while the window is visible
- **THEN** the agent leaves the section without a request to Macus

### Requirement: One state of Macus

The sidebar, Now and Settings SHALL take the state of Macus from one place and show the same word, icon and color. The state SHALL combine the connection and the health of the service. A change SHALL be announced once in the app.

#### Scenario: Connection lost

- **WHEN** the connection is lost while the main window and Settings are both visible
- **THEN** both show Not answering, and one announcement is made

#### Scenario: Window shown again

- **WHEN** the app ended the connection because its windows were hidden, and a window is shown again
- **THEN** the state is Connecting until Macus answers or an attempt fails, and never Not answering before that

#### Scenario: Repeated attempts

- **WHEN** the app tries to connect again and again without success
- **THEN** the state stays, and nothing is announced again

### Requirement: Title bar

Each page SHALL have one title bar with its title, a subtitle where it helps, its controls and Find. Now SHALL show its heading in the page instead. The empty part SHALL move the window. The controls SHALL stay usable at every window size, and a long title SHALL shorten before a control does.

#### Scenario: Long instance name

- **WHEN** an instance page with a name of 63 characters is open at 800 by 540 logical pixels
- **THEN** the name ends in an ellipsis, every control is visible, and a screen reader reads the whole name

### Requirement: Move between pages

The app SHALL open on Now. The owner SHALL be able to reach every page from the sidebar, the menus and Find. Escape SHALL first close what is open on the page, and otherwise go up one level: from an instance to its project, and from any other page to Now. A page that can no longer be shown SHALL give way to Now with the reason. Focus MUST NOT be lost.

#### Scenario: Leave step by step

- **WHEN** the owner presses Escape on an instance page with a selected process, and then twice more
- **THEN** the selection is cleared, then the project page opens, then Now opens

#### Scenario: Last instance of the open project

- **WHEN** the last instance of the open project is deleted
- **THEN** the page stays and says that the project has no instances, and the entry leaves the sidebar when the owner goes elsewhere

#### Scenario: Another installation

- **WHEN** the selected installation changes while a project page is open
- **THEN** every value of the old one disappears before the next frame, and Now shows the new state

### Requirement: Nothing is lost

Every fact, warning, reason, confirmation and announcement that the app gave before this change SHALL have a place in the new layout, reachable by pointer, keyboard and assistive technology. Until a new page is finished, its present view SHALL stay reachable inside the frame.

#### Scenario: Refused location

- **WHEN** the owner opens the app from a disk image
- **THEN** Now says so and how to fix it, and Settings shows the location

#### Scenario: Upgrade under way

- **WHEN** Macus is ready and reports an upgrade with closed instance access
- **THEN** Now and each project page show the phase and the restriction, although the state is Ready

#### Scenario: Page not built yet

- **WHEN** a build does not have Map or Find yet
- **THEN** the sidebar, title bar and menus do not mention it

### Requirement: Menus

The app menu SHALL have Settings with Command-comma and Quit with Command-Q. A View menu SHALL have Now, Map, History and Find with Command-1, 2, 3 and K. Help SHALL keep **Connect an Agent…**. An item that cannot be used SHALL be disabled.

#### Scenario: During setup

- **WHEN** setup takes the window
- **THEN** every item except Quit is disabled

#### Scenario: Command-K in the terminal

- **WHEN** the terminal has the focus and the owner presses Command-K
- **THEN** the terminal clears its text as before, and Find opens from the title bar or the menu

### Requirement: Size of the main window

The main window of Macus SHALL open at 1280 by 820 logical pixels when the usable area of the screen has room for it, and otherwise at the largest size that fits. Its smallest size SHALL be 800 by 540. Setup SHALL use the same window.

#### Scenario: Room for the full size

- **WHEN** the app opens on a screen with a usable area of 1470 by 880 logical pixels
- **THEN** the window is 1280 by 820, and Now shows the wide layout

#### Scenario: Smaller screen

- **WHEN** the usable area is 1200 by 700 logical pixels
- **THEN** the window is 1200 by 700 and lies inside that area

### Requirement: Small windows and many items

The Macus layout SHALL work at 1280 by 820, at 960 by 640 and at 800 by 540 logical pixels without horizontal scrolling of a page or overlap. A text MUST NOT be hidden without a way to read it. Lists, tiles and tables SHALL draw only what is in view.

#### Scenario: Smallest window

- **WHEN** the window is 800 by 540 logical pixels with long names everywhere
- **THEN** every control can be reached by keyboard, and each full name is in a panel or is read by a screen reader

#### Scenario: Ten thousand instances

- **WHEN** the list has 10,000 instances and more exist
- **THEN** each page opens and scrolls without a pause that a person notices, and says that it shows the first 10,000

### Requirement: Keyboard, VoiceOver and display settings

Every function SHALL work with the keyboard and have a name, a role and a state for assistive technology. Each page SHALL have one level 1 heading and one live region. With reduced motion, every change SHALL show its final state at once. With reduced transparency or increased contrast at launch, the sidebar, the page of setup and the title area of Settings SHALL be solid. Whatever floats inside a window SHALL be solid in every case. With increased contrast, cards and panels SHALL have a border, and tiles the outline of their platform, with at least 3:1 contrast. Color or dimming alone MUST NOT carry a meaning.

#### Scenario: Reduced motion

- **WHEN** the owner opens a panel with reduced motion on
- **THEN** the panel is in its place in the first frame

#### Scenario: Increased contrast

- **WHEN** the app starts with increased contrast in Dark
- **THEN** the sidebar is solid, and every tile, card and panel has a visible edge

#### Scenario: Old data

- **WHEN** Macus stops answering
- **THEN** each greyed state also has a word and an icon that say it is old

### Requirement: Omacus keeps its layout

This layout SHALL apply to Macus only. Omacus MUST keep its sidebar, folding, Now page, header, appearance selector, wording, announcements and requests.

#### Scenario: Open Omacus

- **WHEN** the owner opens Omacus after this change
- **THEN** each page looks and reads as before in both appearances and at every size
