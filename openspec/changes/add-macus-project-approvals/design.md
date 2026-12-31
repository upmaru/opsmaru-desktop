# Design

## Context

This plan was written on 30 December 2026 against `ebb0ccf` here, and compared with two plans that were merged on that day: [`add-agent-repo-projects` of Macus at `f9081cb`](https://github.com/upmaru/macus/tree/f9081cb/openspec/changes/add-agent-repo-projects) and [`add-approved-normals` of exOS at `e4b7302`](https://github.com/upmaru/exos/tree/e4b7302/openspec/changes/add-approved-normals). Neither is built. **Nothing here was run against them.**

What they say that matters here:

| Fact | What follows |
| --- | --- |
| A request for a project waits a day, one for a container five minutes | The card says until when. A container request can end while it is read |
| The repository is a claim of the agent | Every place that shows it says so |
| An agent can name a folder instead of a repository, by its own name and never its path | The card and the page say folder. Two folders of the same name can be different ones, so the request of another agent never leads to this project. The owner can still add another agent by hand |
| The owner can also name restricted projects that they made themselves | They have agents and limits, but no repository, and the app cannot close them |
| After a no, the agent cannot ask for the same address for a day | The app says so after **Deny**. The owner can open the project by hand |
| A request to join a project shows its containers to another agent | It gets a card with other words, another picture and a warning first |
| The preview of a container is sealed. Macus opens it for one answer | The app asks for it when the owner opens the card, and never beforehand |
| Values that may be passwords are named and not shown | The card names the setting and says that its value is hidden |
| A decision names the digest of the plan, and a new normal also the version that the owner saw | The app sends back what it got with the card. It never builds one itself |
| Automatic approval stays off until a test with a real agent has passed | Every text says that Macus asks each time |
| All commands of the owner go over the control socket, and none is a route of the gateway | See [decision 1](#1-how-the-app-reads-and-answers) |

## Goals / Non-Goals

The owner can answer in the app, and knows what a yes means before they give it. A request can never be approved by accident, by a late change or by a repeated press. The app shows only what Macus reported.

The app does not decide what is normal, does not compare amounts and does not remember an answer. It never answers by itself.

## Decisions

### 1. How the app reads and answers

*Owner's choices 1 and 2.*

| Step | Way | Contains |
| --- | --- | --- |
| What waits, which projects there are, and how agents work | One live topic of the gateway for the owner, on the connection that the app has | For each request its ID, kind, agent, project, time, end and result. For each project its name, state, steps of opening, and its agents with whether their access is confirmed. Whether agents work directly or through exOS. No preview, no repository and no text from an agent |
| Open the card | One fixed request of the bundled `macus`, for this ID | Everything on the card |
| Answer | One fixed request of the bundled `macus` | The ID, the decision and what identifies the card that was shown |
| Repository, limits and normals of one project, and past requests | A fixed request of the bundled `macus`, when the owner opens the page, presses **Read again** there or has changed the project | What the page shows |

The app already runs this helper for the access of agents, with the same checks of the executable, the same limits and a control socket that only the owner can use. So answering needs no new way into Macus.

**The helper runs only after a press of the owner,** as the rule in Macus demands today. A new request and a change in the topic never start it. The one reading of the agents' access after each start stays as it is, and reads no request and no project. If the topic reports a change of a project whose page is open, the page says that its limits may be old and offers **Read again**. The answer to a decision has the present request in it, so a changed normal needs no second reading.

**A card can be older than the normal.** The normal can change while a card is open, and the app learns that only from the answer. That is safe: **Approve once** approves exactly the container on the card, whatever the normal is, and a new normal names the version that the owner saw, so exOS refuses an old one.

- **Alternative: a route of the gateway for the app's credential.** Rejected. Macus plans none, and it would turn a credential that can only read into one that approves.
- **Alternative: no live topic, and ask every few seconds.** Rejected. The app does not poll, and a helper process each time is too much for it.
- **Alternative: the card in the live topic.** Rejected. The preview would then lie in every open connection, also when nobody looks.

**The rights of the app.** It may do exactly this: list and open what waits, answer it, open a project, add or remove an agent there, change its repository and close it. It cannot turn on automatic approval, read what an agent sent, or change a normal other than with an answer.

### 2. What a request can be

| Kind | Title | First on the card | Yes |
| --- | --- | --- | --- |
| Open a project | Open a project for Claude Code? | Nothing. The points follow | **Open it** |
| Open it again | Open billing again for Claude Code? | When it was closed, and how many containers are still in it | **Open it again** |
| Join a project | Let Codex into Claude Code's project? | Yellow: what Codex could then see, with the containers by name | **Let it join** |
| No place | Open a project for Claude Code? | Yellow: 64 projects are open, so one has to be closed first | None. **Show projects** goes on |
| Container above the normal | Let Claude Code create web-preview? | Orchid: only the amounts that differ, each with the normal | **Approve once**, or the new normal |
| Container without a normal | The same | Orchid: there is no normal yet | **Approve once**, or the normal |
| Container inside the normal | The same | Green: it could later run without a question | **Approve once** |
| Container that always asks | The same | The reasons of [decision 4](#4-why-macus-asks) | **Approve once** |

The approved card for joining says "2 containers of Claude Code". Macus does not know who made a container. The app says how many there are, their names, and which agents use the project.

### 3. The card

**In the window** it lies over the page in the middle, 540 px wide, and the page behind it is dimmed. It is part of the page and no sheet of macOS, because a sheet that opened in the background never appeared. From top to bottom:

1. A picture of 76 px, the title, and one line with the reason and the time. The picture is an empty place for a project, a dashed container for a new container, and a solid one with the mark of its agent for joining.
2. The colored box with what is unusual.
3. Points with an icon, a bold line and a gray line: what it is, which files and network it reaches, what the project has now.
4. The exact request in a dark box, as Macus reported it.
5. For a container, one row with an arrow for the third choice.
6. When it ends, **Deny** and the yes. **Deny** has the focus.

If it does not fit, everything above the third choice scrolls, and the card opens at its top. The third choice and the buttons always stay in view, below a line.

**What floats in a window is solid** in this app, because GPUI cannot blur its own window. The approved picture has a translucent card. This is a difference that stays.

**What came from an agent is only text.** The name, the reason and the repository show control and direction characters visibly, have a limit in length and are never a link. The reason may wrap and ends after 200 characters. The reason is the description that the agent gave the container. If it gave none, only the time stands there.

**Its model** is plain data in `request.rs`, and the view asks nothing itself:

| Type | Holds |
| --- | --- |
| `Request` | ID, agent, time, end, what it `Wants`, and the exact request |
| `Wants` | One of the kinds in [decision 2](#2-what-a-request-can-be) |
| `Container` | Size, image, what the project has now, every reason why Macus asks (`Why`), and the normal that Macus suggests |
| `Answer` | Deny, approve, or approve with a normal |
| `Outcome` | What the product says about an answer: done, opening, changed, not possible as the normal, ended, not confirmed by the owner, not sent, or unknown |
| `End` | Why a request ended without an answer here: its time, lost access, or an answer elsewhere |
| `Opening` | How far a project is, with the time of each step |
| `Host` | What the product supplies: send an answer, check what became of one, go on after a failed step, cancel, whether macOS confirms a yes, and the clock |

`Card` draws it in the window or in the menu bar. When the owner is done, it says whether the card just closes, goes on in the window, or leads to the projects.

**Rules against an accident:**

- Return presses the button that has the focus, and that is **Deny** when the card opens. The press that opened the card does not count for it, also if the key is held. No shortcut gives a yes.
- Escape closes the card. The request goes on waiting.
- A card shows one request. Another one never takes its place, and an answer never opens the next.
- If an answer or **Check again** brings back changed content, the card announces it and ignores both approval and denial for one second. Either button may have moved under the pointer. On an ordinary update to a waiting request only approval waits for a second before a click counts.
- An answer is sent once. While it is under way, both buttons are off.

**The yes** asks for Touch ID or the password of the Mac first (choice 3). If the owner cancels, nothing is sent and the card stays. The fingerprint is on the button because this check happens. The app says nowhere that it protects against programs that run as the owner.

### 4. Why Macus asks

exOS gives a list of reasons, so several can be true. The card has one box with a line for each, the first of this table on top. The box is yellow if one of its lines is yellow.

| Reason of exOS | Words | Color |
| --- | --- | --- |
| `hidden_value` | "Macus can't show you everything", with the names of the settings | Yellow |
| `low_memory`, `low_disk` | "Little memory is free now", "Little disk is free now" | Yellow |
| `restricted` | "Always asks", with what the setting does | Orchid |
| `unlimited_instance` | "The total of shop isn't known", because a container there has no limit | Orchid |
| `above_normal` | "Goes beyond your normal", with the amounts | Orchid |
| `no_normal` | "No normal yet" | Orchid |
| `automatic_off` alone | "Inside your normal" | Green |
| One that the app does not know | "Macus asks for a reason that this app doesn't know", with its name | Yellow |

**A list of Macus that is empty or missing is refused,** before there is a card. So a missing reason never looks like the green box, and such a request has no yes. `automatic_off` alone is the green box. Beside another reason it has no line of its own, because it only says that Macus asks each time, and the second step says that too.

In the model of the card, a container without a `Why` is the green box. The Data track makes that only from `automatic_off` alone.

The third choice is offered only for `above_normal` and `no_normal`, only if Macus sends a suggested normal, and never beside `hidden_value`, `restricted` or an unknown reason, because exOS refuses a normal there. The suggestion also has to belong to this request: it has all images of the normal before and the one of the request, and for each limit the larger amount, and only its totals may be larger. If it is anything else, or has something that the second step cannot show in full, there is no third choice. The app never corrects a suggestion, and the answer is made from the values that were shown. With one of the other reasons alone the request is inside the normal already.

### 5. The second step

"Make this the new normal?" takes the place of the card, with the same request and end. It shows everything that would then be normal:

- **Each container:** CPUs, memory, disk, every image with its date, network. What grew says what it was, and a new image says that it is new. Two images of the same release and day also show the start of their fingerprints.
- **All containers in the project together:** four fields for containers, CPUs, memory and disk. They start with room for three of this size and never less than before, which is the suggestion of Macus. The limits of each container are those that exOS suggests.
- **A gray box:** Macus still asks each time, and turning that off is not available yet.
- **Back** and **Approve and make this the new normal.** For a first normal, "the normal" in both places.

A total that is not a number, is smaller than this request with what is there already, or is larger than Macus allows is marked at its field, and the yes is off. The end of the request goes on counting. **Back** keeps the numbers until the card closes.

If Macus says that the normal changed meanwhile, nothing was approved. The card opens again with the new amounts and says so. If it says that this cannot become the normal, the card returns without the third choice.

### 6. After an answer

| What Macus reports | The app shows |
| --- | --- |
| Denied | The card closes. Now has a line. For a project it says that the agent can't ask for this address again for a day |
| A container is approved | The card closes. Now follows it: starting, running, failed or not known. An approval never counts as created |
| A project is being opened | The steps with their times. Closing the card does not stop it. **Cancel** does, and the app asks for nothing more |
| A step fails | Which one, that the yes is kept, **Try again** and **Cancel** |
| The time ran out, or the agent lost its access | "web-preview wasn't created", with the reason and **Close**. If the card is not open, only the line in History |
| Somebody answered elsewhere | The answer that counts, and **Close** |
| No answer, or one that the app cannot read | "Did your answer arrive?" with **Check again**, which only asks. The app sends an answer again only when the owner gives it again |

**A request that can't be shown** is one whose answer the app refused while reading. The app learns that only after a press, so the request stays on Now, in the number and in the dot until Macus says that it ended. In place of the card, the window or the panel shows the form of *Card, ended*: "This request can't be shown", the agent and the time, a yellow box "Macus sent something that this app can't read" with "Nothing was approved. It ends by itself at 10:52.", and only **Close**. There is no answer, because nobody can see what it would be for. The line to the other requests stays in the panel.

While Macus or exOS does not answer, waiting requests stay as last known, in gray, without a way to answer.

### 7. Now and the sidebar

These follow the approved Now. **With a request** the heading says who is at the gate, the sentence says what they want and until when, and the main button is **Review request**. The picture has the agent at the gate and, for a container, a dashed one at a free place. **In progress** has a line for each request, the one that ends first on top. The sidebar has their number beside Now.

This changes when "Macus is ready" shows, and nothing else on the page. Without a request, Now stays as it is.

### 8. The panel in the menu bar

A press on the item opens the menu today. **If a request waits, the item has a dot, and a press opens a panel** 420 px wide under it with the card that ends first. Below the card, one line leads to the others and to the menu. Without a request a press opens the menu as today.

- The panel is a window of its own, so it can be translucent as in the approved picture. It does not open the main window and closes with Escape or a press beside it.
- The third choice says that it opens Macus, because the second step is too high for the panel. It opens the main window with that step and closes the panel.
- The panel and the window never show the same request at once. Opening it in one closes it in the other.

**A trial comes first,** because GPUI Kit has no such window here yet. It has to show that a panel opens while another app is in front, takes keys, keeps the focus ring and VoiceOver, closes correctly and does not bring the app forward. If it fails, a press opens the main window with the card, and the owner decides again.

### 9. The page of a project

A project that Macus reports as one for agents has more than others, also if the owner opened it with the +:

| Place | Content |
| --- | --- |
| Below the instances: **Agents** | Each agent with what it can do there, its normal in one line and **Remove…**, then **Add an agent…** |
| At the right, while no instance is selected | Name and state, the repository with who says so, containers, memory, disk, how approval works, **Change repository…** and **Close project…** |

Selecting an instance shows its details in the same place, as now. Escape returns to the project.

- **Bars** compare what the containers may use with the total of the normal. With several agents, the largest total counts, because each total covers the whole project. Without a normal there is only the number. A container without a limit makes it "not known".
- **An empty project** is in the sidebar too, because now Macus reports it. Today only projects with instances are.
- **All other projects,** such as `default`, those of Docker and those made with the native client, keep their page. They get neither agents nor buttons here.
- **Restricted projects that the owner made** and named for agents show their agents and limits. They have no repository, and the page says that Macus did not make them. **Change repository…** and **Close project…** are missing, because Macus closes these only with a command of their own.
- **A project that is gone from Incus,** for example after a restored data disk, says so and shows the command with which the owner makes it again, empty. The app has no button for this rare case. If the owner opens the repository with the +, the card leads to this page.
- **Tasks** in the approved picture wait for their own data and are left out. So is the web address.

| Card | What it says | Yes |
| --- | --- | --- |
| Open a project | A field for the repository, that Macus names the project after it, a list of agents with a check | **Open it** |
| Add an agent | Yellow: what it could then see. The agents that are not in it | **Add Codex** |
| Remove an agent | It sees nothing there any more, the containers stay, its requests end, its normal is gone | **Remove** |
| Change the repository | One field. The name, the containers and the agents stay | **Change it** |
| Close a project | Its containers stay and may go on using memory and disk, agents see nothing, requests end, the name stays with the repository | **Close project** |

A repository is an address such as `acme/shop`, or with a host in front. The field refuses a link, because one can have a password in it, and says so without repeating it. Macus checks the address again and gives the name. The + opens projects for repositories only.

**The + beside "Projects"** is 24 px, has the label "Open a project" and is a stop for the arrow keys of the sidebar after the heading. It is there only if Macus can open projects. Find and the menus get no entry for it in this change.

Opening, adding and changing the repository ask for Touch ID like any yes. Removing and closing do not, because they take access away.

### 10. History

The title bar gets a switch between **Actions** and **Gateway requests**, as approved. It appears when Macus can report actions. The list, the days and the details panel are those that History has.

A line has the time, the agent, what it asked for, how that ended and its state. **Two words stay apart:** "Denied" is a no of the owner or of the settings, "Refused" is a request for which there was no room and nobody was asked.

The details of a refused one say what the agent wanted, what was left and what helps: stop or delete a container, or give Macus more memory. exOS reports only `capacity_exceeded` in its plan, without amounts. **Until it reports them, the line says that there was no room, and the amounts are missing.** The app does not work them out.

### 11. Ready

Which texts are true depends on how this Macus lets agents work, so the app takes that from Macus and never from its version. If the running Macus is older than the app and cannot say it, the answer is `null`. That is no "directly": Ready then has its present state for a Macus that is too old.

| Text | Agents work directly, as today | Agents work through exOS |
| --- | --- | --- |
| **Allow changes** on | The present text | "This agent can ask for projects and for containers in them. You approve each one. It can't change, stop or delete instances or run commands in them." |
| **Allow changes** off | The present text | "While this is off, the agent can only look, and only in the projects that you give it. It sees the names of settings, but no password stored there." |
| First request, changes allowed | "List my Macus instances" | "Ask Macus for a project for this repository" |
| First request, look only | The same | None. "It can only look, so it sees nothing until you give it a project." with **Open a project…** |

These texts can be needed before the app can answer. Until then they say that the owner answers in a terminal, and the line for an agent that can only look has the command instead of **Open a project…**.

The command for the terminal and the three tabs stay. For Codex and other clients the sentence names them, as today. The panels of an agent on the map and on Now say the same as Ready, because these words are in one place.

What an agent can do in a project comes only from what exOS confirmed. Three states are new: exOS does not answer, the owner has to agree again after agents changed their way, and an earlier access has not ended everywhere yet. Each has its sentence, and none of them counts as access.

The answer of `mcp client list` has new fields and other scopes with exOS. The app accepts both forms, and refuses one that contradicts itself. This is task 2.13 of `route-workloads-through-exos`, which leaves it to a change here.

## What Macus and exOS must provide

"Planned" means that it is in one of the two plans, and not built. The names are those of the tasks there.

| Needed here | From | State |
| --- | --- | --- |
| The app may answer requests and change projects | The rule about its app in Macus, in a change of its own like `allow-app-instance-creation` | **Missing** |
| Waiting requests, projects and how agents work in a live topic for the owner, without sealed content | Macus, beside 2.2 of `route-workloads-through-exos` | **Missing** |
| The preview of one waiting request for the app | Macus, 2.11 there. Its design says that the app never gets sealed content | **The opposite is planned** |
| Requests for projects, answers, projects, agents, repository and closing | Macus, 1.1, 1.4, 1.5 and 3.1 of `add-agent-repo-projects` | Planned as commands. Each needs a fixed form with `--json` and without a question in the terminal |
| Reasons, amounts that differ, use, suggested normal, decision with a normal | exOS, 1.3 to 1.5 of `add-approved-normals`. Macus, 2.1 of `add-agent-repo-projects` | Planned |
| Name and date of the image | Macus, the same | Planned |
| How a request ended | Macus, 2.11 of `route-workloads-through-exos` | Planned for the command |
| Wanted and left amounts of a refused request | exOS, beside 1.4 of `add-approved-normals` | **Missing** |
| Whether agents work directly or through exOS | Macus, `workload_route` beside `clients` in `mcp client list --json`, also while no agent has access | Built, in [Macus `19169c8`](https://github.com/upmaru/macus/pull/189) |
| Where an agent can look and ask, whether it needs a new agreement, whether an earlier access has ended | Macus, `project_access`, `agreement_needed`, `withdrawal_outstanding` and `exos_answers` there | Built with fixtures |

Task 0.3 asks for the missing ones before the parts that need them begin.

## Private content

The preview, the reason and the repository are in memory only while a card or page shows them. They are not in a log, an error, a file, the clipboard, the title of a window or the item in the menu bar. Their types print nothing about them. Closing the card, hiding the window, another installation or lost access drops them. A screen reader gets what the card shows.

## Build order and files

The card, the pages and the texts are built now with sample data and are only in the review app. The product gets them when the data is there.

| Track | `crates/workspace-ui/src` | Other files |
| --- | --- | --- |
| Card | `request.rs`, `request/` | `crates/design-review/src/requests.rs`, `docs/workspace/requests.md` |
| Project | `project.rs`, `project/` | `crates/design-review/src/projects.rs`, `docs/workspace/projects.md` |
| History | `history.rs`, `history/` | `crates/design-review/src/history.rs`, `docs/workspace/map.md` |
| Ready | `ready.rs`, `ready/`, `access.rs`, `map/agents.rs` | `crates/design-review/src/agents.rs`, `docs/workspace/setup.md` |
| Now and frame | `now.rs`, `now/`, `sidebar.rs`, `page.rs`, `workspace.rs` | `crates/design-review/src/waiting.rs`, `docs/workspace/now.md`, `docs/workspace/README.md` |
| Panel | None | `crates/desktop/src/menu.rs`, `crates/desktop/src/panel.rs`, `crates/design-review/src/panel.rs`, `docs/macus.md` |
| Data | None | `crates/observation/src/requests.rs`, `crates/macus/src/waiting.rs`, `crates/macus-helper/src/requests.rs`, `crates/macus-helper/src/projects.rs`, `crates/desktop/src/requests.rs`, `agents.rs` in the crates that have it, `docs/macus-helper.md` |

- **Task 3.1 brings three contributions to the project page in one pull request.** Only the review app supplies sample projects for agents. The product keeps its existing pages.
  - **Project** owns the page, its details, agents and tests in `project.rs` and `project/`, the scenes in `crates/design-review/src/projects.rs` and the guide in `docs/workspace/projects.md`. For 3.1 only, Project also adjusts the table in `instances.rs` so **List** uses compact columns when project details take up space beside it, just as it does for instance details. Project blocks confirmation of an action on a replaced instance in `actions.rs` and checks the old question and console in `actions_tests.rs` and `shell_tests.rs`.
  - **The frame** includes empty agent projects in `sidebar.rs`. In `workspace.rs` it passes connection changes to the project page, clears its data on loss of access or a change of installation and asks it to drop private details when covered.
  - **Ready** shares the sample grants in `crates/design-review/src/agents.rs` with the project scenes and adds `BothChange` for two agents that can ask for changes.
  - Before the next change to one of these shared files, check the overlapping edits against merged `develop` and rerun the affected checks. Independent work can continue in parallel.
- **The view of a card belongs to the Card track.** It has a model of its own, made only from given data, and gives back what the owner chose. The cards of the Project track use its frame: picture, title, box, points, field and buttons. The Data track turns answers of Macus into that model.
- **Shared by all:** `icons.rs`, `icons.json`, `scripts/candidate.py` and `crates/design-review/src/main.rs`. The Card track started first and adds what it needs there. Task 1.1 comes after its first pull request and adds the rest, with one empty scene file for each other track. After that no track changes these files.
- `page.rs` and `workspace.rs` belong to the frame. No other track changes them.
- **Turning the parts on** joins the tracks in `crates/desktop` and the frame, so the tasks of section 9 come one after another.

### Ready and the frame in task 5.1

One pull request carries both contributions so the three views use the same words. Only the review app selects the project route with sample data. The product keeps the direct route.

- **The frame** adds `Facts.agent_route` in `page.rs` and fills it from Ready in `workspace.rs`. The same track uses it on Now for the agent row in `now.rs`, the panel in `now/look.rs` and the agent’s note on the ring in `now/ring.rs`.
- **Ready** owns the route and shared words in `access.rs`, the controls and texts in `ready.rs`, `ready/view.rs` and `ready/words.rs`, and the tests of all three views in `ready/tests.rs`. Its sample scenes live in `crates/design-review/src/agents.rs`.
- **Ready** also owns the agent panel and its tests in `map/agents.rs`. For 5.1 only, its changes in `map/page.rs` and `map.rs` pass the route to the graph and refresh it when the route changes.

Before the next change to a file shared here, compare the overlapping edits with what has merged into `develop`. Keep both contributions and rerun the affected checks. Independent files can proceed in parallel.

## Matching the approved design

The owner approved pictures of these screens in Light and Dark. They are not in this repository, so the tasks use these names:

| Name | What it shows |
| --- | --- |
| Now, a project | Now with Claude Code at the gate, an empty place in the ring, and the request in the list |
| Now, a container | The same with a dashed container |
| Card, open a project | An empty place, four points, the exact request, **Deny** and **Open it** |
| Card, join | The mark of Claude Code on its container, a yellow box, three points |
| Card, above the normal | A dashed container, an orchid box with three rows, points, the exact request, the third choice |
| Card, first container | The same with one line in the box |
| Card, inside the normal | The same with a green box and no third choice |
| Second step | Limits of each container, four fields, a gray box |
| Card, further states | Opened again, no place, opening, a failed step, a small window |
| Panel | The card under the menu bar, 420 px wide |
| Project page | Agents below the instances, facts and buttons at the right |
| Close a project | Four points and a red button |
| History, refused | A list of actions with one refused line and its details |
| Ready, first request | The tab of Claude Code with a sentence to say |
| Ready, look only | A tab with a line that leads to a project |

These were drawn after the approval. They use the approved parts, but **the owner has received them and has not commented on them**:

| Name | What it shows |
| --- | --- |
| Sidebar, + | The + beside **Projects** with its label |
| Open by hand | A field, and a list of agents with a check |
| Add, remove, repository | The three other cards of a project |
| Card, reasons | Always asks, a hidden value, no limit, little memory |
| Card, ended | The normal changed, the time ran out, no access, an answer that was not confirmed |

The card for a folder is not drawn. It is *Card, open a project* with "Claude Code says it works in the folder notes" and without a repository.

**One part is new:** the list of agents with a check inside a card. The approved design has such a list only in the menu for choosing a machine.

Known differences from the pictures: Now says that an agent wants a container in a project and leaves out its name, because the name is part of the sealed preview, a card in the window is solid, memory and disk compare what containers may use, the box for joining does not say who made the containers, and tasks and the web address of a project are missing. Every pull request lists what else differs.

## What stays the same

Creating an instance yourself, start, stop, restart and the terminal need no request. The first run, enrollment, the gateway requests in History and everything on Omacus stay. With a Macus without these routes there is no switch, no +, no count, no section and no text about them.

## Risks

- **Both plans can change.** Views take their own model, so a changed field stays in the Data track. The texts are tested in one place.
- **Five minutes are short.** A dot is easy to miss. The agent can ask again, and nothing is created without a yes.
- **An owner who always says yes.** The box with what is unusual comes first, **Deny** has the focus, and the new normal always needs its second step.
- **An agent chooses names and reasons** that try to mislead. A reason never stands in the box, a name there is only a name, and the exact request is always visible.
- **Touch ID can look like more than it is.** The texts do not promise anything about other programs.
- **The card is high.** With three amounts that differ it has about 730 px. In a smaller window its content scrolls, and the choices stay.
