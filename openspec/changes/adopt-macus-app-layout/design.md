# Design

## Context

The owner approved mockups of the Macus app with invented data. The current code and data were compared with them at `fce8321`. Today `Workspace` in `crates/workspace-ui/src/lib.rs` holds every page of both products, and most views are methods on it. The Macus adapter reads the instance list only while the Instances page is open, because it compares the open page with one value.

A disposable trial of the frame, the sheet and the map on Apple Silicon with invented data gave these results. They guide the design and are not evidence for the finished app.

| Finding | What follows |
| --- | --- |
| The map kept 60 frames per second with 508 items | Draw the map live |
| The large illustration took about 0.8 s to draw the first time | Ship it as a ready-made picture |
| Moving dots cost about 10% of one core while visible | Nothing moves all the time |
| At 800 × 540 the map became hard to read below 85% | Fit never goes below 85% |
| A sheet opened while the app was in the background never appeared | No sheets. Questions stay inside the page |
| GPUI cannot blur content of its own window | Everything that floats is solid |

## Goals / Non-Goals

Make the Macus app look and work like the approved design, with every feature, fact, failure state and safeguard it has now. Leave clear places for approvals, tasks and agent activity. Let four people or agents build the pages at the same time.

Do not change Omacus. Do not add actions, stored settings or protocols. Do not show invented or empty parts.

## What can be built

| Part of the design | Now with the data we have | Small addition | Waits |
| --- | --- | --- | --- |
| Sidebar | Now, This Mac and its state | The instance list while the window is visible, for Projects. One read of agent access, for Agents | The count of requests |
| Now | Heading, ring, instances, notices | Ask again at once, for **Try Again** | Requests at the gate, tasks, "Earlier today", what an agent is doing |
| Setup | All of it, with the real figures | None | Approval by the owner when an agent connects |
| Project page | Name, type, status and image of each instance | None | Tasks, shared folders, the web address of a project |
| Details panel | Address, CPU, memory and detected agents of the selected instance | None | Internet access, who uses an instance |
| Map | Agents, this Mac, projects and instances, and what belongs to what | None | Lines from an agent to an instance, the network view |
| Find | Pages, projects, instances, agents and commands | None | Tasks and past events |
| History | Requests recorded by the gateway | None | Actions of agents and their proof |
| Settings | Appearance, agents, status of this Mac, installation check | A second window | Permissions, models, limits, Touch ID |

### What waits

For exOS: approvals and everything in the orchid color, tasks, reviews of changes, the history of actions, permissions, models, shared folders, limits and Touch ID.

For network data from Macus: the network view of the map, the names of networks, internet access, and the web address of a project. The live list has no networks, and the live reading gives addresses only for one open instance. Asking for the networks again and again would break the rule that the app does not poll. The right addition is a live topic with networks and addresses in Macus, and it needs a change of its own there first.

When one of these gets data, its own change adds it. The frame leaves these places: a count beside Now, a second section on Now, sections below the instances of a project, a switch in the title bar of Map and of History, and more tabs in Settings. Until then the app shows no switch with one choice, no empty section and no "coming soon".

## Decisions

### One frame, for Macus only

| Part | Rule |
| --- | --- |
| Main window | Opens at 1,280 × 820, the size of the approved screens, in the middle of the screen. If the area without menu bar and Dock is smaller, it opens at the largest size that fits. It never gets smaller than 800 × 540. Setup uses the same window. |
| Sidebar | 220 px wide, frosted as now. It starts below the window buttons, without a product name row. Rows are 32 px high. |
| Order | Now, Map, History, then **Projects**, then **Agents**. The list scrolls if it is long. |
| This Mac | Always visible at the bottom, with one word, icon and color for its state. Pressing it opens Settings on This Mac. |
| Title bar | 52 px high on the surface of the page. Title and subtitle at the left, controls in round groups at the right. It moves the window. |
| Find | A control with its shortcut at the right of the title bar on every page |

Remove the name row, because macOS shows the app's name in the menu bar. VoiceOver reads "Macus" as the name of the window and of the sidebar. The flat mark therefore leaves the sidebar on Macus and stays on Omacus.

**Projects** are the Incus projects that the instance list names, in alphabetical order. `default` is always there once a list has arrived, because new instances go there. A project without instances is not in the list, so the app cannot show it. The two projects that Macus keeps for Docker come last, because the app knows their names and offers no actions there, as now.

**Agents** are the agents of the owner that have access, by the names on Ready: Claude Code, Codex and Other MCP client. Access is all that Macus reports. The app never says that such an agent is connected, working or idle. An agent found inside an instance belongs to that instance and does not appear here. If no agent has access, or access is not known, the section is absent, and **Connect an agent** in the title bar of Now leads on.

The alternative was one layout for both products. Omacus has one page and other facts, so it keeps its own.

### Where everything goes

| Today | New place |
| --- | --- |
| Name row with the mark | Gone on Macus |
| Appearance switch on every page | Settings, General |
| This Mac and its connection | Bottom of the sidebar, as one state |
| Overview: heading, explanation and badge | Heading and sentence on Now |
| Overview: health, connection and freshness | Settings, This Mac |
| Overview and Connection: installation, target and last verified scope | Settings, This Mac |
| Upgrade phase and closed instance access | Notice on Now and on every project page, and in Settings, This Mac |
| Warning about the app's location | Notice on Now, and in Settings, This Mac |
| App installation and **Check installation** | Settings, This Mac |
| Inspect: View connection, View history | Gone. The sidebar has both. |
| "… is unavailable for this installation" | Notice on Now |
| Instances: table | Lists on Now, and the page of each project |
| Instances: Connect to workloads, what it allows, how to undo it, why it failed | Now, and Settings, This Mac |
| Instances: waiting, not current, empty, first 10,000 | Now and project pages |
| Instances: create, its progress and result | Button on `default` and on Now. Form and result on the page of `default`, and one line on Now. |
| Instances: progress and result of an action | The instance, its project page, and one line on Now |
| Instance: facts, start, stop, restart, confirmation | Details panel and instance page |
| Instance: detected agents, processes, process details, hidden values | Instance page. The panel gives the names of the agents. |
| Instance: terminal | Instance page. The panel has **Open terminal**. |
| Access history | History |
| Help menu, **Connect an Agent…** | The same, and on Now, in the sidebar and in Settings, Agents |
| Menu bar item and its shell notice | Unchanged |

### One status for Macus

Combine connection and health in one state, as Omacus does. The sidebar, Now and Settings take it from one place, so they never disagree.

| Observation | Sidebar | Heading on Now | Color |
| --- | --- | --- | --- |
| Connecting | Connecting | Looking for Macus | In progress |
| Live, ready | Ready | Macus is ready | Healthy |
| Live, starting | Starting | Macus is starting | In progress |
| Live, stopped | Stopped | Macus is stopped | Neutral |
| Live, failed | Failed | Macus has a problem | Failed |
| Stale, while the app checks again after it ended the connection itself | Connecting | Looking for Macus | In progress |
| Stale otherwise | Not answering | Macus isn’t answering | Stale |
| Offline | Not answering | Macus isn’t answering | Failed |
| Missing | Not set up | Macus isn’t set up here | Neutral |
| Denied | No access | Macus refused access | Failed |
| Incompatible | Wrong version | This app can’t read this version of Macus | Failed |
| Outdated | Update needed | Macus needs an update | Failed |
| Unsupported | Not available | This build can’t look for Macus | Neutral |

The sentence below the heading keeps today's explanation and the detail from the adapter. Settings still shows health, connection and freshness as three separate facts.

### Reading data

Replace the adapter's test of the open page with what is needed.

| Data | Read while |
| --- | --- |
| Runtime status | The main window or Settings is visible, or the menu item exists |
| Instance list | The main window is visible and the app has an identity. Every page has the sidebar, and it shows projects. |
| One instance | Its details panel or its page is shown. Still one at a time. |
| Access history | History is shown, as now |
| Agent access | Once after Macus first reports ready in a launch, and when the owner opens or uses Ready |

A shell, a form and a confirmation used to end in the adapter because the page changed. Now the view ends them when the owner leaves, through the calls that exist for it. The adapter still ends a confirmation and marks a reading as not current when the window is hidden, and it keeps the shell and the form.

Moving through tiles with the arrow keys must not join and leave a topic for each one. Join when the selection has rested for 300 ms.

**Try Again** makes the adapter try the connection now instead of at the end of its waiting time. It starts and changes nothing in Macus. It needs one counter beside the one that **Connect to workloads** uses.

The read of agent access runs the bundled helper with its existing `list` request. Today the app promises to run it for agents only when the owner opens Ready. The new rule allows one read for each launch, only after Macus reported ready, only while the window is visible and never during setup. It changes nothing and no failure of it is shown outside Settings. If the owner says no to this, **Agents** appears only after Ready was opened in that launch, and nothing else in the plan changes.

### Pages, covers and leaving

A place is Now, Map, History, one project, or one instance in a project. The app keeps one place, and Escape or Command-[ goes up one level: from an instance to its project, from any other place to Now. Escape first closes what is open on the page: Find, a small panel, the details panel, a filter or a selection.

Ready covers the page beside the sidebar when the owner opens it. The page stays below it with its shell, as now, and **Done** returns to it. In the first run, setup, Connect and Ready take the whole window, because there is nothing else to go to.

Leaving an instance with a used shell asks first, as now. The question also covers the sidebar, Find, the map, the menus and a link from Settings. If the owner keeps the shell, nothing moves.

If a project's last instance goes while its page is open, the page stays and says so. If access to workloads ends or the installation changes, the app goes to Now, where the reason is.

### Settings in its own window

One window of 720 × 640, at least 600 × 480, with a title and three tabs. The area of the title and tabs has the material of the sidebar, and the content below is solid.

| Tab | Content |
| --- | --- |
| General | Appearance: System, Light, Dark. A line says that it returns to System at the next launch. |
| Agents | Each agent with its access and its end, **Manage…**, or **Connect…** for one without access, which opens Ready for it in the main window, and **Connect an Agent…** |
| This Mac | State and explanation, health, connection, freshness, installation, target, scope, upgrade phase, access to workloads with **Connect to workloads**, and App installation with **Check installation** |

Opening it again brings the same window forward. Both windows read the same state and the same appearance. A change in the state is announced once, by the window that is in front.

The app quits today when its last window closes. Settings must not keep it alive: closing the main window without a menu item closes Settings and quits, after the question about a shell. With a menu item, closing the main window hides the app as now. Settings never opens during setup.

### Now

The ring stands for this Mac's Linux system. Instances are inside it and agents with access are outside, at the gate.

| Situation | Sentence and main button |
| --- | --- |
| Connected to workloads, some running | "4 of 5 instances are running." No main button. |
| Connected, none running | "None of your 3 instances is running." |
| Connected, no instances | Heading "Nothing here yet". "Create an instance, or connect an agent and let it create one." **Create instance** |
| Not connected to workloads | "Connect the app to see your instances." What that allows is on the page. **Connect to workloads** |
| Waiting for the first list | "Waiting for your instances." |
| List not current | The reason, in today's words |
| Not answering, with last known instances | "This is what it looked like at 10:48. Work may still be going on inside." **Try Again** |
| Any other state | Today's explanation, and **Try Again** if trying can help |

The mockup says "All quiet", "Nothing needs you" and "nobody is working in them". The app does not know any of these, so it does not say them.

When Macus does not answer, the picture and the lists turn grey, and each state reads "Running at 10:48" with the clock icon. A missing time leaves out "at 10:48".

The picture has five places inside and three outside. When Now opens, running instances get the first places, then the order of the list decides. After that an instance keeps its place until it is deleted or the owner leaves Now, so nothing jumps. If there are more, a label "12 more" leads to the list. A place shows a container or a virtual machine, running or not, and never an agent's logo or a guess about the software in it.

| Main area | Layout |
| --- | --- |
| 1,000 px wide or more, as at 1,280 × 820 | As in the mockup, with the dots 20 px apart behind the picture: picture 1,060 × 590, heading over its top left corner, two lists below |
| Less, as at 960 × 640 | Heading above, picture scaled to the width, one list below the other |
| Less than 620 px, as at 800 × 540 | The same without name labels in the picture |

In a wide window the heading also stands above the picture if its text does not fit beside the ring, or if the page first explains access to workloads. The main button then stays in view. Text that is scrolled ends at the bar, and only the dots reach behind it.

Without an answer from Macus, or with a list that is not current, the picture is grey and the orb rests. While Macus starts, the ring is empty and the orb thinks. A label gives the state in the words of the list. In a small window it leaves out the time, which the heading and the list have.

The orb stays at least 96 px wide. Below that the design rules ask for the flat mark, so the picture never gets that small. The page scrolls.

The lists hold everything the picture holds, and more: every instance with its project, and every agent with its access. They are the way in for the keyboard and for VoiceOver. VoiceOver reads the picture as one image with a summary, and Tab skips it. A click in the picture opens the same small panel as the row: the facts of the list and **Show in shop**, or the access of the agent and **Manage…**. The small panel does not read the instance.

The panel opens below what it is about, or above or beside it if there is no room, and stays inside the page. The button that leads on has the focus. Escape, a press beside the panel and Tab beyond its last control close it. With old data its first line is called "Last known". It closes with its instance or agent, and the list then has the focus. **Show in shop** opens the project with that instance selected and its details beside the others, as a click on its tile does.

### Setup

All four steps use the page of the mockup: the picture above, a heading, one sentence and one main button below. The content keeps the measures of the approved 880 × 640 page and stands in the middle of the window. The material of the sidebar fills the window behind it. Text on it has the full text color, and figures, steps and failures stand on solid cards. At 960 × 640 the picture is 560 × 350. At 800 × 540, and on steps with more text, it gets smaller and then leaves, so that the text and the buttons never have to.

| Step | Layout | Kept from today |
| --- | --- | --- |
| Welcome | "A safe place for your agents". **Set up this Mac** starts the check and changes nothing. | No program runs before the press |
| Review | New in this look. The figures and every step stay in view, and **Set Up** starts. | Download, processors, memory, disk, folder, steps and changed plans |
| Setting up | Heading for the current step, the bar, time left, and five short marks: Downloaded, Checked, Disk ready, Starting, Gate | All eight stages with times and bytes, under **Show all steps**. A failure opens them. |
| Answers instead of setup | Heading, reason and buttons without a picture | Every variant, Copy Diagnostics, Check Again, Continue |
| Connect | "Let the app in" with today's explanation | Every failure, how to undo it, Not Now |
| Ready | "It's yours. Let someone in." with the command, the agent tabs and **Allow changes** | Every state of access, Try Again, Remove Access |

The five marks group the stages like this: checks and download, verification, preparation with services and machine, which creates the disks, first boot, and readiness.

The mockup shows a size and a time on Welcome. The app does not know them before the check, so Welcome says "You see the size and every change first. No account needed." The review shows the real figures. The mockup has no review, but a person must see the changes before they are made.

The mockup says that the owner approves the agent first. That needs exOS, so Ready does not say it.

### Project and instance pages

Two controls switch between pictures and the list. The choice holds until the app quits. Tiles are 188 px wide and 216 px high, with 2 px between them. The list is today's table without the project column. Both show the same instances in the same order and keep one selection. Only visible rows are drawn.

No tile has a rectangle behind it. A flat platform with round corners lies on the ground under the picture instead, in the same projection. It is the outline of the plinth, 1.3 times as large, so it shows on every side. Name and state stay below it without a background.

| State | Platform |
| --- | --- |
| Under the pointer | Filled with `hover` |
| Selected | Filled with `selected`, with a line of 1.6 px in `focus` |
| Keyboard focus, selected or not | A second line around it, 1.4 times the plinth, 2.4 px in `focus` |
| Increased contrast | A line of 1 px in the stronger `line` color under every tile that is not selected. The others stay as above. |

The whole tile can be pressed, name and state included. The picture, its platform and the line of the focus stay inside the tile, clear of the heading and the next tile.

Selecting an instance opens its details panel, 288 px wide, at the right. The tiles use the width that is left, at least one column. Pressing Return, a double click or **Open** opens the instance page.

| Place | Content |
| --- | --- |
| Details panel | Name, state, type, image, address, CPU, memory, names of the detected agents, **Open**, **Open terminal**, and the actions that fit now |
| Instance page, Details | Today's page: all facts, agents, processes, process details and the note about reading an instance |
| Instance page, Terminal | Today's terminal. **Open terminal** leads here, and the shell still opens only with **Open shell**. |

A confirmation takes the place of the buttons where the owner pressed, and its rules do not change. On the instance page the buttons are in the title bar, so there it is a dialog over the page. There are no start and stop controls on tiles, rows, Now, the map or in Find. All of these open the instance.

**Create instance** is on the page of `default`, because the form creates there. The form takes the place of the page's content, as now. Progress and result stay on that page and as one line on Now.

A page that opens an instance panel counts as showing it, so the live reading of one instance and its limits do not change.

### Map

Draw four columns from left to right: agents with access, this Mac, projects, and instances. A line from an agent means that it has access. A line from this Mac or a project means that the next item is inside it. A legend says so. No line means traffic, use or work.

The map in the mockup has a view of agents and a view of networks. Both need data that is not there, so Map has one view and no switch.

Cards are 172 × 54 px on a grid of dots 20 px apart. The map drags, scrolls and zooms from 60% to 250%. It opens at the size that fits, but never below 85%. A press on the percentage fits it again. A project shows its first 100 instances and then one card with the number of the rest, which opens the project page.

Tab enters the map once. Arrow keys follow the lines and the columns and bring the card into view, Return opens its panel, and plus, minus and zero zoom. VoiceOver reads each card with its name, state and what it belongs to, column by column. The panel at the bottom right gives the facts of the list and a button to open the item.

### Find

Command-K opens a solid panel 560 px wide over the page. It searches names that the app already has: pages, projects, instances with their project, agents, and the commands Create instance, Connect an Agent, Settings and the settings of This Mac. It sends nothing and reads nothing new. It never searches requests, processes, folders of agents or terminal text.

It shows at most 50 results and says how many more there are. A result that is not current is marked. The arrow keys move, Return opens, Escape closes and returns the focus.

Inside the terminal Command-K already clears the text, as in the Terminal app of macOS. It keeps doing so while the terminal has the focus. Find is then in the title bar and in the View menu.

### History

Keep the reader, its limits, filter, source labels and gap marker. The filter moves to the title bar. A selected request opens a details panel in place of the line above the table. Rows are grouped by day, with the newest request first as in the approved screen. The subtitle says "Requests recorded on this Mac", so nobody takes it for the history of what agents did.

### Pictures and orb

| Files | Size each | Use |
| --- | --- | --- |
| `pictures/orb.png` | 1,204 × 372, 227 KB | The orb at rest, awake and thinking, the same in both appearances |
| `pictures/ring-light.png`, `-dark.png` | 1,588 × 1,640, up to 178 KB | Floor and ring of Now |
| `pictures/parts-light.png`, `-dark.png` | 1,204 × 1,354, up to 271 KB | Containers and virtual machines in each state, plinths, laptops, roads and the gate, for Now and tiles |
| `pictures/past-light.png`, `-dark.png` | 1,588 × 2,368, up to 442 KB | All of these in gray, for what was last known |
| `pictures/setup-light.png`, `-dark.png` | 1,204 × 2,072, up to 229 KB | The ring of setup and what stands in it, for Setup, Connect and Ready |

These nine files are sheets with several drawings at the pixels of a 2× screen. The app takes each drawing from its sheet, so the picture fits any number of instances without a file for each. All files together must stay below 4 MB.

`scripts/artwork.py` draws the sheets in this repository, with the colors in `tokens.json` and the orb files of `upmaru/design`. That repository exports no pictures for them. The shapes are code and began as the drawings of the public website. The virtual machine is a new drawing. `scripts/copy-design.py` copies `orb-rest.svg`, `orb-awake.svg` and `orb-think.svg` from v0.5.0, like the mark, and records them in `design.json`. They have the oval eyes that replaced the upright bars of the mockup, and are not embedded. `pictures.json` records the digest of every source and every sheet, and a test fails when they do not belong together. The app checks the size of a sheet when it decodes it.

The orb rests while Macus does not answer or is stopped, thinks while Macus starts or setup runs, and is awake when Macus is ready. The poses `look` and `ask` are not shipped. The app ships the orb as a PNG and scales it, so it never draws the SVG.

Roads between places and the labels are drawn by the app, so they fit the real instances.

The pictures and the orb identify Upmaru products. `assets/NOTICE` says so for them too. They bring no third-party license. Logos of Claude, Codex or others are not included. Their names are, with the neutral icon `bot`.

`scripts/candidate.py` lists every picture by path, and every new icon. Its test finds icons by the names that views use. Four tracks would all have to edit that list, so all icons get names in one file, `icons.rs`, in the first step. The [candidate guide](../../../docs/candidates.md) gives the number of files and is corrected with the list.

### Access for everyone

- Every function works with the keyboard. Tab visits the sidebar once, then the title bar, then the page. Arrow keys move inside the sidebar, lists, tiles and the map.
- The menus hold Settings (⌘,), Now (⌘1), Map (⌘2), History (⌘3), Find (⌘K), Connect an Agent… and Quit.
- Every page has one level 1 heading and one live region. A change is announced once. Percentages, times and moving through the map are not.
- Reduce motion, as GPUI Kit reads it at launch, shows every final state at once. Otherwise a panel may take 200 ms and a control 120 ms. Nothing blinks, circles or flows, so the app does no work while nothing changes.
- With reduce transparency or increase contrast the sidebar, the page of setup and the title area of Settings are solid. What floats is always solid. With increase contrast every card and panel gets the stronger border, and every tile the outline of its platform.
- States have a word and an icon. The grey of old data is never the only sign.
- Long names end in an ellipsis. The full name is in the panel and is read by VoiceOver.

### What stays the same on Omacus

Its sidebar with the name row, folding, Now, appearance switch, words, sizes and announcements. It lists the new files in its candidate, because both products share one list. Omacus updates its own list when it takes a new candidate. The frame step proves this with rendered Omacus pages before and after, which must be identical.

## Build order and files

The frame comes first, in small pull requests that each leave a working app. Two parts need no frame and are built beside it: the artwork, and the canvas of the map. Until the frame can use them, only the review app shows them. The old pages stay reachable until task 1.7 replaces them.

After the frame, each page is its own view with a narrow connection to the frame: it receives the current facts, asks to go to a place, and gives its title, its title bar controls, its announcement and the controls that can take the focus. `page.rs` holds that connection, and the [guide for pages](../../../docs/workspace/README.md) explains it. A track may change only the files in its row and its own section of `tasks.md`.

| Track | `crates/workspace-ui/src` | Review app and guide |
| --- | --- | --- |
| Frame | `lib.rs`, `workspace.rs`, `page.rs`, `cover.rs`, `place.rs`, `status.rs`, `panel.rs`, `parts.rs`, `rows.rs`, `scroll.rs`, `access.rs`, `icons.rs`, `sidebar.rs`, `titlebar.rs`, `settings.rs`, `settings/`, `installation.rs`, `appearance.rs`, `theme.rs`, `assets.rs`, `mark.rs`, `fonts.rs`, `omacus.rs`, `navigation.rs`, `tests.rs` | `main.rs`, `sample.rs`, `omacus.rs`, `scenes/settings.rs`, `examples/`, `docs/overview.md`, `docs/workspace/README.md`, `docs/workspace/settings.md` |
| Artwork, beside the frame | `scene/`: ring, orb, instances and setup scenes | Its scenes, the picture files and their entries in `scripts/candidate.py` |
| Now | `now.rs`, `now/` | `scenes/now.rs`, `docs/workspace/now.md` |
| Setup | `setup.rs`, `setup/`, `connect.rs`, `ready.rs`, `ready/`, `step.rs` | `scenes/setup.rs`, `scenes/ready.rs`, `docs/workspace/setup.md` |
| Projects | `project.rs`, `project/`, `instances.rs`, `instance.rs`, `instance/`, `actions.rs`, `creation.rs`, `shell.rs` | `scenes/projects.rs`, `scenes/actions.rs`, `scenes/creation.rs`, `scenes/shell.rs`, `docs/workspace/projects.md` |
| Map, Find and History | `map.rs`, `map/`, `find.rs`, `find/`, `history.rs` | `scenes/map.rs`, `scenes/find.rs`, `scenes/history.rs`, `docs/workspace/map.md` |

`panel.rs` keeps the badges and fact lists that Omacus shares. `access.rs` holds the words about access to workloads, about a list that is not current and about the access of agents. Now, Settings, the map, Connect, Ready and the project pages need them. `cover.rs` decides when Connect and Ready lie over the pages, and those two draw only themselves. Now shows the line about a running action or creation that the Projects view hands to the frame, so it does not need the files of that track.

Each `*_tests.rs` file belongs to the track of the file it tests. The test of the focus rings has one file for each track in `crates/workspace-ui/tests/focus/`: `now.rs`, `setup.rs`, `projects.rs` and `history.rs`. The other assets and `scripts`, the `Cargo` files, `crates/observation`, `crates/macus` and `crates/desktop` belong to the frame. A track that needs something there stops and asks for a frame pull request of its own.

`now.rs` belongs to Omacus today. The frame renames it to `omacus.rs` first. The canvas of the map starts beside the frame in `map/`. `map.rs` and `find.rs` start as small files that say "not ready", and the sidebar, title bar and menus leave out what is not ready. So the Map track can switch its pages on without touching the frame.

Three open pull requests touch neighboring files. One changes the review app for Omarchy themes, and the step that splits the review app starts after it is merged or closed. The other two prepare another terminal engine. They work beside `crates/terminal` and change `scripts/check-isolation.py`, which only the frame changes here. Only the Projects track may adapt `shell.rs` to a new engine.

## Matching the approved design

The design is the reference, not a suggestion. Each task with a visible result names the approved screens it matches. The mockup is private, so they are named by what they show.

| Tasks | Approved screens |
| --- | --- |
| 1.6 | The Settings window with its tabs under the title and rows in rounded groups |
| 1.7 | The sidebar and title bar, as on every screen, in Light and Dark |
| 1.3, 2.1 to 2.4 | Now with a request, Now when all is quiet, Now when Macus does not answer, and the small panel of an instance |
| 1.3, 3.1 to 3.4 | Welcome, Setting up and Ready |
| 4.1 to 4.5 | The page of a project with one instance selected, in Light and Dark. The page of an instance, with its details and with an open shell, in Light and Dark, approved on 29 December 2026. |
| 5.1, 5.2 | The map of agents, in Light and Dark. The map of the network gives only its controls and its panel. |
| 5.3 | Find over the page Now |
| 5.4 | History with one entry selected |

Such a task is done only when its pictures in Light and Dark were compared with those screens. Compare at 1,280 × 820 first, because the screens were drawn for that size. Then compare at 960 × 640 and 800 × 540. For setup, compare the content with the approved 880 × 640 page. For Settings, compare its own window at 720 × 640 and 600 × 480. The pull request shows the pictures, lists every difference, small ones too, and gives the reason for each. A difference that is not in the list below needs the owner's agreement.

Some parts have no approved screen: the review before setup, Connect, the tabs General, Agents and This Mac, the list of a project, the instance page and the terminal in other states than the approved ones, the form for a new instance, and the pages at 960 × 640 and 800 × 540. They use the parts of the nearest approved screen, and their pull request shows them to the owner as new. A later feature that needs a screen or a part that the design does not cover gets its look agreed with the owner before it is built.

## Differences from the mockup

| Mockup | App |
| --- | --- |
| "All quiet. Nothing needs you." | "Macus is ready", and how many instances run |
| Requests, tasks, today's events, agents at work | Absent until exOS supplies them |
| This Mac opens a choice of machines | It opens Settings on This Mac, without the arrows |
| Agents and Network on the map | One map of what belongs together |
| Five fixed instances, one drawn as a database | Up to five real ones, drawn as container or virtual machine |
| Logos of the agents | Names with a neutral icon |
| Orb with upright eyes that blinks, moving dots | Orb with oval eyes, still |
| Frosted panels and map controls inside the window | Solid |
| Setup in a window of 880 × 640 | The same content in the middle of the main window, which opens at 1,280 × 820 if the screen has room |
| Setup without a review, with a fixed size and time | A review with the real figures |
| Settings with Permissions, Agents, Models and This Mac | General, Agents and This Mac |
| Tasks, shared folders and web address in a project | Absent |
| Rectangle behind a selected instance in a project | A flat platform on the ground under its picture, agreed with the owner |
| Pictures in a project that reach over the heading, with the name close below | Clear of the heading, 4% larger, and the name 10 px lower, so that the platform has room |
| Type and image of an instance in one line | Two rows, because an image can have a long name |
| Internet, or who uses an instance, in its details | Address, CPU, memory and the names of the agents found in it |
| Rounded figures, as in "12% of 2" and "1.2 of 2 GiB" | "12.4% of 4 CPUs" and "438 MiB of 2 GiB", as on the instance page. More addresses are counted, as in "1 more". |
| **Open terminal** and **Open task** in the details | **Open terminal** and **Open**, with the actions that fit now in a second row |
| Nothing below the instances of a project | A line that says where start and stop are, and that `incus` makes other changes |
| Title bar of an instance without Find | With Find at the right, as on every page |
| Lines of the terminal 20 px high | 18 px, so that more of them fit |
| Lines on the map for work, waiting, a refusal and a stop that nobody confirmed, from an agent to an instance | "Allowed", "Contains", "Creating", "Last known" and "Not working". This Mac and the projects stand between agents and instances. |
| Map that opens at 100% | At 85% to 100%, so that more of it fits |
| Open card on the map in the color of its state | The same if its card has a color, such as an instance that failed. Gray with a dark edge for the others, because running and stopped have no color on the map and blue is the focus. |
| Panel on the map with **Review request**, or **Open task** and **Show in shop** | One button that opens the item |
| Lines on the map that reach the card | The same, but they stop before the focus ring while the keyboard shows it |
| Find 600 px wide, also with tasks, a terminal, addresses, requests and what happened | 560 px, with names and commands that the app has |
| Find says what an agent does in an instance | Project and state, or "last known" |
| History of actions with proof | Requests recorded by the gateway |
| "Search history" without Find in the title bar of History | "Filter requests" beside Find, which every page has |
| Agent, reason and outcome in words for each entry of History | Method and path, how it came in, what became of it, and the HTTP status |
| Times without seconds in History | With seconds, because many requests share a minute |
| A closing sentence about agents below History | A line above the list with the source and the number of requests |
| Colored gradient over the sidebar, setup and the title area of Settings | The material of macOS, which shows what is behind the window |
| Plus on Now connects an agent | The same, and **Create instance** when there are none |
| Orb at rest on Now when all is quiet | Awake. It rests while Macus is stopped or does not answer, and with a list that is not current. |
| "This Mac" or "Idle" below an agent on Now | Its access, "Changes" or "Look only" |
| Ring that fades out behind the heading on Now | Whole. The text ends before it. |
| Lists of tasks and events on Now | Instances and Agents. With old data their names are gray, and the agents are called "last known". |
| Amber cube for a stop that nobody confirmed | Absent, because the app cannot know it |
| "Try again" | "Try Again", with the capitals of macOS |
| Small panel with work, use, shared folders and **Open task** | The facts of the list and **Show in shop**, or the access of an agent and **Manage…**. With old data the first fact is called "Last known". |
| Small panel that opens from a label, at different distances | Directly below what it is about, or above or beside it. Rows and drawings open it too. Its button has the focus, or **Close** without one. |

## Choices for the owner

The plan uses the recommendation in each case. Another answer changes only the tasks named.

1. **May the app look up once at each start which agents have access?** It reads and changes nothing, but today the app promises to ask only when Ready is opened. Recommended: yes. Otherwise the Agents part of the sidebar is empty until Ready was opened. Task 1.4.
2. **May the app show the Claude and Codex logos?** They belong to other companies. Recommended: use names with a neutral icon now, and add logos after their terms are checked. Task 1.3.
3. **Is a map without networks and agent activity worth having now?** It shows agents, projects and instances, and what belongs to what. Recommended: yes, because it is true and useful with many instances. Otherwise Map stays out of the sidebar until there is network data. Tasks 5.1 and 5.2.
4. **Should the app remember Light or Dark after it quits?** It does not today, and a Settings window makes that more surprising. Recommended: yes, as a small change after this one, because the app stores no settings yet.

## Risks / Trade-offs

- **The first split moves much code.** Do it without a visible change, and compare rendered pages of both products before and after.
- **The list is now read whenever the window is visible.** It is one live topic that the server already sends for the Instances page. A hidden window still reads nothing.
- **Shells and forms end in the view instead of the adapter.** Keep the adapter's tests and add one for every way to leave: sidebar, Find, map, menu, Settings, removed access and another installation.
- **Pictures add up to 4 MB** to an executable of about 35 MB. The build prints the size.
- **Two windows can disagree.** They share one state, and a test changes it while both are open.
- **Tracks meet in the frame.** The frame ends with a sample page that proves a track can work without changing the frame.

## Migration Plan

1. Merge the frame step by step. Every step passes the checks for both products.
2. Build the four tracks. They can merge in any order. Until a track is merged, its page has today's look inside the new frame.
3. Finish with the joint checks and remove what nothing uses.
4. Macus then takes one new candidate. Its list of files, its pin and the notices change in one pull request, as the [candidate guide](../../../docs/candidates.md#update-macus) describes.
5. To roll back, Macus returns to its previous pin and list. Nothing that the app stores changes, so an older app works with the same Macus.
