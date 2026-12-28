# Setup

The pages of the first run: Welcome, the review, Setting up, what they say when something else is found or fails, then Connect and Ready. The [overview](../overview.md#first-run) says what each step does.

## Layout

[`step::stage`](../../crates/workspace-ui/src/step.rs) draws every page: a picture, a heading, a sentence and the buttons. The page is 640 px high and stands in the middle of a higher window.

- **Picture.** It is 560 × 350. When the words need the room it gets smaller, and below a height of 196 px it is left out, because the orb would be less than 96 px wide. Failures and other answers have none.
- **Words.** They scroll if they do not fit, with a line above the buttons. The buttons are always in view.
- **Material.** The page is as translucent as the sidebar. It is solid with reduced transparency or increased contrast. Text on it has the full text color. Figures, steps and failures stand on solid cards.
- **Motion.** Nothing moves by itself. The numbers change once a second while setup runs.

The page is laid out twice for each frame, first to measure the words. So give `stage` a function for them that changes nothing.

## Marks

Five marks group the eight steps. A mark is done when all its steps are, and failed as soon as one is. Its word says no more than what is true: before its steps and after a failure it only names what they are for.

| Before, or failed | Under way | Done | Steps |
| --- | --- | --- | --- |
| Download | Downloading | Downloaded | Check this Mac, download |
| Check | Checking | Checked | Verify |
| Disk | Preparing disk | Disk ready | Prepare the disk, start the services, create the virtual machine |
| Start | Starting | Started | Start Linux for the first time |
| Gate | Gate | Gate | Check that everything works |

While this Mac is checked and while the services start, the first word stays, because nothing is downloaded and no disk is prepared then.

**Show all steps** opens the list with every explanation, time and size, and **Hide all steps** closes it. A failure shows the list at once, with the message at its step.

A screen reader gets the heading of a new step once. It is not told about changed numbers. Each mark and each step says its state in words.

## Connect and Ready

Connect and Ready use the same page. In the first run they take the whole window. Later Ready stands beside the sidebar, on the solid ground of the other pages.

- **Connect** shows the state of the connection on a card, with the reason and how to undo it. The picture is there unless connecting failed, access was removed or Macus does not answer.
- **Ready** has a tab for each agent, the command with **Copy** in one dark box, and a card with the access that Macus reports and **Allow changes**. The picture goes when the access is not known or the app has to move first.
- **Messages.** The result of a press takes the place of the sentence below the heading, so the controls stay where they were pressed. Only a failure needs more room.
- **Focus.** The ring of **Copy** goes around the whole box, because the focus color is too close to the dark fill.

## Checks

The tests use invented runs and the progress files that `macus-helper` keeps for its decoder: a full run, a cached download, a failure and an interruption. They cover a failure and an interruption in each of the eight steps, one announcement for each step, a bar that never moves back, and words and buttons in view at 1280 × 820, 960 × 640, 880 × 640 and 800 × 540. The contrast of text and status icons on the translucent page is the one of the sidebar, checked over black and white in [`theme_tests.rs`](../../crates/workspace-ui/src/theme_tests.rs).

To see the pages, open **Setup** in the [offline design review](../../README.md#offline-design-review), or write pictures of them. `Setup` stands for the pages up to Setting up, `Agents` for Connect and Ready:

```sh
cargo run --locked -p design-review --example overview -- target/overview Setup
```

These pictures show the solid page. Not checked yet: a real setup from these pages, the packaged app, VoiceOver, and the translucent page on a real desktop.
