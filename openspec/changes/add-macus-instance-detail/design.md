# Design

## Context

The app holds one `/live` connection and joins `instances` while the Instances page is visible. Macus also offers [`instance:PROJECT:NAME`](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus_web/instance_channel.ex) to the same certificate. While anyone is subscribed, the server runs [one fixed script](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus/live/instance/snapshot.ex) inside the instance. The script reads `/proc` every 2 seconds, and the server sends the whole snapshot when it differs from the last one.

This design follows that code, not only the plan in Macus. Neither has been checked here against a real instance.

## Goals / Non-Goals

Let the owner see what runs in one instance and trust what the page says about it. Send nothing but joins, leaves and heartbeats. Do not poll, signal processes, run commands from the app or store anything.

## Decisions

### 1. The detail is a view of the Instances page

Instances stays the open page in the sidebar. The header shows the instance name. The view starts with a **Back to Instances** button, then the summary, then the processes. It has no tabs until the terminal gives it a second view.

| Action | Pointer | Keyboard | VoiceOver |
| --- | --- | --- | --- |
| Select an instance | Click its row | Up and Down in the table | As today |
| Open it | Double-click, or **Open** above the table | Enter in the table, or Tab to **Open** | Press **Open**, named "Open web in project default" |
| Go back | **Back to Instances**, or Instances in the sidebar | Escape or Command-[ | Press **Back to Instances** |

**Open** appears beside the selected instance. Rows are not buttons for assistive technology, so the button is needed as well as the double-click.

Opening moves focus to **Back to Instances** and announces the name, project and state once. Going back selects the same instance and returns focus to the table. If the list reported it removed, nothing is selected, even if a new instance has its name, and focus goes to the table, or to Instances in the sidebar when there are no rows. In the process table, the first Escape clears the selection and the next one goes back.

Hiding the window drops the data but keeps the instance open. A change of installation, or losing access to workloads, returns to the list page, which already explains both.

### 2. Two topics, each with one job

The `instances` topic stays joined. It decides whether the instance exists and supplies its type, status and image. The `instance` topic supplies only the reading from inside it.

- Join after a current list contains the instance. Join a stopped one too: the server runs nothing in it, and sends a reading by itself once it starts.
- Leave when the owner goes back, opens another page, or hides or closes the window. The menu never joins. The server ends its script about 5 seconds after the last subscriber leaves.
- Leave when the list reports the instance removed, by a `remove` or by a complete list without it. Clear the reading and say that it no longer exists. Stay on the view, so that the page does not change under the owner. From then on, do not join for a new instance with the same name, even after a reconnect or a hidden window. The owner opens that one from the list.
- Never hold more than one `instance` topic. Leave the old one before joining another, and drop late replies by their join reference.
- If only this topic is lost, or a join is not answered within 10 seconds, rejoin on the same connection after 1 to 30 seconds, as for the list. The list and Overview continue. A current reading resets the wait. If only the list is lost, its status is marked as last known and the reading continues.
- Check the name with the server's own rule before joining: 1 to 255 bytes of printable ASCII without `/`, and no `:` in the instance name.

**A replacement can go unnoticed.** Macus identifies an instance [only by project and name](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus/live/instances.ex). The list has no creation time or other lasting identity. If another client deletes an instance and creates one with the same name while the connection is down or the window is hidden, the next list looks as if nothing happened. The same can happen while connected, because the server answers a delete event by reading that name again. The view then continues with whichever instance has the name now. Its next snapshot replaces the whole reading, so the two are never mixed. A reading kept through a lost connection stays marked as last known until then, and hiding the window drops it.

Asking the owner to reopen the instance after every gap would avoid this, but it would close the view on each server restart and upgrade. A new start time proves nothing, because a restart changes it too.

### 3. What the reading shows

A snapshot replaces the last one. The app keeps no history.

| Shown | Source |
| --- | --- |
| Name, project, type, status, image | The list |
| Started | Start time of process 1. Not `booted_at`, which in a container should be the boot time of the Macus virtual machine, because the script reads the kernel's value. |
| CPU | `cpu_percent`, as a share of all the instance's CPUs, with their number. The first reading after a start has none. |
| Memory | Total minus available, and total |
| Addresses | The first eight and how many more. IPv4 has no interface name. Loopback and link-local IPv6 are not sent. |

A missing value is a dash, never zero.

**Process tree.** Use the table that the list uses, with Name, PID, CPU time, Memory and Started. Kit's own tree has no columns. Indent a child under its parent, in PID order among siblings, so that rows do not jump as usage changes. Stop indenting after eight levels. The accessible row label gives the level and the parent's name. A process whose parent is not listed is a root. The snapshot is not taken at one instant, so also break any parent loop.

Show CPU time rather than a percentage for each process. A snapshot has no timestamp to divide by.

Identify a process by PID and start time. Selection and focus follow it, and end when it does. An update must not scroll the table.

**Details of the selected process.** Show its state, parent, working directory and command line below the table. The command line wraps in a box of limited height that scrolls. Arguments that contain spaces are quoted. Macus sends at most 4 KiB of it without saying that it was cut, so add a note at that length.

**Limits.** Macus lists at most 4,096 processes and counts the rest. Show "4,096 of 5,210 processes" and say that the rest are not listed. The table draws only visible rows. Read the message and build the tree off the UI thread, and keep only the newest reading if the UI is behind. Macus limits a raw snapshot to 1 MiB. As JSON that is at most about 8 MiB, inside the client's 16 MiB message limit, so an oversized message still means the list.

### 4. States

No message means no change, not a problem: the server stays silent while a reading is the same. So the app never marks a reading old by its age. Only an event does.

| State | When | Processes show | Old reading |
| --- | --- | --- | --- |
| Waiting | `pending`, or `not_running` or `not_found` although the list says Running | That the first reading has not arrived | Cleared |
| Live | A snapshot | The tree | Replaced |
| Not running | `not_running` | The status from the list, and that Macus reads only running instances | Cleared |
| No longer exists | The list reported it removed | That it was deleted or renamed, and **Back to Instances** | Cleared |
| No shell | `no_shell` | That the image has no `sh`, which Macus needs | Cleared |
| Agent not answering | `agent_unavailable` | That the virtual machine may still be starting, or lacks the Incus agent | Last known |
| Incus closed | `incus_closed`, and the list says the same | That Incus is closed, for example during an upgrade | Last known |
| Too much to read | `snapshot_too_large` | That the process list is larger than Macus can read | Last known |
| Macus is busy | Join refused with `watch_limit` | That Macus already watches eight instances. It tries again. | Last known |
| Interrupted | Topic or connection lost, or any other reason | That reading was interrupted and the app is trying again | Last known |
| Cannot be watched | The name fails the check, or `invalid_topic` | That the live channel does not accept this name | None |
| Incompatible | Another version, a missing field, or no such topic | That the versions of the app and Macus do not match | Last known |

Two details come from the server code. It reports `incus_closed` for a second or more whenever its script ends, for example when the instance stops. The app believes that reason only while the list is closed too, and otherwise shows **Interrupted**. It also keeps saying `not_running` after a start until the first reading arrives, which is why the list decides.

**Last known** keeps the summary figures and the tree, titled "Last known processes" with the reason and the time they stopped being current. They become live only with a new snapshot. Process details are cleared when the processes are known to be gone, so a stopped instance never shows a process list.

If the gateway is unavailable and there is no reading, show the existing connection message. Every state has text, an icon and a color from the current set, and is announced once. Readings are never announced.

### 5. Command lines and working directories

Both can hold passwords and tokens. The owner may see them, because the certificate already gives full access to Incus. Nothing else should.

| Place | Rule |
| --- | --- |
| Screen | Show them only for the process the owner selected. The table and its accessible labels have the short process name only. Offer no copy button. |
| Memory | Keep the newest reading only. Drop it when the view closes, the window hides, the instance stops or access ends. |
| Logs and errors | Hold them in a type whose debug output says only that a value exists. Put no process data in an error, panic or announcement, and never print a received frame. The WebSocket library can log frames at its most detailed level, so production installs no logger. |
| Files | Write nothing. |
| Fixtures and review data | Write them by hand from the server source, with invented names and arguments. Never record them from an instance. |
| Evidence | Record counts, states, timings and revisions. Take screenshots only of design review or of a test instance whose processes the test started. |

Tests put a marker value in every process name, argument and directory, then search all other output for it.

The short name can also be set by a program, but Linux limits it to 15 bytes. Displayed text drops control and invisible characters, as in the list.

The page says that Macus runs a small script inside the instance while the view is open, so the owner knows what looking involves.

### 6. Agents come later

Macus plans to group processes that look like coding agents, such as `claude` or `codex`. **Leave it out of this change.** It needs an editable list of names, and the app has no settings page to edit it. It also has to match on arguments, which this change keeps out of the table. The tree is useful without it, and the matching can be added on top without another server message.

## Macus

No server change is needed before or during this work. These limits are worth a follow-up there. Until then the page or the workspace guide explains them.

- A snapshot above 1 MiB fails as a whole, so an instance with many long command lines shows nothing.
- Nothing marks a command line that was cut at 4 KiB.
- The list does not say when an instance was created, so the app cannot recognize a replacement with the same name. A lasting identity in the list would let it.
- `incus_closed` also covers a script that ended for another reason.

## What the checks prove

| Fixtures and tests here | A native window, without a real Macus | An isolated Macus, with the owner's OK |
| --- | --- | --- |
| Joining, leaving, every message and every state | The assembled app starts and holds no sample data | A real container and VM show their own processes |
| Tree, selection and focus while readings change | VoiceOver and keyboard use in a native window | Figures agree with `incus info` and `ps` |
| 4,096 processes every 2 seconds within the time limits | | The script stops after the view closes |
| Command lines appear only in the selected process | | States during a stop, an upgrade and a restart |

Fixtures follow the server source at one pinned revision. They do not prove that an installed Macus behaves the same way.

## Risks / Trade-offs

- **Command lines are on screen.** Someone watching the screen can read the one that is selected.
- **Similar processes look alike.** Several `python3` rows differ only by PID until one is selected. That is the cost of keeping arguments out of the table.
- **Looking has a cost.** The script starts several commands for each process every 2 seconds. With thousands of processes that is real work inside the instance. Hardware checks measure it.
- **Container figures depend on Incus.** CPU and memory come from the container's own `/proc`, which must be limited to the container. Hardware checks compare them.

## Migration Plan

Merge the live reading first, then the view. The view is reachable only once both are in. Macus then pins a new desktop build. Going back to the previous pin leaves nothing behind. Archive `add-macus-instances` before this change, because the view relies on its requirements.
