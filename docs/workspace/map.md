# Map

[`workspace_ui::map`](../../crates/workspace-ui/src/map.rs) is a view for a page. It shows which agents may use the instances on this computer, the projects and their instances. No page of the app uses it yet. The [design review](../../README.md#offline-design-review) shows it under **Map**, with invented data.

## Use it

```rust
// The page's title bar lies over the top of the map.
let map = cx.new(|cx| Map::new(window, cx).below(px(theme::HEADER)));
cx.subscribe(&map, |page, _, event: &MapEvent, cx| match event {
    MapEvent::Open(item) => page.open(item, cx),
})
.detach();

// Whenever something changed, also while the map is hidden.
map.update(cx, |map, cx| map.receive(facts, cx));
// When the owner comes back to the page.
map.update(cx, |map, cx| map.tidy(cx));
```

`Facts` has only what the app already knows: the connection and health, the agents with their access, and the list of instances. `found` is optional. It holds agents that were detected inside an opened instance, and stays empty on the app's own map.

- **Places.** An item keeps its place until it is gone or `tidy` is called. New items take a free place or one below the others.
- **Hidden.** `receive` keeps the newest facts. They are arranged when the map is next drawn. Nothing on the map moves by itself, so it needs no timer.
- **Large projects.** The map shows the first 100 instances of a project, then one card with the number of the others.
- **Lines.** A line means access or belonging. The app is not told what an agent is doing, so no line joins an agent and an instance.

## Keys

| Key | What it does |
| --- | --- |
| Arrows | Go to the item in that direction |
| Home, End | Go to the first or last item |
| Return | Open the card of the item, then the item itself |
| Space | Open or close the card |
| Escape | Close the card |
| Shift and arrows | Move the map |
| + and − | Zoom, from 60% to 250% |
| 0 | Fit the map, at 85% or more |

The map is one Tab stop, followed by the button of an open card and the three zoom controls. A screen reader gets the items column by column, then each connection as a sentence.

## Measure

```sh
cargo run --locked --release -p workspace-ui --example map_frames
cargo run --locked -p design-review --example map -- target/map
```

The first command measures the UI thread with 500 instances, or with the number given after `--`. The second writes pictures in Light and Dark. Neither opens a window.

On an Apple M4 Max on 26 December 2026, in milliseconds, with 100 instances in each project. This is the time to handle the input and to lay out and paint the frame on the UI thread. It leaves out the GPU and the display, and no screen reader was on. A frame at 60 Hz has 16.7 ms.

| | 500 instances, median / longest | 10,000 instances, median / longest |
| --- | ---: | ---: |
| First frame | 8.0 | 30.7 |
| Drag, each frame | 1.8 / 2.0 | 2.0 / 4.9 |
| Zoom, each frame | 1.8 / 4.1 | 4.7 / 7.0 |
| New list with one change | 1.3 / 1.4 | 23.0 / 24.7 |

In 10 seconds without input it used 0.1% of one core or less. A pinch on a real trackpad, VoiceOver and Orca were not tried.

## No map of the network yet

The app has no data for one. It knows only the addresses of the instance that is open. The live channel has no topic about networks. A map needs, with live changes:

- the networks of each project, with name, type, subnet, gateway and state;
- for every instance, which networks it is on and its address in each;
- what may go in and out: address translation, access rules and isolation;
- the names and ports that are open on this computer, and the instance behind each.
