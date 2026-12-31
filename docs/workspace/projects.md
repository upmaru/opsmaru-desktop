# Projects

Each project of Incus has a page with its containers and virtual machines. An instance opens from there, with its details and a terminal. New instances are made on the page of `default`. These pages say only what the app knows, so nothing about what an agent is doing, about tasks, or about shared folders and networks.

[`project::Projects`](../../crates/workspace-ui/src/project.rs) is one [page of the workspace](README.md) for all of this. The overview explains the meaning of [each state of a reading](../overview.md#one-instance), [the results of an action](../overview.md#start-stop-and-restart), [the form](../overview.md#create-an-instance) and [the terminal](../overview.md#terminal).

## Page of a project

Two controls in the bar choose tiles or the list. The choice holds until the app quits. Both show the same instances in the same order, by name, with one selection. A change of look keeps the selected instance in view.

| Look | What it shows |
| --- | --- |
| Tiles | A picture of a container or a virtual machine, running or not, with name and state |
| List | Name, Type, Status and Image. Beside project or instance details, Image and then Type give way so Name and Status stay in view. |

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

## Agents of a project

**Only the review app shows this, with invented data.** The product does not read these facts from Macus yet, so its pages stay without them. `default`, the projects of Docker and those that Macus does not name never have this part.

The agents stand below the instances, in both looks. Each has what it can do there and what is normal for it: the CPUs, memory and disk of one container that the owner approved as normal. An agent whose access is not confirmed says that, and not that it can only look.

Containers that agents asked for and that wait for the owner stand after the instances as one dashed outline with **Waiting for you**. It says "New container" or how many there are, such as "3 new containers". In the list it is one line below the table. They are no instances: the bar does not count them, and they cannot be selected or opened.

The page does not say what an agent wants to call a container. The name is part of the sealed preview, which Macus opens only when the owner opens the card. The number comes from requests of agents, so there is one outline however large it is.

A project of agents is in the sidebar also while it has no instance.

While no instance is selected, the facts of the project stand at the right. Selecting an instance puts its details there. Escape brings the facts back.

| Fact | What it says |
| --- | --- |
| Repository or Folder | Where the work is, and who says so. The app does not check it. |
| Containers | How many there are, and how many wait for the owner |
| Memory, Disk | What the containers may use, not what they use now. The bar compares it with the total of the normal. With several agents that is the largest total. |
| Approval | Macus asks for every container |

- **No normal.** The number stands alone, without a bar.
- **More than normal** says so, and the bar is full.
- **A container without a limit.** Then the sum is not known, and there is no number.
- **Not read yet.** A dash, never zero. If something waits, "Not known, and 1 waiting".
- **A project that the owner made** has no repository and cannot be closed in the app.
- **Empty.** A complete list with no instances in the project still shows which agents have it.
- **Incomplete list.** If the list ends before any instances of the project appear, the page explains the limit and leaves the count out of the title. The agents and waiting requests stay visible.
- **Gone from Incus.** The page shows the recovery command when Macus sends one, including when a project disappears while an instance is open. The app offers nothing else. An open instance of that project closes, including its shell. Instances that are still in the list do not show, because the list is older. An older link to one opens the project page instead. Only Macus can say that the project is there again.
- **These limits may be old.** The project changed after they were read. Only **Read again** reads them.
- **Last known values.** Macus is not answering. The values stay, and no button works. When Macus answers again, only **Read again** works until the project was read.
- **Not known if it was closed.** Macus did not confirm a change that the owner made with [a card](#cards-that-change-a-project). The page reads the project once by itself. Until a reading that began after that works, only **Read again** does something, and the project stays as Macus reported it last. This is known for each project by its ID, so reading another one does not end it. The page never shows it as closed before Macus does.
- **Details not read.** The window was hidden, or the reading gave only the agents. **Read again** gets the rest.

The repository, the limits and the command are in memory only while the page shows them. How many containers wait stays, as the agents do, because Macus says both without a reading of the project. Leaving the page, opening an instance, covering the page with setup or Ready and hiding the window drop them. Opening the page asks for them once. Choosing the same project while **Read again** is in progress keeps that reading. A window that shows again asks for nothing. If the app replaces the connection to the project while waiting for details, **Read again** asks for a fresh copy. Another installation and lost access also drop the projects themselves.

The first list of agent projects can arrive after the owner opens a page. If that list includes the open project, the page can still ask for its details once. If the list leaves the project out, even when the list is empty, a later update cannot start a reading. The owner can press **Read again** or reopen the project. A mouse press begun on one project cannot finish on another, even when the same control is under the pointer.

When another project takes the same name, or Macus stops listing the project for agents, the app clears the selection and closes the old instance and its shell. An action still waiting for confirmation cannot go ahead, even if the new project has a container with the same name. The page keeps details only for the project it shows.

A project can stop appearing in the list for agents while its instances remain in Incus. The ordinary instance list still applies. Only an explicit report from Macus that the project is gone from Incus hides those instances and shows the recovery command when supplied.

**Add an agent…** appears only when Macus reports an agent with access who is outside this project. A membership waiting for confirmation already counts. If the app does not know who has access, it offers nobody.

**Remove…**, **Add an agent…**, **Change repository…** and **Close project…** open [a card](#cards-that-change-a-project). They change nothing by themselves. They show once the product has offered its cards, and are off while it has to offer them again.

## Cards that change a project

**Only the review app shows these too, with invented data.** They look like [the card with a request](requests.md) and follow the same rules. A card changes nothing itself. It hands the wish of the owner to its host, and shows what the host says became of it.

The + beside **Projects** in the sidebar opens the first one, over any page. It is there while Macus is ready, the product offers the cards, and it is known which agents have access. The others open from the page of the project. [Cards over a page](README.md#cards-over-a-page) says what a card has to wait for, and what closes it.

| Card | What it says | Main button |
| --- | --- | --- |
| Open a project | A field for the repository, that Macus names the project after it, the agents with access, and that you still approve each container | **Open it** |
| Add an agent | In a yellow box, what the agent could then see and who uses it now. Then the agents that are not in the project. | **Add Codex** |
| Remove an agent | It can't see or use the project any more, its containers stay, its requests end and its normal is gone | **Remove** |
| Change the repository | A field with the repository. The project keeps its name, its containers and its agents. | **Change it** |
| Close a project | Its containers stay and can go on using memory and disk, agents can't see, use or delete them, requests end, and the name stays with the repository | **Close project** |

Opening, adding and changing the repository give access, so their button has a fingerprint if macOS confirms the owner. Removing and closing take access away and need no confirmation by macOS.

A card says only what is known at that moment. The frame takes it from the page and the sidebar:

| On the card | Known if |
| --- | --- |
| The repository or folder, memory and disk, the normal of an agent | The project was read since it last changed |
| The names of the containers | The list is current and complete, and has as many as the reading says |
| How many containers wait | Always, for the whole project |
| How many of them one agent asks for | It is the only agent of the project, or the current requests on **Now** account for all of them |
| The agents to choose from | They have access to Macus now. That their token ends while the card is open counts too. |

It leaves out a request, a normal or containers that are not there. If a container has no limit, it says that they can go on using memory and disk, without a number. The name of a container that waits is sealed, so the card says "Its request for a container ends".

### The repository

The field takes an address such as `acme/shop`, or with a host in front, such as `git.example.com/acme/shop`. Macus checks it again and gives the name.

| What is in the field | What the card does |
| --- | --- |
| A link, or anything with a character that only links have, such as `:`, `@`, `?`, `#`, `=` or `%`, or more than 255 characters | It empties the field at once and says that only an address works. A link can have a password in it, so the message does not repeat it, and Undo does not bring it back. |
| Spaces and other characters that no address has | It says so at once |
| Only one part, such as `acme` | It says so after the field loses the focus |
| The repository that the project already has | It says so, and there is nothing to change |
| An address that Macus refuses | It says so, and the focus goes to the field |
| A repository that already has a project | It names that project, and the main button becomes **Show project** |

Without another agent that has access, there is no field and no list. The main button is **Connect an agent** then.

### An answer

- The focus starts on **Cancel**. Return presses only what has the focus, and in the field it does nothing. A key that is still held from before does nothing. Escape closes the card.
- A wish goes out once. If nobody knows what came of it, the card says so, and **Check again** asks only for the result. After that the page says that it is not known.
- If the project changes while the card is open, the card shows it again with the focus on **Cancel**. A yes counts only one second later. This also holds after Macus refused an address, or if an agent has lost its access.
- **Each wish names the ID of the project that the owner saw.** If another project has the name now, the card says so and offers only **Close**. Nothing goes to the new project.
- After Macus has opened a project, its page shows. Every other card closes, and the page shows the change.
- If macOS does not confirm the owner, nothing was sent and nothing on the card changes.
- Before a wish goes out, the app looks once more whether the project, and the access of the chosen agent, are still what the card showed. If not, nothing goes out and the card says what changed.
- While nobody knows what an earlier change did, no other change of that project goes out. Only a new reading ends that.

### After the card is closed

Escape, a hidden window and quitting do not take back what was sent. From then on nobody watches the answer, so the page of the project says "Not known if it was closed", or "changed", until a reading that began after the answer. If the wish had not left the app yet, it does not go out. A reading starts by itself only if the page shows, or when the owner opens it. After a hidden window there is **Read again**.

| Answer | The card is still open | The card was closed before |
| --- | --- | --- |
| `Done` | The card closes, and the page follows Macus | The page reads the project again |
| `Opened` | The page of the new project shows | Nothing opens. The project is in the sidebar once Macus names it. |
| `Changed`, `Gone` | The card says so | The page reads the project again |
| `Unknown` | The card says so, with **Check again**, and so does the page | The page still says so, and reads the project again |
| `Exists`, `Refused`, `NoAccess`, `NotConfirmed`, `NotSent` | The card says so. After **Check again** the page no longer says that it is not known. | It is certain that nothing happened, so the page is as before |

For the + there is no page that could say it. If Macus opened the project, it is in the sidebar. An answer that comes after another installation was chosen changes nothing, also if a project there has the same ID.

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
| Any | Project and instance details are 288 px wide. Beside either panel the list shows Name and Status at 800 px, adds Type at 960 px and shows all four columns at 1,280 px. At least one column of tiles fits. |
| Page of at least 620 px without the sidebar | An open instance has its state in the bar. More than two addresses get a line of their own below both columns. |
| Less than 340 px for the instances, as at 800 × 540 | **Remove…** stands below the words of its agent. |
| Page of less than 620 px, as at 800 × 540 | The state stands below the name, as in "Running · default", and any address below both columns. A table that is too wide scrolls sideways. |

## Keys

| Where | Key | What it does |
| --- | --- | --- |
| Page of a project | Tab | From the bar to the instances, which are one stop, to the agents and to the buttons of the details |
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
| Card | Tab, Shift-Tab | Through the field, the agents as one stop, and the buttons. The focus stays inside. |
| Agents on a card | Arrows | Choose another agent |
| Card | Page Up, Page Down, Home, End | Scroll the middle, except in the field. The buttons always stay in view. |
| Card | Escape | Close it without a yes |
| Terminal | Control-Tab, Control-Shift-Tab | Leave the terminal. Escape and Tab go to the shell. |

After going back, the same instance is selected. A screen reader gets each instance with name, type, state and place in the list, and each action with the instance that it is for.

## For developers

| File | What it has |
| --- | --- |
| `project.rs` | The page: its bar, its keys and what it passes to the frame |
| `instances.rs` | The list, its columns, and what stands in its place |
| `project/tiles.rs`, `platform.rs` | The tiles, the one selection of both looks, and the platform below a picture |
| `project/beside.rs` | The details beside the instances |
| `project/agents.rs`, `agents/view.rs`, `agents/words.rs` | The agents of a project, its facts and its buttons |
| `project/agents/waiting.rs` | The outline for the containers that wait |
| `project/card.rs`, `card/view.rs`, `card/words.rs`, `card/address.rs` | The cards: what they know and send, how they look, what they say, and what the field takes. Outside the crate this is `project_card`. |
| `card.rs`, `card/picture.rs` beside `project.rs` | The measures, parts and pictures of both kinds of cards |
| `workspace/overlay/project.rs` | When a card opens and closes, what it is told, and what the page hears of the answer |
| `instance.rs`, `instance/agents.rs` | An open instance: facts, processes and agents |
| `shell.rs` | The tabs, and the panel around the terminal |
| `actions.rs` | Buttons, question and result of start, stop and restart |
| `creation.rs` | The form, its progress and its result |

- **One selection.** `Cursor` holds the instance, not its position, so it stays the same one when others come and go. Kit's table has a selection of its own, which follows it.
- **One reading.** The product reads one instance at a time. The page of an instance takes over the reading of the details, so do not end it in between.
- **Agents only when told.** `Workspace::receive_agent_projects` replaces all of them, and `offer_project_cards` gives the +, the buttons and the reading. Offer them again after another installation, lost access or a lost connection. The app calls neither. Scenes with invented projects are on the page Projects of the review app.
- **Answer only the read that was asked for.** Pass the reading back once to `receive_project_read` with that project, or with `None` on failure so the owner can try again. A new catalog or read, leaving the page, hiding the window or losing the connection cancels the old reading. After reconnecting, reading one project leaves the others stale.
- **One ID for one project.** `Workspace::agent_project` takes a name and an ID. Another project never has the same ID, also not under the same name. A press that began on one project does nothing on the next.
- **The frame has the card, the product has the `Host`.** `Workspace::offer_project_cards` takes a `project_card::Host` that sends a `Wish` once and answers with an `Outcome`, and a callback that starts a reading. The frame makes the card, gives it what changes, and takes it away. Macus has to refuse a wish whose ID is not that of the project any more, which it cannot do yet. After a change, send the new projects with `receive_agent_projects`, before or after the answer.
- **An answer that did not come.** The frame calls `Workspace::project_change_unknown` itself. The host only answers `Outcome::Unknown`. If nothing can be known about an answer, it must still answer, or the card waits.
- **No private text in a log.** `Project`, `Question`, `Wish` and `Outcome` have no `Debug`.
- **Nothing is sent from here.** Actions, the form and the shell ask the product through callbacks that the app sets. A test can count the calls.

The page **Projects** of the review app has each state of the pages and cards. There the + and the buttons open the cards in the same way as in the app, and what you say yes to changes only that scene. Only Macus is played.

To write the pictures of these scenes, run this with a fresh output directory. It writes 464 PNGs: 58 scenes in Light and Dark at 1280 × 820, 960 × 640 and 800 × 540, and at the first size with increased contrast too. A second argument chooses the scenes with that text in their name, such as `ProjectClose`.

```sh
TZ=UTC cargo run --locked -p design-review --example project_frames -- target/projects
```

For the other pictures with invented data in Light and Dark:

```sh
TZ=UTC cargo run --locked -p design-review --example overview -- target/projects Panel
```

In place of `Panel`, for the details, take `Instance`, `Action`, `Create` or `Shell`, or a scenario of Macus such as `Healthy`, `Empty`, `Many` or `Interrupted` for the page of a project.

### What differs from the approved pictures

The page and its card were compared side by side with the pictures *Project page*, *Open by hand*, *Add, remove, repository* and *Close a project*.

| Where | The picture | The app |
| --- | --- | --- |
| Cards | The page shows through the card a little | The card is solid, like the card with a request |
| Cards, page | Each agent has its own mark | One icon for every agent. The app shows no logo of another company. |
| Cards | A thin border inside a ring around **Cancel** | One ring, as on every button of the app |
| Remove, Close | "Its request for web-preview ends" | "Its request for a container ends". The name is sealed until the owner opens the request. |
| Cards | **web-build** before **postgres**, and up to 3 GiB of memory | The order and the numbers of the sample on the page behind the card |
| Cards | Only the first state | Also a wrong address, a repository that has a project, no agent, sending, a change, another project, one that is gone, and an answer that is not known. They use the box, the field and the buttons of the pictures. |
| Open a project | The main button can always be pressed | It is off until the field has an address, as is the one for a repository that did not change |
| Page | A database has a picture of its own | One picture for every container |
| Page | A container shows what its agent is doing | Only the state in Incus. The app does not know about tasks. |
| Page | The bar counts the container that waits | It counts what is there. The app never shows a request as an instance. |
| Page | Nothing below the instances | A line that says where start, stop and restart are |
| Page | The web address of the project, and its tasks | Left out until there is data for them |
| Page | The waiting container has its name | "New container". The name is sealed. |
| Page | Memory and disk that are in use | What the containers may use. The page says so. |

The design document calls **Close project** a red button. The picture has the same button as the other cards, and so has the app.

In the product nothing opens any of these cards, and there is no +.

### Not tried yet

The app in a real window with these pages and cards, a real Macus, Touch ID and VoiceOver. The pictures leave out the material behind the sidebar, the window controls and the shortcut beside Find, because the app sets its keys only when it runs.
