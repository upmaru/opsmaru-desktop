# Now

Now is the first page of Macus. It says whether Macus works and what you can do next, and it shows your instances and the agents with access: in the picture, and in the two lists below it. It says only what the app knows, so nothing about work in an instance or about what an agent is doing. [Requests of agents](#requests-that-wait) show only in the review app.

[`now::Now`](../../crates/workspace-ui/src/now.rs) is a [page of the workspace](README.md). The [overview](../overview.md#now-on-macus) has the meaning of each heading. Now on Omacus is another page.

## Heading and button

The heading is the state of Macus, in the words that the sidebar and Settings use too. While Macus is ready, the list decides what else is said.

| Situation | Sentence | Button |
| --- | --- | --- |
| Some or no instances run | "4 of 5 instances are running." | |
| No instances. The heading is "Nothing here yet". | "Create an instance, or connect an agent and let it create one." Only what is possible is named. | **Create instance**, if possible |
| No access to workloads | "Connect the app to see your instances." A card says what that allows and how to undo it. | **Connect to workloads** |
| Waiting for the first list | "Waiting for your instances." | |
| The list is not current | The reason | |
| No answer, with last known instances | "This is what it looked like at 10:48. Work may still be going on inside." | **Try Again** |
| Any other state | What it means | **Try Again**, if trying can help |

**Try Again** connects at once instead of after the waiting time. It starts and changes nothing in Macus.

Lines for a page that is gone, the place of the app, an upgrade, and an action or a creation stand between the heading or picture and the lists. The live region says a new heading with its sentence once. A new number of running instances is not announced.

## Picture

The ring is the Linux system on this Mac. Instances are inside it, and agents with access are outside, at the gate. The app does not know whether an agent is connected, so the picture does not say it.

- **Places.** There are five inside and three outside. When Now opens, running instances get the first places, then the order of the list decides. An instance keeps its place until it is deleted or you leave Now. **2 more** leads to the list.
- **Drawings.** A container and a virtual machine look different, and so do running and stopped ones. Anything else is an empty plinth. The label gives the name and the state.
- **Old data.** The picture is gray and the orb rests, also while Macus is ready but the list is not current. Each state says since when, such as "Running at 10:48", with a clock icon. The time is left out if it is not known.
- **While Macus starts,** the ring is empty and the orb thinks.

| Width of the page without the sidebar | Layout |
| --- | --- |
| 1,000 px or more | The heading beside the ring, and the lists side by side. The heading stands above the picture if its text does not fit, or if the page explains access to workloads. |
| Less | The heading above, the picture as wide as the page, and one list below the other |
| Less than 620 px | The same without labels in the picture |

[Pictures of the workspace](../pictures.md) describes the drawing itself.

## Requests that wait

**Only the review app shows this, with invented data.** The product does not read requests from Macus yet.

While an agent waits for the owner, the heading says who is at the gate. The sentence says what it wants and until when, and the button is **Review request**. This is about the request that ends first. **In progress** has a line for each request, in the same order. The other pages show how many there are, beside **Now** in the sidebar.

- **A press opens the card, and nothing else does.** A new request is counted and announced once. It never opens a card and never takes the focus. [Cards over a page](README.md#cards-over-a-page) says when a card has to wait.
- **What an agent wrote stays on the card.** The page has the agent, the kind of request, the project and the end. The name of a container is sealed, so it is not here.
- **The picture** has the agent at the gate. A request for a container also has a dashed outline inside the ring, at a free place. If no place is free, or the list of instances is not complete, there is no outline.
- **Ended requests** leave at once, also without a word from Macus.
- **Last known requests** are gray and cannot be opened. Another installation and lost access remove them.

| Where | The approved picture | The app |
| --- | --- | --- |
| Now, a project | A free place inside the ring | The same. Only a container gets an outline. |
| Now, both | A mark for each agent | One icon for every agent. The app shows no logo of another company. |
| Now, both | The heading beside the ring | Above it in a narrow window. At 800 × 540 the picture has no labels. |
| Now, both | Tasks and links to web pages | Left out until there is data for them |
| Sidebar, + | The + with its label below it | The label shows with the pointer over it. The focus has the ring of the whole app. |
| Sidebar, + | Only **Now** is shown with a number | The number is there on every page |

## Lists and small panel

**Instances** has every instance with its project and state, **Agents** every agent with what it may do and until when. A click or Enter on a row opens a small panel, and so does a click on a drawing or its label.

| Panel | Facts | Button |
| --- | --- | --- |
| Instance | Status, project, type, and the image if it is known | **Show in shop**, with the name of the project |
| Agent | Access, when it ends, and a note about an earlier token | **Manage…**, if the app can connect agents |

With old data the first fact is called "Last known". The panel shows what the lists already have. Opening it reads nothing from the instance and does not look up the access again.

**Show in shop** opens the project with that instance selected and its details beside the others. Only then does the app read the instance.

It opens below what it is about, or above or beside it if there is no room, and stays inside the page. If its text is too long, its middle scrolls. It closes when its instance or agent is gone. The list then has the focus, or Now in the sidebar if the list is empty.

## Keys

| Key | What it does |
| --- | --- |
| Tab | To **Connect an agent** and Find in the bar, the button below the heading, **Instances** and then **Agents**, as far as they are there. Each list is one stop. While Macus is ready and no agent has access, **Connect an agent** stands in place of the list of agents. |
| Up, Down, Home, End | Move in the list |
| Enter, Space | Open the panel. Its button has the focus, so the same key again goes on. Without a button **Close** has the focus, and the same key closes the panel. |
| Shift-Tab in the panel | From its button to **Close** |
| Tab beyond the panel, Escape | Close the panel |

After Escape, **Close** or a press beside the panel, the focus is where it was before. A screen reader gets the picture as one image with a summary, and Tab skips it, because the lists have everything that it shows. A row is a button with its name, project and state.

## For developers

| File in `now/` | What it has |
| --- | --- |
| `saying.rs` | Heading, sentence, button and announcement for each state. Nothing is drawn here. |
| `ring.rs` | What the picture shows, whether the heading fits beside it, and the dots behind it |
| `look.rs` | The small panel: its facts, its place and its focus |
| `waiting.rs` | The requests that wait: their words, their order and their announcement. `Workspace::show_waiting` replaces them. |

`Saying::new` decides from `Facts` alone. Add a state there, with a test for its words, and never in the drawing. Each button has a focus handle of its own, so a key that is still held cannot press another button that takes its place.

To write pictures with invented data in Light and Dark, without opening a window:

```sh
cargo run --locked -p design-review --example overview -- target/now Healthy
cargo run --locked -p design-review --example overview -- target/look Look
```

The first takes the name of any scenario of Macus in the [design review](../../README.md#offline-design-review). The second shows the small panel from the picture and from both lists, with old data and with very long texts.

The pictures leave out the material behind the sidebar and the window controls. Dragging the window, VoiceOver and a real Macus were not tried with them.
