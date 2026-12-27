# The pages of the workspace

The window of Macus has a frame: the sidebar, the title bar, the menus, Settings and the one live region. Each page in it is a view of its own. A page and the frame know of each other only what [`page.rs`](../../crates/workspace-ui/src/page.rs) says, so a page can change without a change to the frame.

| Page | View | Guide |
| --- | --- | --- |
| Now | `now::Now` | [Overview](../overview.md#now-on-macus) |
| Map, not ready yet | `map::MapPage` | [Map](map.md) |
| A project, with an open instance or the form for a new one | `project::Projects` | [Overview](../overview.md#projects) |
| History | `history::History` | [The Mac app](../macus.md) |
| Find, not ready yet. It lies over a page | `find::Find` | |
| Connect, in the first run | `connect::Connect` | [Overview](../overview.md#first-run) |

[Setup](setup.md) and Ready take their facts from the host, not from the frame. [Settings](settings.md) is part of the frame, and so is Now on Omacus. Omacus shows its projects and History with the same views.

## What a page gets

`receive` brings the current `Facts` before each drawing. A page keeps them and reads nothing itself.

| Fact | What it is |
| --- | --- |
| `observation`, `detail`, `restricted` | The connection, the health and the last snapshot, and what the product says about them. `state`, `is_ready` and `explanation` sum them up. |
| `instances`, `connected` | The list as a page may show it, and whether this app has access to workloads |
| `agents`, `agents_known` | The agents that have access. An empty list means "none" only if it is known. |
| `can`, `pages` | What the owner can do now. A page leaves out the rest. |
| `removal`, `location` | Two notices, which only Now shows |
| `clock` | The time. Tests and the review app set it. |
| `entry`, `scroll` | The focus of the page's entry in the sidebar, and the scroll position that the frame moves with Page Up, Page Down, Home and End |

## What a page gives

| Method | What it is |
| --- | --- |
| `title_bar` | A `TitleBar` with the title, the way back and the controls. The frame adds Find. |
| `draw` | `Drawn::new(page, words)`. The live region says the words once for each change. `Drawn::only(words)` shows the words as text. |
| `focus_handles` | Every control, in the bar too, that can go away while it has the focus |
| `fallback` | Where the focus goes then. Without it, to the entry in the sidebar. |

`own` on the drawing says that no other window has these words, so they are also said while Settings is in front. `behind` lets the content begin at the top of the window. The bar then lies over it and takes the presses there. Its empty part still moves the window. Keep the height `theme::HEADER` free of anything to read or press.

A page asks with `cx.emit(Ask::…)`: go to a place, connect this app, try again, connect or manage an agent, open Settings, or put the focus back in the sidebar. A place can be an instance or the form for a new one. The frame asks first if that ends a used shell, and ignores a wish that is not possible. After any change of its own, a page calls `cx.notify()`.

These have a default, so a page writes only what it needs:

| Method | When the frame calls it |
| --- | --- |
| `opened`, `closed`, `hidden` | The owner comes to the page, leaves it, or nobody sees the window |
| `await_focus`, `stay_away` | The focus waits on the entry, and the page may take it once it has something for it. Or the owner went on in the sidebar, and it may not. |
| `key_first` | Before every control, also one in the sidebar. For a filter that takes letters. |
| `key` | After every control. Escape first closes what is open on the page. If nothing is, the frame goes one level up. |
| `scrolls_itself` | A table or a terminal moves by Page Up and Page Down, and not the page |

[`page_sample.rs`](../../crates/workspace-ui/src/page_sample.rs) is a small page with all of this, and something small that lies over it. Only the tests have it.

## What goes past this connection

- **Projects** hears from the frame what the product says about the open instance, an action, a creation and a shell. It asks for two more things, in `project::Ask`: show the page because something opened on it, and open a shell. It also gives the lines about a running action or creation, which the frame passes to Now with `take_lines`.
- **History** gets its records with `update`. The product sends them only while the page is open.
- **Connect** says with `connect::Left` that the owner is done.
- **Ready** gives the sidebar, Settings and the facts the access of agents.

## Turn on Map and Find

`map::READY` and `find::READY` are false. While they are, the frame does not create the view, and no sidebar, title bar, menu or key mentions it. Setting one to true adds all of these.

The frame opens Find with `opened`, closes Ready first if it is open beside the sidebar, and puts Find over the whole window as long as `draw` gives a page. Then the page below gets no keys, and only Find speaks. Find takes the focus itself and gives it back.

## Which files are whose

The [design](../../openspec/changes/adopt-macus-app-layout/design.md#build-order-and-files) lists the files of each track. These are shared and belong to the frame, so a change there is a pull request of its own:

- `page.rs`, `place.rs` and `workspace.rs`
- `parts.rs`, `rows.rs`, `scroll.rs`, `panel.rs`, `titlebar.rs` and `theme.rs` for what looks and works the same everywhere
- `access.rs` for words that several pages say, and `icons.rs` for icons
- `tests.rs` for what tests of several files need, and `sidebar_tests.rs` with the app that they open

The texts of one page stay in the files of that page. In [`tests/focus/`](../../crates/workspace-ui/tests/focus) each track lists the controls of its pages, and the test measures a whole focus ring on each.
