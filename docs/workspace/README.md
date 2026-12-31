# The pages of the workspace

The window of Macus has a frame: the sidebar, the title bar, the menus, Settings and the one live region. Each page in it is a view of its own. A page and the frame know of each other only what [`page.rs`](../../crates/workspace-ui/src/page.rs) says, so a page can change without a change to the frame.

| Page | View | Guide |
| --- | --- | --- |
| Now | `now::Now` | [Now](now.md) |
| Map | `map::MapPage` | [Map](map.md) |
| A project, with an open instance or the form for a new one | `project::Projects` | [Projects](projects.md) |
| History | `history::History` | [History](map.md#history) |
| Find. It lies over a page | `find::Find` | [Find](map.md#find) |
| Connect, in the first run | `connect::Connect` | [Setup](setup.md#connect-and-ready) |

[Setup](setup.md) and Ready take their facts from the host, not from the frame. [Settings](settings.md) is part of the frame, and so is Now on Omacus. Omacus has no other page today. A project or History there would use the same views. [Cards](#cards-over-a-page) lie over the pages. Only the review app opens them today.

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

- **Projects** hears from the frame what the product says about the open instance, an action, a creation and a shell. It asks for three more things, in `project::Ask`: show the page because something opened on it, open a shell, and open the card for a change of the project. It also gives the lines about a running action or creation, which the frame passes to Now with `take_lines`.
- **History** gets its records with `update`. The product sends them only while the page is open.
- **Connect** says with `connect::Left` that the owner is done.
- **Ready** gives the sidebar, Settings and the facts the access of agents.

## Find

The frame opens Find with `opened`, closes Ready first if it is open beside the sidebar, and puts Find over the whole window as long as `draw` gives a page. Then the page below gets no keys, and only Find speaks. Find takes the focus itself and gives it back.

## Cards over a page

[The card with a request](requests.md) and [the cards that change a project](projects.md#cards-that-change-a-project) belong to the window and not to a page. [`workspace/overlay.rs`](../../crates/workspace-ui/src/workspace/overlay.rs) opens them, and `overlay/project.rs` has what only the second kind needs. **Only the review app opens them.** The product offers neither, so there is no +, no number beside **Now** and no button that works.

A card opens only after a press of the owner. It lies over every page and beside no other card. The page below stays as it is and gets no key, also if it is a terminal. When the card closes, the focus goes back to where it was. If that is gone, it goes to the place that the page names, or to the entry of the page in the sidebar.

### What comes first

One thing has the window at a time. The first in this list wins, and nothing takes the place of something above it.

| | While it is open |
| --- | --- |
| Setup, the first run, Ready | No card opens. Setup closes a card. |
| A question in a dialog, such as the one before a used shell ends | No card opens |
| Find, also if it only opens with the next drawing | No card opens |
| The card with a request, or one about a project | No other card, no Find, no other page, and no Ready opens, also not from Settings |

A press on something that has to wait does nothing, and does not come back later. The two kinds of cards are equal: the one that is open stays. In detail:

| Open now | Then | What happens |
| --- | --- | --- |
| A card about a project | A request arrives | It is counted beside **Now**. The card keeps the focus. The request is announced once the card is closed. |
| A card about a project | The product wants to show the card with a request | Nothing. `review_request` returns `false`. |
| The card with a request | The owner chooses the + or a button of a project | Nothing. The card lies over them, and an earlier press does not count either. |
| Any card | The app is asked to quit, and a shell is in use | The question about the shell takes the place of the card. A card without an answer closes. One that sent something comes back after **Keep shell**, with its result. If its answer meanwhile was that nothing happened, it does not come back. |
| Any card | Quitting is confirmed, or needs no question | The card closes |
| Any card | Another page, Find, Ready | Nothing |

### What closes a card

| | Card with a request | Card about a project |
| --- | --- | --- |
| Hiding the window | Closes. It needs a new press. | The same |
| Another installation or owner, lost access, no answer from Macus | Closes, and the product has to offer its cards again | The same |
| The app may not see workloads any more | Stays | Closes, because no project is in reach |
| The request or project is gone, or another one has its name | Closes, unless an answer is on its way | Stays and says so, with only **Close** |

What was sent goes on without the card. [What the page of a project says then](projects.md#after-the-card-is-closed).

## Speed

`cargo run --locked --release -p workspace-ui --example frames` measures the window of Macus with 10,000 instances, or with the number given after `--`. That is as many as the app reads. A folder after the number gets a picture of what was measured.

On an Apple M4 Max with macOS 27.2.1 on 30 December 2026, in milliseconds. This is the time to handle the input and to lay out and paint the next frame on the UI thread, without the graphics processor, the display and a screen reader. A frame at 60 Hz has 16.7 ms.

| | 100 projects of 100, median / longest | One project of 10,000, median / longest |
| --- | ---: | ---: |
| Now, with the first list | 4.5 / 5.2 | 4.5 / 4.6 |
| Opening the map | 40.8 / 41.7 | 8.2 / 11.0 |
| Opening History | 2.0 / 2.2 | 1.9 / 2.3 |
| History, when its 50,000 records arrive | 4.0 / 5.3 | 3.8 / 4.3 |
| Opening a project | 2.5 / 2.6 | 2.5 / 3.8 |
| Opening Find | 6.6 / 8.0 | 5.6 / 5.6 |
| Going back to Now | 2.7 / 2.8 | 2.8 / 2.8 |
| Find, each key | 3.5 / 4.8 | |
| Map, drag, each frame | 3.8 / 9.8 | |
| Map, zoom, each frame | 9.0 / 11.5 | |
| Map, a new list with one change | 17.6 / 18.4 | |
| Scrolling a project, each frame | | 0.5 / 0.6 |

Each page was opened in ten new windows. Only the map takes longer than one frame, about 41 ms once when it opens and 18 ms for a changed list. A second run gave the same medians for the 100 projects, within 0.2 ms. Another program was busy during its second half, and nothing but the map took longer than 11 ms then.

Now without input for one minute had 0.35 ms of work, less than 0.1% of one core. That is the workspace alone, with a clock that the program moves. The whole app in a window on the screen, with the display and the connection to Macus, is not measured yet.

## Checks at one revision

**Fixtures and invented data only.** On 30 December 2026 the [native checks](../../README.md#verify-a-clean-native-build) passed at `ebb0ccf`, with every page of the new layout in place. They are formatting, the locked build, isolation, the tests and Clippy with warnings denied.

| Target | Where | Passed | Failed | Ignored |
| --- | --- | ---: | ---: | ---: |
| Apple Silicon | Apple M4 Max, macOS 27.2.1 | 1,132 | 0 | 4 |
| x86-64 Linux | CI, Ubuntu 24.04 | 1,093 | 0 | 2 |
| ARM64 Linux | CI, Ubuntu 24.04 | 1,093 | 0 | 2 |

[CI](https://github.com/upmaru/opsmaru-desktop/actions/runs/52699847353) built each target from a clean checkout, Apple Silicon too. The Mac in the table used an existing build folder. The candidate was built and verified on all three targets, and strict OpenSpec validation passed.

- **Ignored:** one test takes ten minutes. On the Mac, one mounts disk images, and two run only as part of other tests. On Linux, one needs a running Omacus service.
- **Linux pixels:** CI has no graphics device there, so tests that compare pixels skipped that part.
- **Still open: a real Linux desktop.** Nobody opened the app or design review on one at this revision. Drawing, the keyboard, window sizes and Orca were not checked there. The [earlier observations](../design-verification.md#native-wayland-and-orca) are of an older revision.

Also not covered: design review by hand, VoiceOver, a real Macus and a real Omacus.

## Which files are whose

The [design](../../openspec/changes/adopt-macus-app-layout/design.md#build-order-and-files) lists the files of each track. These are shared and belong to the frame, so a change there is a pull request of its own:

- `page.rs`, `place.rs` and `workspace.rs`
- `parts.rs`, `rows.rs`, `scroll.rs`, `panel.rs`, `titlebar.rs` and `theme.rs` for what looks and works the same everywhere
- `main.rs` of design review. Each page of requests has its scenes in one file there: `requests.rs`, `projects.rs`, `history.rs`, `waiting.rs` and `panel.rs`
- `access.rs` for words that several pages say, and `icons.rs` for icons
- `tests.rs` for what tests of several files need, and `sidebar_tests.rs` with the app that they open

The texts of one page stay in the files of that page. In [`tests/focus/`](../../crates/workspace-ui/tests/focus) each track lists the controls of its pages, and the test measures a whole focus ring on each.
