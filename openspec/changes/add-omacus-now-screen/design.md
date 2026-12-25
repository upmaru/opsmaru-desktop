# Design

## Context

At `a949e3b`, both products share Overview and Connection. Macus also has Instances and Access history. The Linux build has no live adapter and shows **Adapter unavailable**.

The owner contract supplies a `target`, which is an ExOS host ID, and a `health` of `starting`, `ready` or `failed`. `ready` means that the service recently reached ExOS. It says nothing about agents, permissions or waiting requests. See the [proposal](proposal.md) and [requirements](specs/now-screen/spec.md).

The [service](https://github.com/upmaru/omacus/blob/596cb97f87c7df87d3618232706f31fe736eae5a8942e5e6e98f92528ed43e0f/docs/status.md) and its `omacus status` command are merged and can be built from source. Setup and the systemd unit have [merged](https://github.com/upmaru/omacus/pull/9) since. There are no packages yet.

## Goals / Non-Goals

Answer one question at a glance: does Omacus work on this computer, and if not, what happened? Build the screen and sidebar that later data can join. Do not hint at features that are missing, change Macus or add an action.

## Decisions

### Say one thing

Now combines the connection and the health into one situation. Each has a heading, a sentence and a word for the sidebar. The heading names Omacus, so it also works when a screen reader announces it alone.

| Situation | Heading | Sentence | Sidebar |
| --- | --- | --- | --- |
| Connected, ready | Omacus is ready | The service can reach ExOS. | Ready |
| Connected, starting | Omacus is starting | The service is running but hasn't finished checking ExOS. | Starting |
| Connected, failed | Omacus can't reach ExOS | The service is running but can't serve requests. Its log has the reason. | Failed |
| Connecting | Connecting to Omacus | Nothing has been verified yet. | Connecting |
| Stale, checking again | Checking Omacus again | This is the last known status. | Connecting |
| Stale, connection lost | Omacus isn't answering | The connection was lost at 14:02. This is the last known status, and the app keeps trying. | Not answering |
| Offline, not running | Omacus isn't running | Nothing is listening on this computer. This app keeps checking. | Offline |
| Offline, no response | Omacus isn't responding | The service didn't answer in time. This app keeps trying. | Offline |
| Setup required | Omacus isn't set up | This computer has no Omacus service. Set it up first, then this app connects. | Not set up |
| Denied, another owner | No access to Omacus | This account isn't its owner. | No access |
| Denied, not verified | Omacus can't be verified | Another program may be answering in its place. Nothing was read from it. | Not verified |
| Incompatible version | Omacus and this app don't match | They use different versions of the connection. Update both. | Incompatible |
| Incompatible reply | Omacus sent an unreadable reply | Nothing from it is shown. Check for updates. | Incompatible |
| No adapter in this build | This build can't connect to Omacus | Nothing on this computer has been checked. | Not checked |

Colors and icons keep their [current meaning](../adopt-upmaru-design/design.md#give-each-state-one-color): green for ready, cyan for starting and connecting, amber for not answering, gray for not set up and not checked, and red for the rest. A connected but failed service is red. Overview shows a green **Connected** badge for it today. Macus keeps that badge, because its health is a separate reading.

The shared model also has a stopped health and an outdated version. The Omacus contract can produce neither, so Now treats both as an unreadable reply.

Now never says "all quiet" or "nothing needs you". The app cannot know that yet.

### Show facts only when there are some

| Situation | Below the sentence |
| --- | --- |
| Connected | **ExOS host** and its full ID |
| Stale | A **Last known** heading, then **ExOS host** and **Status** |
| Any other | Nothing |

Freshness, scope and installation are not rows. The heading already says whether the status is current, the scope is always status only, and Omacus has one fixed installation. This computer in the sidebar identifies it.

A status that repeats every 10 seconds changes nothing on screen. If the host changes, the old one disappears before anything about the new one is shown.

Alternatives for the empty space below:

- **Leave it empty (recommended).** It is plain, but everything on it is true.
- Draw the ring and floor of the future map with only the host on it. It looks closer to the design, but an empty floor reads as "nothing is running".
- Show the glass orb. It claims nothing, but its art is not in this repository, and its poses mean working, resting and waiting for a person. Add it with the first data that has those meanings.

### Give reasons a type

The adapter sends its reason as a line of text today, such as "The service refused this owner". Now needs different headings for a refused owner and for an impostor. Choosing them by comparing text would break without a compile error.

Add typed reasons to the shared observation for offline, denied, incompatible and stale. The adapter picks the reason and the view owns the words. Showing a general heading with the adapter's text below it would avoid the new type, but "Access denied" is wrong when the program that answered is not Omacus.

The stale reason separates two cases. The app closes its own connection when the window is hidden, and starts again when the service replaces its socket. The next look is then stale for a moment, although nothing was lost. Say **Checking Omacus again** until the first attempt ends. If it fails, say that Omacus isn't answering. A connection that was lost before the window was hidden stays lost, with its time, until the service answers.

Record the time when a connection is lost, by this computer's clock. Keep it through failed retries and drop it with the status. Show the date too if it was on another day. The client's own time zone comes from `jiff`, which GPUI Kit already links, so nothing new is downloaded or shipped.

### Offer no button

The app retries by itself after 1 to 30 seconds and when the socket changes, so **Try again** would rarely do anything. The app cannot start the service, set it up or open its log. Now therefore has no action until something waits for the owner. A button would also need a new request to the adapter.

### Put the heading with the content

The appearance selector takes 264 px of the header. At 800 px that leaves 268 px for a title, and "Omacus and this app don't match" does not fit. On Now, keep the selector in the header, leave the rest of it empty and start the content with the heading, which can wrap. It is the only level 1 heading and uses the page title size. "Now" stays the name of the open page in the sidebar. The host appears once, in full.

The other choice was "Now" in the header with the situation as a second heading. It spends the largest text on a word the sidebar already shows.

### List a place only when it has data

The sidebar starts with one entry. That is little, but an entry that opens an empty page is worse. Remove the **Workspace** label above the list on Omacus, since it would label one item. The mark and product name stay at the top, because Omarchy windows usually have no title to show them.

An entry may appear when all of these hold:

1. A published Omacus contract supplies its data, and the verified service says that it supports it.
2. The adapter in this build reads it under its own access check.
3. Its page exists, with its empty, stale and denied states.

| Entry | Data it needs |
| --- | --- |
| Map | Instances or agents, and how they connect |
| History | What agents asked for and how each request ended. A log of gateway requests is not enough. |
| Projects | Projects by name. The heading appears with the first one. |
| Agents | Paired agents by name. The heading appears with the first one. A process that looks like an agent does not count. |

An entry stays while a connection is lost, and an empty list in Map or History does not remove it. It leaves when the service is denied, replaced or no longer supports it. If it had focus, focus moves to Now with an explanation. Entries are never shown disabled or marked as coming soon. A number appears beside Now only when it counts requests that wait for the owner.

Each entry needs its own change. This one only builds the rule and tests it with a synthetic entry.

### Keep the machine at the bottom

Show the `monitor` icon, **This computer** and the word from the table with its icon and color. On Omacus this replaces "This device". Read as one group, it says "This computer, Ready". It is not a button, because there is no other machine to choose. The sidebar stays solid on Linux.

### Work in a narrow tile

The app asks for at least 800 × 540, but a tiling window manager can give it less. Below 640 px, fold the sidebar to a 56 px column of icons. The mark, the open page and this computer keep their icons, accessible names and states, and the heading still says the state in words. A tooltip shows each name. The open page normally stands out by its bold label. Without labels, give it an outline in the color of a label as well as its fill. The `control` color has only 2.78:1 against that fill in Light.

At 480 px this leaves 424 px, enough for the selector and its margins. Support windows down to 480 × 320 and scroll the content when it is taller. Text wraps, including a 128 character host ID without spaces. Folding does not move focus. Letting the content shrink beside a full sidebar was the alternative, but at 480 px the selector would not fit.

### Keyboard, speech and motion

Focus starts on Now. Tab goes on to the appearance selector and back. Up and Down move between entries and do nothing while there is one. Page Up, Page Down, Home and End scroll the content. Each focused control shows the solid focus ring.

Announce the heading and sentence once when the situation changes. Repeated statuses, retries and a new appearance announce nothing. Going through **Checking Omacus again** to the same status within a second announces nothing either.

Nothing moves or fades. That makes reduced motion the only behavior, and a later animation has to add its own check.

### Macus keeps its workspace

Do not change Macus in this step.

- Its Overview holds things Now has no place for yet, such as the installation check, upgrade limits and the way to Instances and Access history.
- Its open plans for actions, agents and a terminal build on those pages. Changing navigation now would disturb all of them.
- Its data also lacks approvals and work history. Now would replace a useful page with a shorter one.

The cost is that the two products differ for a while. The state words and the sidebar rule are shared code, so a later Macus change can adopt them. Propose it once Omacus has used Now with a live service.

## Risks / Trade-offs

- **The screen looks unfinished.** It is the honest state of the product. The offline review lets the owner judge it before it ships.
- **`Ready` can be read as "agents can work".** The sentence limits it to reaching ExOS.
- **A wrong reason gives wrong advice.** Test each contract sample to its heading.
- **A service without a selected host publishes no socket.** The contract reports it as not running, and the app cannot tell the difference. The sentence therefore says only that nothing is listening.
- **The adapter is changing at the same time.** Add the typed reasons after it merges.

## Migration Plan

Merge the Linux adapter first if it is ready. Then land the typed reasons, Now with its review scenarios, and the narrow layout. Until Now lands, Omacus shows Overview with live data. Reverting Now brings Overview and Connection back on Omacus. Nothing is stored, and Macus is unaffected throughout.

This change edits requirements of `adopt-upmaru-design`, `add-desktop-design-system` and `align-workspace-overview`. Archive those first.

[`add-shared-desktop`](../add-shared-desktop/tasks.md) tasks 3.3 and 5.3 then check Now instead of Overview.
