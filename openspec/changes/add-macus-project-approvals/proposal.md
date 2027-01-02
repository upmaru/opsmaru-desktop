# Answer requests from agents, and see their projects

## Why

Macus plans [one project for each repository](https://github.com/upmaru/macus/tree/f9081cb/openspec/changes/add-agent-repo-projects), and exOS plans [limits that the owner calls normal](https://github.com/upmaru/exos/tree/e4b7302/openspec/changes/add-approved-normals). An agent then asks before it gets a project and before it creates a container. The owner has five minutes for a container and a day for a project. Until now both plans only have commands in a terminal for this.

On 30 December 2026 the owner approved the look of these screens. This change plans to build them.

On 3 January 2027 the owner decided [who confirms a yes](#owners-choices): Macus itself, and not the app. The plan follows that, and the [live topic](design.md#13-what-the-topic-says-and-what-it-does-not) that Macus has built since.

## What Changes

- **A request card.** It says which agent asks for what, starts with what is unusual, and has **Deny** and a yes. It opens from Now, and from a panel in the menu bar.
- **The normal.** A container can be approved once, or approved and made the new normal of this agent in this project. The second step shows all of it and lets the owner change the totals of the project. Macus still asks each time, and both steps say so.
- **The confirmation.** Macus has macOS ask for Touch ID or the password before each yes. The app asks nothing itself. It says what follows if nobody confirmed, or if the owner has not set this up yet. This also concerns **Connect to workloads** and an agent with **Allow changes**.
- **Projects.** The page of a project shows its agents, its limits and its repository. The owner can open a project, add or remove an agent, change the repository and close the project.
- **History.** Beside the gateway requests there is a list of what agents asked for. It includes what was refused for lack of room without a question.
- **Ready.** The first request to try asks for a project, because an agent without one sees nothing. An agent that can only look needs a project from the owner. The texts beside **Allow changes** say what holds with exOS.

**First usable result:** with sample data in the review app, every card and page. In the product, the first is a request that waits on Now and can be answered there.

**Nothing of this shows in the product until Macus has the routes for it.** With a Macus that has none, the app looks and works as it does today.

## Owner's choices

**Accepted on 30 December 2026, all six as recommended.** The owner accepted them by merging [this plan](https://github.com/upmaru/opsmaru-desktop/pull/122), whose text said that merging does so. Each can still change without changing the rest of the plan. The plans of Macus and exOS left the first three open or said the opposite, so they have to change for them.

Not part of this: the screens that were drawn after the approval of the design. The owner has received them and has not commented on them ([task 0.4](tasks.md#0-decide-and-agree)).

| # | Choice | Accepted | Why, and what it costs |
| --- | --- | --- | --- |
| 1 | May the app answer a request? | **Yes, through the `macus` command inside the app,** as it already gives agents access | No new way into Macus. The rule in Macus that its app changes nothing else has to change. A program that runs as you can use the same command, but it cannot confirm a yes (choice 3) |
| 2 | What may the app read for this? | **The projects, what waits, the preview of the one container request that you open, and how requests ended** | Macus plans never to give sealed content to its app, and the preview is sealed. This choice makes one exception. The app keeps it in memory while the card is open. What an agent sent and got back stays closed |
| 3 | Does a yes ask for Touch ID? | **Yes, or for the password of the Mac.** Deny asks for nothing. Since 3 January 2027 **Macus asks, and not the app** | One more step each time. The same question comes for a yes in a terminal, so running the command is not enough |
| 4 | How do you notice a request while the window is closed? | **A dot on the item in the menu bar.** The panel opens when you press it, never by itself | You can miss the five minutes. The agent can ask again. Notifications of macOS can come later |
| 5 | What do the bars for memory and disk of a project compare? | **What its containers may use, with the total of the normal** | exOS counts limits, not use. The approved picture shows the use, which only a new reading in Macus could give |
| 6 | Which past actions does History show? | **Requests for projects and containers, and how they ended** | Other actions of agents follow when Macus can report them |

**Accepted on 3 January 2027:** the five recommendations of [`allow-app-agent-requests`](https://github.com/upmaru/macus/blob/d479ac0c/openspec/changes/allow-app-agent-requests/design.md#what-the-owner-still-has-to-choose) in Macus. The [design](design.md#what-the-owner-chose-on-3-january-2027) says what each one changes here.

**Still open:** [five small questions](design.md#questions-for-the-owner) about what the app shows. The plan follows the recommendations until the owner answers.

## Capabilities

### New Capabilities

- `macus-requests` covers waiting requests, the card, the answers, the normal, the panel and what happens when an answer is not confirmed.
- `macus-agent-projects` covers what a project page shows about agents and limits, and how the owner changes it.
- `macus-agent-history` covers the list of what agents asked for.

### Modified Capabilities

- `macus-agent-connection`: the texts of Ready depend on how Macus lets agents work, and the first request changes with it. **Allow changes** can need a confirmation.
- `macus-enrollment`: **Connect to workloads** can need a confirmation.

## Impact

**Macus and exOS first.** The [design](design.md#what-macus-and-exos-must-provide) lists what each part needs. Macus has merged the right of the app to answer and the live topic with projects. The requests for containers in it are built and not merged. The commands for the app and the confirmation are planned and not built, so names and fields can still change. The amounts of a refused request are in no plan of exOS yet. There are also [questions to Macus](design.md#questions-to-macus).

The change touches `crates/workspace-ui`, `crates/design-review`, `crates/observation`, `crates/macus`, `crates/macus-helper` and `crates/desktop`. Omacus gets none of it. It uses no further framework of macOS, because Macus asks for the confirmation. It adds no server, no stored setting and no access for an agent.

It builds on [`adopt-macus-app-layout`](../adopt-macus-app-layout/proposal.md), which left these places free, and carries out what `route-workloads-through-exos` in Macus asks of the app's texts.

## Not included

- Letting containers run without a question. Macus turns that on only after a test with a real agent.
- A page for one normal, to change or withdraw it without a request
- Which containers a normal approved, and by which version
- Tasks, reviews of files, permissions and models
- Notifications of macOS
- Setting up the confirmation. That is a command in a terminal, which the app only shows
- Approving anything on Omacus
