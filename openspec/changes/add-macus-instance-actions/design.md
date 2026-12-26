# Design

## Context

The app watches instances through the read-only `/live` channel. That channel stays read-only. The native Incus API at `/1.0`, on the same gateway, changes the state of an instance.

This design comes from reading the code of Macus at [`a9b17ee`](https://github.com/upmaru/macus/tree/a9b17ee401256f70feb769c1afadc25a110ff8c5) and of [Incus 7.0.2](https://github.com/lxc/incus/tree/v7.0.2), the version in the current Macus image. **Nothing here has been run against a real instance.** Points that need it are marked "to check" and are in section 6 of the [tasks](tasks.md).

## Goals / Non-Goals

Let the owner start, stop and restart one instance, know which one, and know what happened. Never act twice on one click. Never delete anything. Add no other way to change Macus or Incus.

## Decisions

### 1. When each action is offered

| Status | Offered | Otherwise the page says |
| --- | --- | --- |
| Stopped | **Start** | |
| Running, Ready | **Stop**, **Restart** | |
| Frozen | Nothing | That it is paused, and to use `incus resume` first |
| Error | Nothing | That Incus reports an error, and to use `incus info` |
| Starting, Stopping, Aborting, Freezing, Thawed | Nothing | That it is changing |
| Empty or unknown | Nothing | That the app does not know this status |

Containers and virtual machines have the same rules.

- **Frozen.** `incus start` resumes a frozen instance, so a Start button there would be a fourth action. A clean stop should resume it first, but by reading the code it does not in 7.0.2 and would run out of time (to check). A clean restart fails.
- **Error.** Incus [refuses](https://github.com/lxc/incus/blob/v7.0.2/internal/server/instance/drivers/driver_common.go) a start and a clean stop.
- **During a stop** Incus still reports Running, so the status alone does not show that one is under way. See decision 6.

Offer actions only while the list is current. If it is last known, closed or interrupted, disable the buttons and give that reason.

**Docker's instances.** Offer nothing for any instance in the projects [`macus-docker`](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/server/lib/macus/docker/engine.ex) and [`macus-containers`](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/server/lib/macus/docker/native.ex). The first holds the Docker engine. Stopping it stops every container in it. The second holds native Docker containers. Docker stops those with the signal and time limit the container asks for, and keeps its restart rule, ports and names in step. A change made directly in Incus skips all of that. The page says "Docker manages this instance. Use the docker command to start or stop it." The rule uses the exact project names. The process view stays as it is.

**Temporary instances.** Incus calls them ephemeral and [deletes them when they stop](https://github.com/lxc/incus/blob/v7.0.2/internal/server/instance/drivers/driver_lxc.go). The live list does not say which these are, so the app learns it after the click, in decision 2. Stop and Restart are then refused: "web is temporary. Incus deletes it when it stops, so Macus does not stop it here." Restart is refused too. Incus turns the flag off during a restart and on again afterwards. If the clean restart runs out of time and the instance shuts down later, it is deleted. Start is allowed, and its confirmation says that the instance will be deleted when it stops.

### 2. The confirmation

A click opens a dialog and sends one read, `GET /1.0/instances/NAME?project=PROJECT`. **Confirm** stays disabled with "Checking web…" until the answer arrives, for at most 10 seconds. The app keeps only the type, status, creation time, `volatile.uuid` and the ephemeral and stateful flags. The answer also holds the configuration, which may contain secrets, so the rest is dropped while parsing and is never shown, logged or put in an error.

| Part | Start | Stop | Restart |
| --- | --- | --- | --- |
| Title | Start web? | Stop web? | Restart web? |
| Names | Project, container or virtual machine, and creation date | The same | The same |
| Says | That its programs will run and use CPU and memory | That everything in it stops, including open terminals and connections. Its disk is kept. | The same, and that it then starts again |
| Also | Saved memory or later deletion, when that applies | The number of processes, when the reading is live. That it has 60 seconds to shut down. | The same as Stop |
| Buttons | **Cancel**, **Start** | **Cancel**, **Stop** | **Cancel**, **Restart** |

**Start asks too.** The owner agreed to a confirmation for each action. Starting is easy to undo, so its text is short.

**Saved memory.** An instance can be stopped with its memory saved to disk (`incus stop --stateful`). A plain start [deletes that memory](https://github.com/lxc/incus/blob/v7.0.2/internal/server/instance/drivers/driver_qemu.go). The `incus` command avoids this by asking to restore it, and the app does the same: it sends `stateful: true` when the instance has saved memory. The dialog says "It continues from its saved memory." If Incus cannot restore it, the start fails, the memory stays on disk (to check) and the page shows the error. The app never falls back to a plain start.

**Keyboard.** Focus starts on **Cancel**. Escape cancels. Kit's alert dialog confirms on Enter from anywhere by default. Turn that off, so that Enter and Space press only the focused button. A click outside the dialog does not close it.

**The dialog belongs to one instance, not to a name.** Incus sets `volatile.uuid` for an instance once and does not reuse it. An instance that has never started may not have one, so compare the creation time as well.

1. While the dialog is open, it watches the live list. If the instance is removed or renamed, its status no longer fits, the list is no longer current, access is removed or the installation changes, **Confirm** is disabled and the dialog says why. It never moves to another instance and never becomes available again. The owner closes it and starts over. Hiding the window closes the dialog.
2. On **Confirm** the app sends the same read again. If the creation time, the UUID, the type or either flag differ, or the status no longer fits, it sends nothing and says so. If the read fails, it sends nothing either.
3. Only then does it send the request.

A short gap remains between steps 2 and 3. Incus [has no condition](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instance_state.go) on this request, such as "only if it is still this one". Another client would have to delete the instance and create one with the same name in that moment. The gap cannot be closed from the app, and the guide says so.

### 3. The request

`PUT /1.0/instances/NAME/state?project=PROJECT`, with the project always given, also for `default`.

| Action | Body |
| --- | --- |
| Start | `{"action":"start","timeout":60,"force":false,"stateful":false}`, or `true` with saved memory |
| Stop | `{"action":"stop","timeout":60,"force":false,"stateful":false}` |
| Restart | `{"action":"restart","timeout":60,"force":false,"stateful":false}` |
| Force stop, force restart | The same with `"timeout":0,"force":true` |

**Never send `"timeout":0` with `"force":false`.** Incus [treats it as force](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instance_state.go). A missing timeout means 600 seconds. So all four fields are always written, and one function builds them from a closed list of five requests.

Each request uses a new TLS 1.3 connection to the published address, with the published pin, the app's certificate and `Connection: close`. It never carries the owner-local credential. This is how the app already enrolls. Names are percent-encoded. Replies have size limits, no redirect is followed, and an unexpected reply counts as unknown.

The app sends one `PUT` for one confirmation:

| What happened | What it means | What the app does |
| --- | --- | --- |
| The connection failed before the first byte of the request was written | Not sent | Says so. The owner may try again. |
| 202 with a valid operation ID | Accepted | Follows it, decision 4 |
| Any 4xx | Refused, nothing changed | Says that Macus refused it, with the reason if there is one. 404 means that the instance is gone. |
| Anything else after the first byte: no answer in 15 seconds, a lost connection, any 5xx, another reply | **Unknown** | Decision 5. **Never sends it again.** |

A 502, 503 or 504 from the gateway does not say whether Incus got the request, so it is unknown too. A 403 may mean removed access or a slow check in Macus. The live channel decides which, as today.

### 4. Following the operation

Incus answers 202 at once and works on. The operation continues if the app disconnects, and [cannot be cancelled](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instance_state.go). So the app offers no Cancel after **Confirm**.

The app asks `GET /1.0/operations/ID/wait?project=PROJECT&timeout=30`. Incus holds this request until the operation ends or 30 seconds pass. If it has not ended, the app asks again. This is a held request and not a timer, and it stays below the gateway's [60-second limit](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/docs/server.md) for a silent stream. Reading again is safe, so a lost wait is repeated after 1 to 30 seconds. After 10 minutes the app stops following and says that it does not know the result.

Incus forgets an operation [5 seconds after it ends](https://github.com/lxc/incus/blob/v7.0.2/internal/server/operations/operations.go). If the connection was down at that moment, the answer is 404 and the result is unknown.

| Result | The page says |
| --- | --- |
| Success | "web was stopped.", "web was started." or "web was restarted." A virtual machine may still be booting after a start, and the text says so. |
| A clean stop or restart that ran out of time, as defined below | That it did not shut down in 60 seconds, decision 7 |
| Any other failure, however late | That Incus could not do it, with the message from Incus |

**What counts as out of time.** All three must hold: the request was a clean stop or restart, the operation failed at least 60 seconds after it was created, and its message starts with `Failed shutting down instance` and ends with `context deadline exceeded`. Incus 7.0.2 writes that message for [containers](https://github.com/lxc/incus/blob/v7.0.2/internal/server/instance/drivers/driver_lxc.go) and [virtual machines](https://github.com/lxc/incus/blob/v7.0.2/internal/server/instance/drivers/driver_qemu.go) when the wait for the shutdown ends. Time alone is not enough: a start can fail late, a restart can fail in its start phase, and a stop can fail while it cleans up. If a later Incus words it differently, the page shows an ordinary failure and does not offer force. That is the safe side, and the `incus` command remains.

A message from Incus may name paths or devices. Show it on screen only, shortened and without control characters. Do not log or announce it.

**The operation gives the result and the live list gives the status.** The page never writes a status itself. A virtual machine may show Running for a moment after "web was stopped", because Incus sends the event before it lets go of the stop (to check).

### 5. When the result is not known

The page says "Macus may have received this request. The app did not send it again." It reads the instance once and leaves the status to the live list. If the list then shows Stopped after a stop, or Running after a start, the page adds that fact without claiming that this request caused it. For a restart nobody can tell from the status, so it points to **Started** in the summary.

The message stays until the owner dismisses it or acts again. The next confirmation for that instance adds "An earlier request may still be running."

### 6. One action at a time, and changes from elsewhere

- The app runs one action at a time, for all instances. While one runs, the buttons on every page are disabled, with the reason.
- If another client is changing the same instance, Incus decides: it joins the two or refuses one. The page shows the answer.
- If another client changes the instance during the app's own action, the live list shows it, and the result still comes from the operation.
- **Leaving the page** does not stop anything. The app keeps following, and the Instances page shows the action and its result in one line, with the name and project.
- **Hiding the window** does the same. The result is there when the window is shown again. Only this one operation is followed, not the list or the instance.
- **Losing the live connection** disables the buttons. Following uses its own connection and continues.
- **Quitting** does not stop an accepted operation. Nothing is saved, so the next launch shows only the live list.
- **Choosing another installation or losing access** ends the following with an unknown result. The request is never sent to the other installation. A result from before shows on the Instances page only, with a note that it was in the installation selected before. An instance with the same name in the other installation shows nothing of it.

### 7. Force

A clean stop asks the system inside to shut down. When 60 seconds pass, Incus reports a failure but does not take the request back. **The instance may still stop later.** After a restart that ran out of time it may stop later and not start again. The page says this.

If a clean stop or restart ran out of time as decision 4 defines it, and a new read shows that the same instance is still running, the page offers **Force stop** or **Force restart**, matching what the owner tried. It opens its own confirmation: "Force stop web? It ends at once, as if the power was cut. Unsaved data may be lost." All rules of decisions 2 to 6 apply. The offer ends when the instance stops, the owner leaves the page, or it is replaced.

The app never forces by itself, and never offers force first. A forced stop of a virtual machine can still take [some minutes](https://github.com/lxc/incus/blob/v7.0.2/internal/server/instance/drivers/driver_qemu.go) while its disk is written.

### 8. On the page

```
[Back to Instances]                          [Restart] [Stop]
Result or progress, one line, only when there is one
Summary
Processes
```

- The buttons are at the right of the row with **Back to Instances**. At 800 × 540 they stay in that row. The sentence about the script moves below the summary.
- The buttons use the normal secondary style. Only the confirm button of a forced action uses the warning style.
- Tab goes from **Back to Instances** to the actions and then to the process table. No action has a shortcut or a menu item, so none can be pressed by accident.
- Accessible names give the action, the instance and the project: "Stop web in project default". A disabled button has its reason in its description.
- Each step is announced once: under way, done, failed, unknown. Waiting is not repeated, and no timer counts.
- When Stop is replaced by Start, focus moves to the first action, or to **Back to Instances** if there is none. It moves only if it was on the button that went away.
- Text and icon carry each state, not color alone. Check both themes and Increase Contrast.
- The Instances page keeps **Open** as its only button for a row.

**Room for the other two plans.** This change adds only the buttons, the result line and the dialog. The terminal puts its tabs beside **Back to Instances**, and both tabs show the buttons and the result line. The agents get a section above the process tree. With all three, Tab goes from **Back to Instances** to the tabs, the actions and then the content. The dialog already says that open terminals end, so the terminal does not ask again.

The terminal plan also modifies the requirement "Read-only instance view". Both use the same rule: an action exists only if its own capability defines it. This change gives the requirement a new name, "Limits of the instance view". Whichever merges second starts from the text and name of the first and keeps the scenarios of both.

**Texts that change.**

| Where | New text |
| --- | --- |
| Instances page | "Open an instance to start, stop or restart it. Use the incus command for other changes." |
| Instance page | "While this view is open, Macus runs a small script inside the running instance to read it." |
| Connect to workloads | "… The certificate gives full access to Incus. This app uses it to show instances, and to start, stop or restart one when you confirm." |

### 9. Where the code lives

`crates/macus` gets the requests, the reader for replies and the task that follows an operation. The task runs apart from the live connection, as enrollment does. `crates/observation` gets the states and the rules of decision 1, with no network code. `crates/workspace-ui` gets the buttons and dialog. A reply is read with `httparse`, which is already in the lock file. The Linux app and design review contain none of the requests, and the isolation check gets a marker for them.

## Permission

**The app's certificate already allows this.** Macus treats [every certificate with the `incus` scope](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/server/lib/macus/proxy/host.ex) as the owner with full access, and refuses limited ones. "Read-only" was a promise that the app made and kept. The gateway never enforced it. So this change needs no new credential, scope or server code, only a new promise. It also means that a fault in the app could always have done harm, which is why the requests are a closed list built in one place.

**Access history.** Each request is a row with the app's certificate, the method, path, project, status and time. A change shows as `PUT /1.0/instances/web/state` with 202. The log does not hold the body, so **start, stop and restart look the same there**, and so do force and no force. The reads and waits are rows too, usually two reads and one or more waits for each action. Changing the log is not part of this plan.

**exOS.** Macus plans to send `/1.0` [through exOS](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/openspec/changes/route-workloads-through-exos/design.md) in its stage 3. The address, paths and certificate stay the same for the app, and existing certificates move with it. exOS then decides whether the certificate is trusted, and keeps its own journal. An outage is 503 with `exos_unavailable`, which is an unknown result here like any 503. If the app is no longer trusted after the move, the owner connects again. The matching Macus change adds the three actions to the checks of that stage. Stage 2 moves Docker. If its project names change, decision 1 must follow before that release.

## Risks

- **The wrong instance is stopped.** Limited by the two reads, the lasting identity and a dialog that never moves. A very short gap remains.
- **A clean stop ends after the app reported a failure.** The page says that this can happen.
- **The Docker rule depends on two names.** A test compares them with a fixture from the pinned Macus revision. A new project that Macus runs for itself would need to be added.
- **Incus changes its behavior.** The status table, the times, the message for a shutdown that ran out of time and the error handling come from 7.0.2. Section 6 of the tasks is repeated when the Macus image moves to another Incus version.
