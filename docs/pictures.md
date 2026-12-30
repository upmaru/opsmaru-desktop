# Pictures of the workspace

`workspace_ui::scene` draws the ring with this device's instances and agents, the ring of setup, and one instance for a tile. Now uses the ring with the instances. [Setup](workspace/setup.md) uses the ring of setup. The page of a project uses the tiles. To see the pictures with invented data, open **Artwork** in the [offline design review](../README.md) and choose **Next scenario**.

## Use them

```rust
// Keep the places while the page is open, and update them with each new list.
self.places.update(&instances);

div().w_full().h(px(Scene::height(width, agents.len()))).child(
    Scene::new("now", instances, agents)
        .places(&self.places)
        .pose(Pose::Awake)
        .last_known(false)
        .partial(false),
)

div().w(px(560.)).h(px(350.)).child(Setup::new("setup", Step::Welcome))

Tile::new(Kind::of(&instance.kind), State::Running)
```

- **Instances.** The page decides the `State` of each and gives the words below its name. Five have a place. Running ones come first, then the order of the list. An instance keeps its place in `Places` until the list no longer has it. A count such as "12 more" stands for the others.
- **Agents.** The app knows three kinds, and each has a place outside the ring. No picture shows the logo of another company.
- **Long lists.** A page can give only the instances that have a place, with `total` for the count. `on_more` makes that count lead to the list by pointer. The keyboard needs another way there.
- **Pressed by pointer.** `on_press` says which instance or agent was pressed, on its drawing or its label, and `Spots` has where each of them is. The keyboard needs another way here too.
- **Not known.** `known(instances, agents)` says what the app knows. The description never counts what it does not know.
- **Unknown types and states** get an empty plinth, never a guess. `State::Working` needs a source that says someone works in the instance. A list does not.
- **Orb.** `Rest` while Macus is stopped or does not answer, `Think` while it starts, `Awake` when it is ready. It is never less than 96 px wide.
- **Last known.** The picture is gray, the orb rests and every note about an instance has the clock icon. `since` gives the time, such as " at 10:48". A label without room for all of it leaves it out.
- **Size.** A scene fills its parent, shrinks to fit and never grows beyond its full size. Below 620 px it has no names. With `beside(true)` it has its full size and room for a title in its upper left corner, from `Scene::WIDE` on and with `Scene::height_beside`. A long name or note is shortened, so the page must give the whole text.
- **Text.** The picture is one image with a description for a screen reader and takes no Tab stop. The page gives the same facts as text. If a picture cannot be read, its place stays empty and the page works without it.

The pictures never move. They are decoded away from the main thread when a page first shows one, and only those of the current appearance stay in memory. See [the files and how to draw them again](../crates/workspace-ui/assets/README.md#pictures).

## Checks

Measured on Apple Silicon with macOS 27.2.1, with GPUI's headless renderer at 2x.

- In a release build, the time from opening a window to its first finished picture was 16 to 35 ms in 75 of 76 pictures. It includes the window, text and reading the picture back. The first picture after a build took 167 ms, and 202 ms in another run. These windows drew their labels in the system font, because the example left out the app's root. With the root and the right font, a debug build took as long as before, within 15 ms. The release build was not measured again.
- One drawing of the orb took 0.24 ms at 1x and 0.42 ms at 2x. Its first drawing, which sends the file to the graphics processor, took 0.67 ms and 0.89 ms. The longest of all took 1.0 ms, and 1.7 ms in another run while the Mac was busy. These are medians of 100 in a release build on an Apple M4 Max, with the graphics processor and with reading the picture back, for an orb of 140 px. Decoding its file takes 1.3 ms, away from the main thread. `cargo run --release -p workspace-ui --example orb_frames` measures it again.
- The pictures have 2,433,676 bytes. They added about 2.43 MB, or 6 %, to the release executable of the desktop, which has 41,277,776 bytes without them. The executable for Omacus holds them too and does not use them.
- `cargo test -p workspace-ui --test scene` lays out 360 scenes with the real fonts: 0 to 17 instances, 0 to 3 agents, names of 63 characters and widths from 576 to 1060 px. No label covers another or leaves the picture, and a screen reader finds one image.
- Other tests cover the places, every drawing in its file, damaged and wrongly sized files, what stays in memory after a change of appearance, and that nothing is drawn again while a picture shows.

To write the pictures of the review to a folder, run `cargo run -p design-review --example artwork_frames -- <folder>`.

Not covered here: VoiceOver and Orca, a 1x display, Linux graphics drivers and installed products.
