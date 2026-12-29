# Projects

Each project of Incus has a page with its containers and virtual machines. An instance opens from there, with its details and a terminal. New instances are made on the page of `default`. These pages say only what the app knows, so nothing about what an agent is doing, about tasks, or about shared folders and networks.

[`project::Projects`](../../crates/workspace-ui/src/project.rs) is one [page of the workspace](README.md) for all of this. The overview explains the meaning of [each state of a reading](../overview.md#one-instance), [the results of an action](../overview.md#start-stop-and-restart), [the form](../overview.md#create-an-instance) and [the terminal](../overview.md#terminal).

## Page of a project

Two controls in the bar choose tiles or the list. The choice holds until the app quits. Both show the same instances in the same order, by name, with one selection. A change of look keeps the selected instance in view.

| Look | What it shows |
| --- | --- |
| Tiles | A picture of a container or a virtual machine, running or not, with name and state |
| List | Name, type, state and image. Beside the details, the image and then the type give way if there is no room. |

- **Selection.** A selected tile stands on a filled platform with an outline. The keyboard focus has an outline of its own, also without a selection. Name and state can be pressed too.
- **States.** A state that the app does not know keeps its own word, with a neutral icon.
- **No list, or an old one.** The page says why. In an old list the pictures are gray and every state has a clock icon.
- **An empty project** says so. In `default`, **Create instance** then stands on the page instead of in the bar.
- **Projects of Docker** say that Docker manages them. The app offers no start, stop or restart there.
- **Long lists.** Only what is visible is drawn. The app reads at most 10,000 instances of all projects together, and says when there are more.

There is no start or stop on a tile or in a row. A line below the instances says where these are.

## Details beside the instances

Selecting an instance opens its details at the right. Type and image come from the list at once. Address, CPU use, memory and the names of the coding agents found in it come from a reading of the instance.

**While the details show, Macus runs its small script inside the running instance every 2 seconds.** This starts when the selection has rested for 300 ms, so holding an arrow key reads nothing.

| Button | What it does |
| --- | --- |
| **Open terminal** | Opens the instance on its tab **Terminal**. A shell starts only with **Open shell** there. |
| **Open** | Opens the instance on **Details**, which goes on with the same reading |
| **Start…**, **Restart…**, **Stop…** | Those that fit now. The question takes the place of the buttons. |

What cannot be used says why. Selecting another instance closes the question, and nothing is sent. If the instance is deleted, the details say so and offer nothing. No other instance is selected in its place.

## An open instance

The bar has the way back, the name and project, the state, the tabs **Details** and **Terminal**, and the actions that fit now. Here the question before an action is a dialog over the page.

**Details** has the facts in two columns, the coding agents and the processes. Both tables share one selection, and the selected process shows its working directory and command line below. Values that look like secrets are hidden until **Show hidden values** is pressed.

**Terminal** is one panel. Its first line has the state of the shell, and **User** and **Open shell** while none is open. Going to **Details** keeps the shell. Leaving the instance ends it, and the app asks first if something was typed or pasted.

Notes stand above the facts, or above the terminal: why there is no action, what became of the last one, and that a reading is not current. Why there are no processes stands in their place.

## New instance

**Create instance** in the bar of `default` opens the form in place of the instances. Now and Find lead to the same form, and other projects do not offer it. The form shows everything that will happen, and only **Create and start** sends it. Leaving the form forgets it.

After that the page shows the instances again, with one line for the progress and the result. Now shows that line too. Until Incus is done, the new instance says **Creating** and offers no action and no shell.

## Window sizes

| Window | Layout |
| --- | --- |
| Any | The details are 288 px wide. At least one column of tiles, or name and state in the list, stays beside them. |
| Page of at least 620 px without the sidebar | An open instance has its state in the bar. More than two addresses get a line of their own below both columns. |
| Less, as at 800 × 540 | The state stands below the name, as in "Running · default", and any address below both columns. A table that is too wide scrolls sideways. |

## Keys

| Where | Key | What it does |
| --- | --- | --- |
| Page of a project | Tab | From the bar to the instances, which are one stop, and to the buttons of the details |
| Tiles | Arrows, Home, End | Select an instance. Up and Down follow the columns. |
| List | Up, Down | Select an instance |
| Tiles or list | Enter, or a double click | Open the instance |
| Page of a project | Escape | Close the question, then the details, then go to Now |
| Open instance | Tab | From the way back through the tabs, the actions and Find to the page |
| Tabs | Left, Right, then Enter | Go to the other tab and open it |
| Table of agents | Enter, or a double click | Go to the process of the agent |
| Tables | Escape | Clear the selection |
| Open instance or form | Escape, Command-[ | Go back to the project |
| Form | Enter in a field | Nothing. Only its button sends. |
| Terminal | Control-Tab, Control-Shift-Tab | Leave the terminal. Escape and Tab go to the shell. |

After going back, the same instance is selected. A screen reader gets each instance with name, type, state and place in the list, and each action with the instance that it is for.

## For developers

| File | What it has |
| --- | --- |
| `project.rs` | The page: its bar, its keys and what it passes to the frame |
| `instances.rs` | The list, its columns, and what stands in its place |
| `project/tiles.rs`, `platform.rs` | The tiles, the one selection of both looks, and the platform below a picture |
| `project/beside.rs` | The details beside the instances |
| `instance.rs`, `instance/agents.rs` | An open instance: facts, processes and agents |
| `shell.rs` | The tabs, and the panel around the terminal |
| `actions.rs` | Buttons, question and result of start, stop and restart |
| `creation.rs` | The form, its progress and its result |

- **One selection.** `Cursor` holds the instance, not its position, so it stays the same one when others come and go. Kit's table has a selection of its own, which follows it.
- **One reading.** The product reads one instance at a time. The page of an instance takes over the reading of the details, so do not end it in between.
- **Nothing is sent from here.** Actions, the form and the shell ask the product through callbacks that the app sets. A test can count the calls.

To write pictures with invented data in Light and Dark, without opening a window:

```sh
TZ=UTC cargo run --locked -p design-review --example overview -- target/projects Panel
```

In place of `Panel`, for the details, take `Instance`, `Action`, `Create` or `Shell`, or a scenario of Macus such as `Healthy`, `Empty`, `Many` or `Interrupted` for the page of a project.

### Not tried yet

The app in a real window with these pages, a real Macus and VoiceOver. The pictures leave out the material behind the sidebar, the window controls and the shortcut beside Find, because the app sets its keys only when it runs.
