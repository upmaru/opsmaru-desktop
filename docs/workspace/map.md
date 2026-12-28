# Map, Find and History

The page shows which agents may use the instances on this computer, the projects and their instances. [`MapPage`](../../crates/workspace-ui/src/map/page.rs) connects it to the frame, and [`Map`](../../crates/workspace-ui/src/map.rs) is the view.

## How it fits together

- The frame gives the page its facts for every drawing. The page passes them to the map only when something on it changed, because arranging a long list takes time.
- `map::Facts` has only what the app already knows: the state of Macus, the agents with their access, and the list of instances. The word, color and icon of this computer come from `status`, so they are the same as in the sidebar.
- `found` holds agents that were detected inside an opened instance. The page leaves it empty.
- The page arranges the map anew when the owner comes to it.
- The map lies behind the title bar and keeps its legend and cards below it when it opens.

| Card | Its button |
| --- | --- |
| This computer | Opens Settings on This Mac. Without Settings there is no button. |
| An agent | Opens Ready, where its access is managed |
| A project, or the number of instances not shown | Opens the project |
| An instance | Opens the instance |

- **Places.** An item keeps its place until it is gone or `tidy` is called. New items take a free place or one below the others.
- **Order.** Projects have the order of the sidebar.
- **Still.** Nothing on the map moves by itself, so it needs no timer.
- **Large projects.** The map shows the first 100 instances of a project, then one card with the number of the others.
- **Lines.** A line means access or belonging. The app is not told what an agent is doing, so no line joins an agent and an instance.

## Keys

| Key | What it does |
| --- | --- |
| Arrows | Go to the item in that direction |
| Home, End | Go to the first or last item |
| Return | Open the card of the item, then the item itself |
| Space | Open or close the card |
| Escape | Close the card, also from the sidebar. Without a card it goes back to Now. |
| Shift and arrows | Move the map |
| + and − | Zoom, from 60% to 250% |
| 0 | Fit the map, at 85% or more |

The map is one Tab stop, followed by the button of an open card and the three zoom controls. A screen reader gets the items column by column, then each connection as a sentence. It reads the item it moves to. The page itself speaks only when a card opens or its facts change, and when there is something new about the whole map, such as a lost connection.

An arrow key at an edge stays on its card and brings it back into view.

## Measure

```sh
cargo run --locked --release -p workspace-ui --example map_frames
TZ=UTC cargo run --locked -p design-review --example map -- target/map
```

The first command measures the UI thread with 500 instances, or with the number given after `--`. The second writes pictures of the map, Find and History in Light and Dark. Neither opens a window.

On an Apple M4 Max on 27 December 2026, in milliseconds, with 100 instances in each project and the whole window with its sidebar. This is the time to handle the input and to lay out and paint the frame on the UI thread. It leaves out the GPU and the display, and no screen reader was on. A frame at 60 Hz has 16.7 ms.

| | 500 instances, median / longest | 10,000 instances, median / longest |
| --- | ---: | ---: |
| Opening the page | 7.5 | 38.1 |
| Drag, each frame | 3.3 / 4.2 | 3.7 / 10.1 |
| Zoom, each frame | 2.8 / 5.7 | 8.9 / 11.8 |
| New list with one change | 1.3 / 1.4 | 17.7 / 19.3 |

In 10 seconds without input it used less than 0.1% of one core. A pinch on a real trackpad, VoiceOver and Orca were not tried.

## Find

Find is a panel over the page. Command-K, the button in the title bar and the View menu open it. [`Find`](../../crates/workspace-ui/src/find.rs) is the view, and [`search.rs`](../../crates/workspace-ui/src/find/search.rs) decides what fits the text.

- **What it finds.** Pages, projects, instances, agents with access, and the commands that can be used now: Create instance, Connect an agent, Settings and the settings of this computer. It knows only names that the app already has. Typing sends nothing and reads nothing.
- **Order.** The whole name first, then names that begin with the text, then names that contain it. Then come those where each word is in the name or, for an instance, in its project. Places and commands stay in groups, and the group with the better first result is on top.
- **Limits.** 256 characters and 50 results, with the number of the others below.
- **Changes.** The chosen result stays the same item when the list changes. If it goes away, Find says so, and Return opens nothing.
- **Not current.** An instance from an old list says "last known". Without a list, Find says why instances cannot be searched.
- **Questions.** Find leads on by the rules of the sidebar, so leaving a used shell asks first. A confirmation in the details of an instance stays below Find, and ends without sending anything when the owner chooses another place. Find does not open while a dialog asks something, such as the confirmation on the page of an instance.

| Key | What it does |
| --- | --- |
| Up, Down | Choose a result |
| Return | Open the chosen result |
| Escape, or a press outside | Close, and give the focus back |

The focus stays in the field, and a screen reader hears the chosen result with its place in the list.

### Command-K in the terminal

While the terminal has the focus, Command-K clears it, as in other terminals. The question before a paste takes Command-K too and does nothing. Everywhere else it opens Find. [`menus.rs`](../../crates/desktop/src/menus.rs) binds the keys, and its test uses the real terminal.

The View menu has the same keys, so its part was read in the source of GPUI 0.3.0:

- macOS gives Command-K to the window first. Only if nothing in the window handles it does the menu get it. That is why the question has to take the keys and cannot just leave them.
- The menu item gets the keys of the first binding that holds in an ordinary window, and else of the first one. Find has one binding, so View > Find should still show ⌘K. The button in the title bar shows its keys too.

Still open, because a test has no real window or menu:

- [ ] In the packaged app, press Command-K in an open shell. The shell is cleared and Find stays closed.
- [ ] Do the same at the question before a paste. Nothing changes.
- [ ] View > Find shows ⌘K, and opens Find also while the terminal has the focus.

On an Apple M4 Max on 28 December 2026, an unoptimized build needed 7 ms to prepare 10,000 instances and about 3 ms for each search.

## History

[`History`](../../crates/workspace-ui/src/history.rs) shows the requests that the gateway recorded on this Mac. [The Mac app](../macus.md) explains where they come from and what each source means. Omacus has the same view with the filter on the page, because it has no title bar.

- **Order.** The newest request first. The record and the search keep theirs, with the oldest first. At the top, new requests appear above the others. Further down they do not move what you read.
- **Days.** Requests that follow each other on one day share a heading: Today, Yesterday or the date. The days and times are those of this computer. Every minute the page looks whether the day or the time zone changed. A new time zone can take some minutes more, because the time library keeps it for a while. If a clock was set back, a day can come twice. A time that cannot be read is below "Unknown day".
- **A row** has the time, the method and path, how the request came in, what became of it, and its status. A status of 400 or more is red.
- **The details** have the whole record, with the time as it was recorded. **Copy record** puts it on the clipboard as text.
- **Changes.** The selected request stays the same one while requests come and go. If it leaves the results, the details close, and the focus goes to the list if it was in them. A record that is full drops its oldest requests, which are at the bottom.
- **Size.** [`Lines`](../../crates/workspace-ui/src/history/lines.rs) draws only the rows in view, also with 50,000 requests.

| Key | What it does |
| --- | --- |
| Up, Down | Select a request, also from the filter |
| Page Up, Page Down, Home, End | The same in the list, by a page or to an end |
| Escape | Close the details, then clear the filter, then go to Now |

## No map of the network yet

The app has no data for one. It knows only the addresses of the instance that is open. The live channel has no topic about networks. A map needs, with live changes:

- the networks of each project, with name, type, subnet, gateway and state;
- for every instance, which networks it is on and its address in each;
- what may go in and out: address translation, access rules and isolation;
- the names and ports that are open on this computer, and the instance behind each.
