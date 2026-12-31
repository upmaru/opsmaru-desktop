# Map, Find and History

Three ways to look around in Macus. The map shows what belongs together, Find leads anywhere by name, and History lists the requests that the gateway recorded. They say only what the app knows. The app is not told what an agent is doing, so none of them says it.

[`map::MapPage`](../../crates/workspace-ui/src/map/page.rs) and [`history::History`](../../crates/workspace-ui/src/history.rs) are [pages of the workspace](README.md). [`find::Find`](../../crates/workspace-ui/src/find.rs) lies over a page.

## Map

Four columns, from left to right: the agents with access, this computer, the projects and their instances. No line joins an agent and an instance. A legend at the top left names the kinds of lines that are on the map:

| Line | Meaning |
| --- | --- |
| **Allowed** | The agent has access |
| **Contains** | The project is on this computer, or the instance is in the project |
| **Creating** | This app is having the instance created |
| **Last known**, dashed | The access or the list is not current |
| **Not working**, dashed | The agent cannot connect with the token it has, but an earlier token still works |

A click on a card opens a panel at the bottom right with its facts and one button.

| Card | Button of its panel |
| --- | --- |
| This computer | **Open settings**, on its tab. Not there if the app has no Settings. |
| An agent | **Manage access**, in Ready |
| A project, or "20 more" | **Open project** |
| An instance | **Open instance** |

- **Places.** An item keeps its place until it is gone or you leave the map, so nothing moves when the list changes. A new item takes a free place or one below the others. If the item with the keyboard goes away, its project gets the keyboard and comes into view, or this computer if the project is gone too.
- **Order.** Projects have the order of the sidebar.
- **Large projects.** The map shows the first 100 instances of a project, then one card with the number of the others.
- **Size.** The map opens at the size that fits, from 85% to 100%. In a small window a part of it is outside the view. It fits again when the window changes, until you move or zoom it.

| What to do | How |
| --- | --- |
| Move the map | Drag it, or scroll on a trackpad |
| Zoom, from 60% to 250% | Pinch, turn a mouse wheel, scroll with Command, or use the controls at the bottom left |
| Fit the map again | Press the percentage |

A line of text says why instances are missing or old:

| Situation | Text |
| --- | --- |
| No access to workloads | "Connect to workloads to see instances. The button is on Now" |
| Access failed | "This app could not get access to instances" |
| Waiting for the first list | "Waiting for the list of instances" |
| Nothing there | "No instances yet" |
| More instances than the app reads | "Only the first 10,000 instances are here" |
| The list is not current | "Last known", with the reason. The cards say it too, with a clock icon. |
| Macus does not answer and no list was seen | Nothing more. The card of this computer says what is wrong. |

### Keys on the map

| Key | What it does |
| --- | --- |
| Tab | To the map, then to the button of an open panel and to the three zoom controls. The map is one stop. |
| Arrows | Go to the item in that direction. At an edge the item stays and comes back into view. |
| Home, End | Go to the first or last item |
| Return | Open the panel, then what its button opens |
| Space | Open or close the panel |
| Escape | Close the panel, also from the sidebar. Without a panel it goes back to Now. |
| Shift and arrows | Move the map |
| + and −, 0 | Zoom, or fit the map |

A screen reader gets the items column by column, then each connection as a sentence, and reads the item that you move to. The page itself speaks only when a panel opens or its facts change, and when there is something new about the whole map, such as a lost connection.

## Find

Command-K, the button in the title bar and the View menu open Find over the page. It finds pages, projects, instances, agents with access, and the commands that can be used now: Create instance, Connect an agent, Settings and the settings of this computer. It has only names that the app already knows. Typing sends nothing and reads nothing.

- **Without text** it lists pages, projects, agents and commands, but no instances.
- **Order.** The whole name comes first, then names that begin with the text, then names that contain it. Last come those where each word is in the name or, for an instance, in its project. Places and commands stay in groups, and the group with the better first result is on top.
- **Limits.** 256 characters and 50 results, with the number of the others below, such as "250 more".
- **Changes.** The chosen result stays the same item when the list changes. If it moves in the list, it stays in view. If it goes away, a line at the top says so, the list goes there, and Return opens nothing.
- **Old or missing instances.** An instance from an old list says "last known". Without a list, Find says why instances cannot be searched.
- **Questions.** Find leads on by the rules of the sidebar, so leaving a used shell asks first. A confirmation in the details of an instance stays below Find, and ends without sending anything when the owner chooses another place. Find does not open while a dialog asks something, such as the confirmation on the page of an instance.

| Key | What it does |
| --- | --- |
| Up, Down | Choose a result |
| Return | Open the chosen result |
| Escape, or a press outside | Close, and give the focus back |

The focus stays in the field, and a screen reader hears the chosen result with its place in the list. If what had the focus before is gone, the page gets it. That is so for the small panel on [Now](now.md#lists-and-small-panel), which closes when Find opens.

While the terminal has the focus, Command-K clears it, as in other terminals. The question before a paste takes Command-K too and does nothing. Find is then in the title bar and in the View menu.

## History

In the product, History shows gateway requests alone. The switch between lists appears only in the [offline review app](#actions-in-the-review-app), which uses invented data.

### Gateway requests

History lists the requests that the gateway recorded on this Mac. [The Mac app](../macus.md) explains where they come from and what each source above the list means. Omacus has the same view with the filter on the page, because it has no title bar.

- **Order.** The newest request is first. At the top, new requests appear above the others. Further down they do not move what you read. A record that is full drops its oldest requests, which are at the bottom.
- **Days.** Requests that follow each other on one day share a heading: Today, Yesterday or the date. Days and times are those of this computer. If a clock was set back, a day can come twice. A time that cannot be read is below "Unknown day".
- **A row** has the time, the method and path, how the request came in, what became of it, and its status. A status of 400 or more is red.
- **Lost records.** A warning such as "3 dropped before this was recorded" names what is missing. That is older than the request, so it would stand below it.
- **The filter** searches the fields of the record, such as the recorded time, the path and the status, in any letter case.
- **The details** open beside the list when you select a request. They have the whole record, with the time as it was recorded. **Copy record** puts it on the clipboard as text.
- **Changes.** The selected request stays the same one while others come and go. If it leaves the results, the details close, and the focus goes to the list if it was in them.

| Key | What it does |
| --- | --- |
| Tab | From the filter to Find, the list and then **Copy record**. The list is one stop. |
| Up, Down | Select a request, also from the filter |
| Page Up, Page Down, Home, End | The same in the list, by a page or to an end |
| Escape | Close the details, then clear the filter, then go to Now |

The app exposes the selection and its position to a screen reader, such as “Selected request 1 of 12”. The first is the one at the top.

### Actions in the review app

In the [offline design review](../../README.md#offline-design-review), choose **Actions** in the toolbar. History opens with the focus in **Search history**. Each list keeps its own filter and selection. Choose **Gateway requests** in the title bar, then press Tab to reach **Filter requests**. Choose **Actions** to return to your earlier search and selection.

The newest action comes first. Dates and times are local to this computer. Some requests have no project name. Select a row to see when the agent asked and what happened next. **Copy record** copies the details and record ID as text.

- **Denied** tells you whether you said no or your settings ruled out the request. **Expired** means time ran out.
- **Refused** means there was no room. Nobody was asked. It never counts as waiting or opens a card. The details suggest stopping or deleting a container or giving Macus more memory.
- **Approved** shows when you said yes. The result is still outstanding. **Done** and **Failed** show when the approved request succeeded or failed.

| Key | What it does |
| --- | --- |
| Up Arrow, Down Arrow | Select the previous or next action from **Search history** or the list. With no selection, either key selects the first result. |
| Page Up, Page Down | In the list, move the selection by a page. With no selection, start at the first result. |
| Home, End | In the list, select the first or last result. |
| Escape | Close the details. If they are already closed, clear the search and focus **Search history**. If the search is also empty, go to Now. |

Use **Next scenario** to cycle through the [five examples](../../crates/design-review/src/history.rs).

| Example | What to try |
| --- | --- |
| **ActionsRefused** | Open the details of **Create load-test in shop**. Claude Code wanted 4 GiB of memory and 2 GiB were left. |
| **ActionsWithoutAmounts** | Find the same refusal with the reason alone. History shows the amounts only when it has both readings. |
| **ActionsMissing** | Select **Open ci** to see a gap before it. Search for `shop`. A warning stays visible even when the search hides the gap. Clear the search to see where it is. |
| **ActionsNewer** | Choose **Read again** to add **Join ci** at the top. The focus returns to **Search history**. |
| **ActionsMany** | Search 50,000 actions. A new search starts at the top and brings the selected action into view if it still matches. |

Further down the list, **Read again** and a change of time zone keep the first visible action in place, even when you selected a different one. At the top you see the newest matching action. The list keeps up to 50,000 entries. Leaving or hiding History, switching to another installation or losing access cancels the search and clears the details.

After you pause typing, the app exposes the result count, including zero, and any hidden gap to a screen reader. When you move the selection from the filter or list, the app gives its position, such as “Selected action 1 of 3”. Each step in the details has an accessible label with the event and its local time.

#### Differences from the approved picture

- The subtitle and a note that stays below the list explain its scope. It covers requests for projects and containers only.
- The sidebar, Find button, generic agent icon and status labels match the rest of the workspace. Below 960 px with details open, the time moves above the status and the agent icon gives way to text. The warning icon for a gap stays. Long lines end in an ellipsis and the panel keeps the details.
- History leaves out the memory total and the settings button. The sample supplies no overall allowance and has no memory settings page. The app uses only the amounts it receives.
- The **Done** line ends with “You approved.” to fit at 960 px with the details open. In **ActionsMissing**, the owner answers one minute before the one-day deadline. When the steps fall on different local dates, each date and time sits below its step to fit at 800 px. On the same day, times stay beside the steps.

## For developers

| File | What it has |
| --- | --- |
| `map/page.rs` | The page. It turns the facts of the frame into those of the map, and an item into a place to go to. |
| `map/agents.rs` | Every item, line and word on the map. Nothing is drawn here. |
| `map/layout.rs`, `camera.rs`, `canvas.rs` | Where items are, which part is in view, and the dots and lines |
| `find/search.rs` | What Find can lead to, and what fits the text |
| `history/days.rs` | Headings and times of this computer |
| `history/lines.rs` | A list that draws only the rows in view, also with 50,000 requests |

- **Map.** The page passes its facts on only when something on the map changed, because arranging a long list takes time. Nothing moves by itself, so the map needs no timer. `found` holds agents that were detected inside an opened instance, and the page leaves it empty.
- **History.** The record and the search have the oldest request first. `Newest` turns that round, and every position on the page is one in there. Every minute the page looks whether the day or the time zone changed. A new time zone can take some minutes more, because the time library keeps it for a while.
- **Command-K.** [`menus.rs`](../../crates/desktop/src/menus.rs) binds the keys, and its test uses the real terminal. macOS gives the keys to the window first and to the menu only if nothing in the window handles them. That is why the question before a paste has to take them.

To write pictures of all three with invented data in Light and Dark, without opening a window:

```sh
TZ=UTC cargo run --locked -p design-review --example map -- target/map
```

### Speed

[The speed of all pages](README.md#speed) has the numbers for the map, Find and History.

### Not tried yet

VoiceOver and Orca, a pinch on a real trackpad, and a real Macus. The pictures leave out the material behind the sidebar and the window controls. A test has no real window or menu, so these need the packaged app:

- [ ] Press Command-K in an open shell. The shell is cleared and Find stays closed.
- [ ] Do the same at the question before a paste. Nothing changes.
- [ ] View > Find shows ⌘K, and opens Find also while the terminal has the focus.

### No map of the network yet

The app has no data for one. It knows only the addresses of the instance that is open. The live channel has no topic about networks. A map needs, with live changes:

- the networks of each project, with name, type, subnet, gateway and state;
- for every instance, which networks it is on and its address in each;
- what may go in and out: address translation, access rules and isolation;
- the names and ports that are open on this computer, and the instance behind each.
