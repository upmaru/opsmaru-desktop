# Setup

The pages of the first run: Welcome, the review, Setting up, what they say when something else is found or fails, then Connect and Ready. The [overview](../overview.md#first-run) says what each step does.

## Layout

[`step::stage`](../../crates/workspace-ui/src/step.rs) draws every page: a picture, a heading, a sentence and the buttons. The page is 640 px high and stands in the middle of a higher window.

- **Picture.** It is 560 × 350. When the words need the room it gets smaller, and below a height of 196 px it is left out, because the orb would be less than 96 px wide. Failures and other answers have none.
- **Words.** They scroll if they do not fit, with a line above the buttons. The buttons are always in view.
- **Material.** The page is as translucent as the sidebar. It is solid with reduced transparency or increased contrast. Text on it has the full text color. Figures, steps and failures stand on solid cards.
- **Motion.** Nothing moves by itself. The numbers change once a second while setup runs.

The page is laid out twice for each frame, first to measure the words. So give `stage` a function for them that changes nothing.

## Pages

| Page | What it shows | Picture | Main button |
| --- | --- | --- | --- |
| Welcome | What Macus is. Nothing runs before the first press. | The orb alone | **Set up this Mac** |
| Review | The figures of this Mac and all eight steps, on two cards of the same height. A step that is already done says so. | The orb alone, if it fits | **Set Up** |
| Setting up | The step, what it does, a bar, five marks and the numbers | Instances in outline | None. **Show all steps** opens the list |
| Macus is running | The five marks, all done | The finished place | **Continue** |
| Failed or interrupted | What was kept, the marks, and the list with the message at its step | None | **Try Again** |
| Another answer: already set up, a missing copy, a Mac that cannot run it, a setup that did not start or does not report | The reason, and what to do | None | **Continue** or **Check Again** |
| Connect | The state of the connection, and how to undo it | The finished place, while Macus works | **Connect to workloads**, then **Continue** |
| Ready | The command for an agent and its access | The finished place, unless the access cannot be read | **Open Macus**, or **Done** when it is opened later |

If the figures change between the review and **Set Up**, the review shows them again with a note, and nothing starts. If the app has to move to the Applications folder first, Welcome and Ready say so instead of offering a step.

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

### Ready with projects in the review app

The installed app uses direct access. In the matching samples, **ReadyLookOnly** and **ReadyChanges**, the first request is “List my Macus instances”. With **Allow changes** off, the agent can still see all settings, including stored passwords. With it on, the agent can create, change and stop instances and run commands in them without asking before each step.

To compare the [project scenes](../../crates/design-review/src/agents.rs), open **Setup** in the [offline design review](../../README.md#offline-design-review) and choose **Next scenario** until you reach **ReadyFirstRequest**. Only the review app shows this way of working through exOS. It uses invented access and runs no command.

- **ReadyFirstRequest** shows **Allow changes** on. The suggested prompt for the selected client in your repository is “Ask Macus for a project for this repository”. The agent can ask for projects and containers in them. You approve each one. The agent cannot change, stop or delete instances or run commands in them.
- **ReadyProjectLookOnly** shows the switch off. The agent sees nothing until you give it a project. It can then see the names of settings there, without stored passwords. **Open a project…** simulates giving just the selected agent access to look in `shop`. The first request becomes “List my Macus instances in shop”.
- **ReadyWithProjects** lists `shop` and `garden`. **ReadyTerminal** shows how to open a project in Terminal when the app cannot do it. With requests allowed, the terminal instructions explain how to review and answer them.
- **ReadyNotConfirmed**, **ReadyAgreeAgain**, **ReadyWithdrawing** and **ReadyNoAnswer** distinguish unconfirmed access, a new agreement, a withdrawal still in progress and no answer from exOS. None of these messages grants access. Ready and the agent panels on Now and the map [share these words](../../crates/workspace-ui/src/access.rs).

In these eight scenes, **Current token ends** gives the token’s expiry date. Only exOS can confirm when project access ends. Try **Remove Access** and issue a new token. The review app remembers the change until you leave the scene. Returning to it restores the sample.

## The approved design

Welcome, Setting up and Ready have approved screens. The review, Connect, the other answers and the failures have none and use the same parts. The [design](../../openspec/changes/adopt-macus-app-layout/design.md#differences-from-the-mockup) lists the differences that hold for the whole app. These hold for setup:

| Page | Different from its screen | Why |
| --- | --- | --- |
| Welcome | It promises the size and every change instead of naming a size and a time | The app knows them only after the check |
| Setting up | A line for what the step does, and one for percent and time left | The numbers and the reason for a wait are known, so the page says them |
| Setting up | It does not promise a message at the end | Nothing sends one |
| Setting up | The words of the marks change with their state | "Downloaded" is not true during the download |
| Setting up | The words start about 40 px higher | The two extra lines need the room |
| Setting up | **Show all steps** instead of a button that skips ahead | That button only served to try the mockup |
| Ready | When it is opened later, the heading is "Connect an agent", below the large picture | Now uses the same words, and all pages one layout |
| Ready | The access of the agent, **Remove Access** and **Allow changes** | The owner sees and decides what an agent may do |
| Ready | The command names the helper and a token file, not a web address | Macus connects agents that way |
| Ready | Sentences instead of headings above the command and the request | One layout for all pages |
| Ready | Tabs for the agents instead of a button for another agent | The access of each is one press away |
| Ready | "Other MCP client" instead of "Another MCP client" | Settings and the sidebar use that name |
| Ready with direct access | The request to try is "List my Macus instances" | It works for an agent that can only look |
| Ready with direct access | No sentence about an approval | Macus does not ask before each step |
| Ready | The oldest version that should connect | An older one may not connect |
| Ready | The line about more agents stands below the button, names the place and is only in the first run | The owner finds it again later |
| Ready | **Done** instead of **Open Macus** when it is opened later | Macus is open already |
| All | The picture gets smaller or goes | The words and the buttons need the room |
| All | Marks and small text have the full text color | The secondary color is too faint on the translucent page |
| All | Fine dots on the orb, and headings with normal letter spacing | The artwork of the whole app has the dots, and GPUI cannot set the spacing |

### Ready, first request and Ready, look only

The [Ready design](../../openspec/changes/add-macus-project-approvals/design.md#11-ready) covers both project screens. The [comparison in Light and Dark](../../openspec/changes/add-macus-project-approvals/evidence/client.md#ready) uses the first-run layout.

| Different from the two screens | Why |
| --- | --- |
| A flat page marked **SAMPLE DATA**, without the window frame | The review app draws the page on its own and identifies the invented data |
| The tabs keep **Claude Code**, **Codex** and **Other MCP client** and the page shows the supported client versions | The same clients and version requirements apply with either kind of access |
| The access details, **Remove Access**, **Allow changes** and the footer actions stay in place | The owner can check or remove access and finish setup as before |
| The command uses the bundled helper and a sample token path | It shows how Macus connects the client without using a real token |
| The first request names the selected client and highlights what to ask | The owner can tell where to start and which words to use |
| The picture shrinks at 1280 × 820 and disappears at 960 × 640 and 800 × 540. At 800 × 540 the words can scroll | The instructions need room and the footer actions stay in view |

## Checks

The tests use invented runs and the progress files that `macus-helper` keeps for its decoder: a full run, a cached download, a failure and an interruption. They cover a failure and an interruption in each of the eight steps, one announcement for each step, a bar that never moves back, and words and buttons in view at 1280 × 820, 960 × 640, 880 × 640 and 800 × 540. The contrast of text and status icons on the translucent page is the one of the sidebar, checked over black and white in [`theme_tests.rs`](../../crates/workspace-ui/src/theme_tests.rs).

To see the pages, open **Setup** in the [offline design review](../../README.md#offline-design-review), or write pictures of them. `Setup` covers the pages up to Setting up and `Agents` covers Connect and Ready. The renderer creates each output directory. Choose a new directory name each time you repeat a command.

```sh
mkdir -p target
cargo run --locked -p design-review --example overview -- target/overview-setup Setup
cargo run --locked -p design-review --example overview -- target/overview-agents Agents
```

These pictures show the solid page. Not checked yet: a real setup from these pages, the packaged app, VoiceOver, and the translucent page on a real desktop.
