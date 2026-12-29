# Observe a local Macus installation

Build on Apple Silicon with the repository toolchain. Launch with an absolute directory to inspect one installation.

```sh
cargo run --locked -p opsmaru-desktop -- --state-dir "$HOME/.tama/incus-mac"
```

Use `--state-dir PATH` or `--state-dir=PATH` once. The selection function accepts a saved Settings path after that override. This build has no Settings editor. With neither, the client checks `MACUS_STATE_DIR`, then `TIM_STATE_DIR`, then the home default shown above. An invalid selection stops discovery. It never chooses a different installation, creates state, runs the CLI or starts the service.

If no Macus has published its address in the default folder, the window opens on [the first run](overview.md#first-run). Another folder has no first run.

The packaged app also exposes a separate [read-only helper diagnostic](macus-helper.md). Opening or reconnecting the workspace never runs that check.

The window and Mac menu share a runtime subscription. Close the window to keep the menu status, choose **Show Macus** to return, or **Quit Macus** to end observation. [Settings](workspace/settings.md) uses the same subscription, and keeps it while only that window shows. Launch with `--no-menu` for a window alone. When the runtime is ready during an upgrade, check the phase and instance access separately. A stale snapshot is the previous authenticated reading.

The client ends the connection itself when nothing shows it any more, for example after the window was hidden, and connects again when the window shows. Until Macus answers or an attempt fails, it reports that it checks again, not that the connection was lost. A server that closes, a network error and a failed attempt count as lost, with the time.

Open **History** to focus the request filter once access is verified. If access is lost while you use the filter, the list or the details, focus moves to **History** in the sidebar and returns to the filter with access. Focus anywhere else stays where it is. Search is case insensitive across displayed fields, including admission and loss details. Up and Down select a result and show its whole record beside the list. Escape closes the details first, then clears the filter, and then returns to Now. See [how the page works](workspace/map.md#history).

| Source | What you can see |
| --- | --- |
| Checking access | The initial owner check is pending. Requests stay hidden. |
| Saved history | The selected owner's files are readable, including offline. The first read loads up to 5,000 recent records. |
| Catching up with local history | The reader follows rotation while it waits for file and stream records to overlap. |
| Live history | The gateway's recent batch and pushes join saved records. The list retains up to 50,000 requests. |
| Cannot verify local history | Ownership or file checks failed. |
| Access denied | Authorization was refused or revoked. |

The newest request is first. A warning in the second line of a request marks records that were lost before it was recorded, so they would stand below it. The text beside it distinguishes reported drops from gaps in sequence numbers. Selection follows the request while it remains in the results. Losing access or changing installation clears the rows, filter and selection.

**Update required** means that the selected Macus is running but answers 404 for `/live`, so it is too old to show its status here. Saved history stays available. The app asks again when that Macus restarts and publishes its endpoint, not on a timer.

## Contract and test provenance

The reference is [Macus 213290a](https://github.com/upmaru/macus/tree/213290aacb75bfb95a7782d04992ab4069b5f27f), including the following public sources.

- `App/Sources/MacusAppCore/{StateSelection,EndpointDiscovery,GatewaySocket,ChannelClient}.swift` and matching tests define selection, publication, TLS and Phoenix Channels V2 behavior.
- `Sources/Macus/Client/{GatewayClient,GatewayAccessLog}.swift` and `Sources/Macus/Gateway/{GatewayDocument,BearerTokenStore}.swift` define path, permission, rotation and token checks.
- `server/lib/macus_web/{live_socket,runtime_channel,access_channel}.ex` and `server/lib/macus/proxy/access_log.ex` define topic permissions and record shape. The owner-local credential admits these topics. Only the [instance list](#instance-list) and [one instance](#one-instance) need more. The server enforces `runtime.read` and owner-only access independently. The client sends only joins, leaves and heartbeats.
- [live-frames.json](../crates/macus/tests/fixtures/live-frames.json) is the unchanged synthetic exchange from `App/Tests/MacusAppCoreTests/Fixtures`, distributed with the [upstream MIT notice](../crates/macus/tests/fixtures/LICENSE). SHA-256 is `fae11a80a5ac7830bf4d8193bb200b28b8ac548f522092dc76cd8ceb92bc3a39`. The replay skips the reference's unrelated topic probes. Discovery inputs reproduce `StateFixture.swift` in temporary directories. TLS tests generate an ephemeral certificate and use a loopback listener. No installed credentials or gateway records are fixtures.

To verify an update, check out that revision of Macus and run the reference suite before copying any inputs.

```sh
swift test --package-path App --filter 'StateSelectionTests|EndpointDiscoveryTests|ChannelClientTests|GatewaySocketTests'
shasum -a 256 App/Tests/MacusAppCoreTests/Fixtures/live-frames.json
```

The reference run passed 30 tests. Run `cargo test --locked -p macus-observer` and `cargo test --locked -p workspace-ui` in this repository. These are fixture and headless client checks. Installed service compatibility, VoiceOver, menu usability, performance and signed packaging require separate qualification.

### Instance list

The `instances` topic follows [Macus cfde3dd](https://github.com/upmaru/macus/tree/cfde3dd11a15e0306c7e35386d15a57697e9c69b), a later revision than the sources above.

- `server/lib/macus_web/instances_channel.ex` defines who may join, the join replies and the messages.
- `server/lib/macus/live/instances.ex` defines the fields of an instance and when the list is unavailable.
- `server/test/macus_web/instances_channel_test.exs` gives the expected exchanges.

[instances-messages.json](../crates/macus/tests/fixtures/instances-messages.json) was written from that source with synthetic instances. It was not recorded from a server. The [hardware check](#hardware-check) covers the list against a real Macus.

Joining needs a client certificate that Macus trusts with the `incus` scope. The owner-local credential is not enough. The app gets one only when the owner [connects it to workloads](#connect-to-workloads). Without a certificate it never joins the topic. The tests use the fixture and a local test server. They shorten the 10-second limit below to one second and do not run the longer waits.

- The client joins while the main window is visible, once for every page. Moving between pages asks for nothing. The menu and Settings never join. Hiding or closing the window leaves the topic and drops the list.
- A complete list replaces every row. Other messages add, change or remove single rows, identified by project and name. Once a list is not current, only a complete list makes it current again. The client does not poll.
- If only this topic is lost, or a join fails or gets no answer within 10 seconds, the last rows are marked as not current. The client joins again on the same connection after 1 second, then doubles the wait up to 30 seconds. A current list resets the wait. Runtime status continues.
- If Macus answers that this app is not trusted, the rows are cleared. The client does not ask again on that connection. Any other failed join is tried again as above. A server without the topic counts as unsupported.
- A message with another version, or with a missing or mistyped field, stops only the list. The client leaves the topic and keeps the last rows as not current. It asks again when the window was hidden and shows again, or when the connection is made again. Runtime status continues.
- The page gets at most 10,000 rows, the first by project and name, and whether there are more. The client reads messages up to 16 MiB. A larger list ends the connection once. The client then reconnects without the list and asks again only when the window was hidden and shows again. Unknown types and statuses stay as received.

### One instance

The app reads one instance at a time, while its [view](overview.md#one-instance) is open. The `instance:PROJECT:NAME` topic follows [Macus 11785ec](https://github.com/upmaru/macus/tree/11785ec20d8e065ba667298d7c3229db814218eb).

- `server/lib/macus_web/instance_channel.ex` defines the topic name, who may join, the join replies and the messages.
- `server/lib/macus/live/instance.ex` defines when there is no reading and why.
- `server/lib/macus/live/instance/snapshot.ex` defines the fields of a reading.
- `server/test/macus_web/instance_channel_test.exs` gives the expected exchanges.

[instance-messages.json](../crates/macus/tests/fixtures/instance-messages.json) was written by hand from that source with an invented instance, processes and addresses. Nothing was recorded from a server or an instance. The topic has not been checked against a real Macus.

It needs the same certificate as the list. While the app is joined, Macus runs a small script inside the instance every 2 seconds.

- The client joins only while an instance is open or its details show in a visible window, and only after a current list contains it. It holds one such topic at a time. Leaving the instance or closing its details, also for another page, or hiding or closing the window, leaves the topic and drops the reading.
- For the details of an instance beside a list, the client waits until the selection has rested for 300 ms. Moving through a list with an arrow key therefore asks for nothing. From the details to the page of the same instance the reading goes on.
- A new reading replaces the last one. The client does not poll, and a reading never becomes old by its age.
- If the topic or the connection is lost, the last reading stays as last known, with the reason and the time. The client joins again after 1 to 30 seconds, as for the list. The list and Now continue.
- When the instance stops, its reading is cleared and the client stays joined, so that a start shows by itself. When the list reports it removed, the client leaves and does not follow a new instance with the same name.
- **A replacement can go unnoticed.** Macus identifies an instance only by project and name. If one is replaced while the connection is down or the window is hidden, the client continues with the instance that has the name now.
- Selecting another installation or losing access to workloads closes the instance. A restart of the same server does not.

Command lines and working directories can hold passwords. They stay in memory, in a type that prints nothing about them, and the text to show has values that look like secrets hidden. The full text needs a separate call. No log, error or file contains them, and the isolation check fails if production gets a logger. [The redaction cases](../openspec/changes/add-macus-instance-detail/tasks.md#redaction-cases) say what is hidden and what is missed.

#### Coding agents

The app finds coding agents in the reading of the open instance, where that reading is built. It joins no other topic, asks for nothing more, and keeps nothing after the view closes. The result names the agent and holds no argument. The [view](overview.md#coding-agents) shows the folder of each with values that look like secrets hidden.

A program is recognized by the file name of its first argument or, if an interpreter runs it, by the script or module. These are the versions whose packages, source code or documentation were read on 2026-12-25. **None was run or checked on a real process.**

| Agent | Read | Recognized by |
| --- | --- | --- |
| Claude Code | 2.1.358 | `claude`, a program in `claude/versions/`, or its npm script |
| Codex | 0.180.0 | `codex`, its native programs, or its npm script |
| pi | 1.11.0 | `pi`, `pi-rpc`, or its npm script |
| Gemini CLI | 0.74.1 | Its npm script |
| OpenCode | npm packages 1.3 to 1.19 | `opencode`, `opencode2`, `.opencode`, or its npm script |
| Aider | Source at `5dc9490` | `aider` or its Python script or module |
| Amp | Its npm packages | `amp` or its npm script |
| Goose | 1.64.0 | `goose` without a word after it, or with one that starts a session |

Background servers and commands that are no session are left out. A script that only starts the agent counts with it as one. [The rules](../openspec/changes/add-macus-instance-agents/design.md#2-how-an-agent-is-recognized) and [their cases](../openspec/changes/add-macus-instance-agents/tasks.md#recognition-cases) list every name, and what is missed or wrong. These projects change often, so a new version can start in a way that the rules do not know. The agent is then only in the process tree.

#### Verification of one instance

These are fixture and client checks. Except where another system is named, they ran on Apple Silicon. They do not show that an installed Macus behaves the same way.

With `4072b46`, the locked workspace build, formatting, Clippy with warnings denied, the isolation check and strict OpenSpec validation passed. 310 workspace tests passed, with the 2 opt-in disk image tests and the ten-minute measurement below ignored. The candidate script tests passed, and a release candidate was built and verified.

`12d9711` adds only documents and tasks. [Its CI run](https://github.com/upmaru/opsmaru-desktop/actions/runs/51577766780) passed the same checks from a clean checkout on Ubuntu 24.04 on x86-64 and on macOS 26 on Apple Silicon, including a release candidate built and verified on each. 292 tests passed on Ubuntu, which leaves out the macOS-only ones, and 310 on macOS. OpenSpec validation passed in a separate job.

Two later commits change the view. `dc02cf7` makes the note below the command line say when hidden values are showing. `92a638b` selects the instance again when the list arrives only after going back. With `92a638b`, the workspace build, formatting, Clippy, the isolation check, the candidate script tests and strict OpenSpec validation passed on Apple Silicon, with 311 tests. The 4 frames with values showing were rendered again and looked at. No Ubuntu run or release candidate of these two is recorded here. The results below are from `4072b46`.

- **Messages and sessions** ran against the fixture and a local TLS 1.3 server that reads the client certificate. The tests cover every join reply, reason and state, a stop and start, removal, replacement, a lost topic, a lost connection, removed access and another installation. They shorten the 10-second limit for a join to one second and do not run the longer waits.
- **Redaction** ran every case in the plan, every listed name, prefix and program, and 50,000 random command lines.
- **Leaks**: a session with marked process data went through every kind of message and failure. The marker was in no update text, debug output, standard output, standard error or file in the state and identity directories.
- **Safeguards**: undoing each of 32, one at a time, made a test fail in 31 cases. The other one only keeps the client from using the processor while it waits for the list, and no test measures that.
- **View** ran in GPUI's headless window with invented readings: every way in and out, focus, names and announcements for assistive technology, each state at 960 × 640 and 800 × 540 in both themes, selection and scroll while processes come and go, and that command lines, directories and hidden values appear only where the plan allows. Undoing each of 20 safeguards, one at a time, made a test fail.
- **Appearance**: the design review rendered 68 frames of an instance with GPUI's Metal renderer, at both sizes and in both themes. Each was looked at. They exclude native window controls and blur.
- **Isolation** found the instance topic in the macOS desktop only, and the invented processes in design review only. The change adds no dependency or permission.

**Size and time.** Release builds received a changed reading of 4,096 processes every 2 seconds for 10 minutes. This was on a Mac16,5 with an Apple M4 Max and 64 GB, running macOS 27.2.1 (26B131). The two halves ran as separate programs.

| Half | Median | Longest | Limit | Memory |
| --- | --- | --- | --- | --- |
| Client, on its own thread: receive, check and build the reading from a message at the limit of 16 MiB | 31 ms | 37 ms | 500 ms | 219 MiB after 1 minute, 220 MiB after 10, with the test server in the same process |
| UI thread: take the reading, drop the last one and draw, with a process selected and an accessibility tree | 8.7 ms | 12.1 ms | 16 ms | 80 MiB after 1 minute, 84 MiB from the sixth to the tenth |

The second half used the platform's text system but no GPU, so it leaves out presenting the frame. To repeat them, run

```sh
cargo test --locked --release -p macus-observer -- --ignored --nocapture the_largest_readings
cargo run --locked --release -p workspace-ui --example processes
```

**How the test data was written.** All of it is by hand, and none comes from a server or an instance. `instance-messages.json` follows the server source at the revision above. The processes in [the design review](../crates/design-review/src/sample.rs) and in the tests of the view are invented, and their addresses are from the ranges reserved for documentation. Values that stand for secrets contain `example`.

Not covered: the packaged app, a native window, a real Macus, real instances and VoiceOver.

#### Verification of coding agents

These are fixture and client checks. They do not show that a real agent is recognized.

With `49b1833`, the locked workspace build, formatting, Clippy with warnings denied, the isolation check, the candidate script tests and strict OpenSpec validation passed on Apple Silicon. 351 workspace tests passed, with the 2 opt-in disk image tests and the ten-minute measurement ignored. [Its CI run](https://github.com/upmaru/opsmaru-desktop/actions/runs/51803384563) passed the same checks from a clean checkout on Ubuntu 24.04 on x86-64, with a release candidate built and verified. OpenSpec validation passed in a separate job.

Review then found that a current reading without any process did not say **No known agents**. That is fixed, with a test. The local checks above passed again after it and after merging `develop`, with 360 tests.

- **Recognition** ran every case in [the plan](../openspec/changes/add-macus-instance-agents/tasks.md#recognition-cases), every listed name, command lines cut at 4 KiB, random ones, and command lines in messages of the topic. A marked script path, prompt and folder were in no update text, output or file. Undoing each of 25 parts of the rules, one at a time, made a test fail.
- **View** ran in GPUI's headless window with invented readings: every column and state at 960 × 640 and 800 × 540 in both themes, selection by pointer and keyboard from both tables, Enter, double-click, Escape and Tab, ages at each unit and each minute, and agents that start, end or become another program around the selected one. Undoing each of 39 safeguards, one at a time, made a test fail in 38 cases. The other one cuts a long folder with an ellipsis, which only the pictures show.
- **Appearance**: the design review rendered 92 frames of an instance, 24 of them with agents. Each was looked at.
- **Isolation** found the invented folders in design review only. The change adds no topic, dependency, permission or stored file.

**Size and time.** The measurements above were repeated with `49b1833` on the same Mac and macOS version, with an agent selected in both tables. Both halves ran at the same time as separate programs. A short lint build ran on the Mac during the first pair.

| Half | Agents among 4,096 processes | Median | Longest | Limit | Memory |
| --- | --- | --- | --- | --- | --- |
| Client, on its own thread | 20 | 17 ms | 33 ms | 500 ms | 153 MiB after 1 minute, 154 MiB after 10 |
| Client, on its own thread | 4,096 | 18 ms | 46 ms | 500 ms | 194 MiB after 1 minute, 196 MiB from the second to the tenth |
| UI thread | 20 | 2.1 ms | 11.8 ms | 16 ms | 78 MiB throughout |
| UI thread | 4,096 | 2.3 ms | 10.1 ms | 16 ms | 83 MiB after 1 minute, 87 MiB from the sixth to the tenth |

Compare them with the limits, not with the table above, which was measured on another day. To repeat them, run

```sh
OPSMARU_AGENTS=20 cargo test --locked --release -p macus-observer -- --ignored --nocapture the_largest_readings
cargo run --locked --release -p workspace-ui --example processes -- 20
```

**How the test data was written.** All of it is by hand from the rules in the plan. No folder, name or command line comes from a running process, a real agent or an instance.

Not covered: the packaged app, a native window, VoiceOver, a real Macus and every real agent.

### Start, stop and restart

[The buttons of an open instance](overview.md#start-stop-and-restart) use the Incus API through the gateway, with the same certificate as the list. The live connection still sends only joins, leaves and heartbeats.

1. Opening the question reads the instance once: type, status, creation time, `volatile.uuid`, whether it is temporary and whether it has saved memory. The rest of the answer is dropped.
2. Confirming reads it again. Unless it is the same instance and still fits the action, nothing is sent.
3. The app sends one `PUT /1.0/instances/NAME/state?project=PROJECT` over a new TLS 1.3 connection to the published certificate. It carries the app's certificate and not the owner-local credential.
4. Macus accepts it with an operation, and the app waits for that to end, for at most 10 minutes.

**A short gap remains between steps 2 and 3.** Incus takes no condition with this request, such as "only if it is still this one". If another client deletes the instance in that moment and creates one with the same name, the new one is changed. The app cannot close this gap.

**Unknown** means that the request may have reached Incus, but its answer or result was lost. The app never sends it a second time. The instance may have changed, may still change, or may never change. The status comes from the live list and does not say which request caused it. The app reads the instance once more in this case, and also after a shutdown that ran out of time.

**In the access history** each request is a row with the certificate of this app. An action usually shows as two `GET /1.0/instances/NAME`, one `PUT /1.0/instances/NAME/state` with status 202 and one or more `GET /1.0/operations/ID/wait`. The history does not hold what the request asked for, so **start, stop and restart look the same there, with or without force**.

Messages from Incus can name paths or devices. The page shows them shortened and without control characters. They are not announced, logged or saved.

#### Verification of start, stop and restart

These are fixture and client checks. No request was sent to a real or installed Macus. All facts about Incus come from reading the source of 7.0.2.

With `f6d9644`, the locked workspace build, formatting, Clippy with warnings denied, the isolation check, the candidate script tests and strict OpenSpec validation passed on Apple Silicon. 442 workspace tests passed, with the 2 opt-in disk image tests and the ten-minute measurement ignored.

After merging `develop` with the Now screen of Omacus, as `455a129`, the same checks passed with 456 tests. The 360 frames that existed before the merge were the same byte for byte.

With `f86d24e`, which also has the terminal component and the shell connection, the checks passed with 543 tests. A release candidate for Apple Silicon was built from a clean checkout and verified. The 108 frames of the actions were rendered again before the shell connection came in, and had not changed.

With `3e5d120`, which keeps a late result and keeps installations apart, the checks passed with 546 tests, and a candidate was built and verified again. The 108 frames had not changed. Four more show a result from the installation selected before.

With `72329b9`, the same checks passed with 547 tests, and a candidate was built and verified. Force is now disabled while the list is not current. The frames of the four statuses without an action changed, because the review had shown live processes for them. The other 96 were the same.

On x86-64 Linux, the [native job](https://github.com/upmaru/opsmaru-desktop/actions/runs/51832631441) passed for `f953e46` with the build, tests, formatting, Clippy, the isolation check and a verified candidate. The Linux app offers none of this and contains no state request.

- **Requests** ran against a local TLS 1.3 server with synthetic replies. The tests cover the exact path, names, project and body of the five requests, a connection that ends at each point, eight 4xx statuses, 500, 502, 503 and 504, a replaced or changed instance, every end of an operation, lost waits, a hidden window, lost access, another installation, a restarted server and quitting. The server counted the requests. Undoing each of 47 safeguards, one at a time, made a test fail in 45 cases. Of the other two, one repeats a check made elsewhere and one only makes a retry sooner.
- **Page** ran in GPUI's headless window with invented instances and the product's own rules: every status and reason, the text of each question, focus, Tab, Enter, Escape, double presses, each way in which a question can stop being valid, each result and its announcement, the line on the Instances page and each end of the offer to force. Undoing each of 28 safeguards, one at a time, made a test fail in 22 cases. Four of the other six repeat a check made elsewhere, and one only keeps the words of a question while it fades out. The last one closes the question when the window is hidden. The tests call that step directly, because they cannot hide a window. Eleven more safeguards came with `e7f49c6` and `72329b9`, and undoing each made a test fail.
- **Appearance**: the design review rendered 112 frames of the questions, progress, results and reasons, at 960 × 640 and 800 × 540 in both themes. Each was looked at. The first 54 at 800 × 540 were also looked at with the colors of Increase Contrast, which a temporary change turned on.
- **Boundaries**: the isolation check found the state request in the macOS desktop only, and no Incus path in the shared crates. The code that sends on the live connection is unchanged. One function sends the state request, and only the confirm button of a question leads to it. The change adds no permission. `httparse` is the only new direct dependency and was already in the lock file.

Not covered: the packaged app, a native window, VoiceOver, a real Macus and real instances.

### Create an instance

[The form on the page of `default`](overview.md#create-an-instance) uses the Incus API through the gateway, with the same certificate as the list. [Macus allows its app](https://github.com/upmaru/macus/tree/215cea4ac0b9e48c611cf6a8621611a93b976bcc) one creation from an image and source that the owner confirmed on one page. The [plan](../openspec/changes/add-macus-instance-creation/design.md) gives the reasons.

1. Opening the form reads the drivers of Incus, the default profile and the free space of its storage pool. The app keeps the root disk, the two limits, and the names of other settings and devices. The rest is dropped while reading, because it can hold secrets. The app also keeps the ETag of the profile, a hash that Incus makes of all its settings, its description and its devices. It stays in memory and is not shown, logged or saved.
2. **Create and start** reads the profile and the space again and asks whether the name is free. If anything is not as the form showed it, nothing is sent. The same goes if the ETag differs or is missing, so a change that the form cannot show, such as another folder behind the same name, needs another click.
3. The app sends one `POST /1.0/instances?project=default` over a new TLS 1.3 connection to the published certificate. It asks Incus to download the image, create the instance and start it in one operation. It carries the app's certificate and not the owner-local credential.
4. The app follows the operation as long as Macus says that it runs. The percentage comes from the event stream of Incus. The stream carries operations of other clients too. The app reads the ID first and keeps nothing of the others.

**A short gap remains between steps 2 and 3.** Incus takes no condition with this request, such as "only if the profile is still this one". If another client changes the profile in that moment, the new instance gets the change unseen. Only the root disk is safe from it, because the request holds it. The app cannot close this gap. The ETag also says nothing about what the profile points to, such as the files in a folder or the settings of a network.

**The mark.** Each click puts a new random ID into the setting `user.macus.request` of the instance. With it the app tells its own instance from one that another client made with the same name. It is no secret and stays on the instance.

**A lost answer** is never followed by a second request. The app reads the running operations, then the instance, and once more after 15 seconds. The mark decides whether this request made it. If no answer comes for 10 minutes, or access is lost, the result is unknown.

**In the access history** a creation shows with the certificate of this app: a few reads, one `POST /1.0/instances` with status 202, one `GET /1.0/events` and one or more `GET /1.0/operations/ID/wait`. The history holds no request body, so **no row shows the image**. **The name is in the paths of the reads**, `GET /1.0/instances/NAME`, before the request and after a lost answer. Do not put a secret into a name.

**Agents** get nothing new. An agent that may make changes can use an image that Macus already holds. So after a creation here it can make more instances from that image for as long as Incus keeps it. By default that is until nobody has used the image for 10 days.

Messages from Incus are shown on screen only, shortened and without control characters. They are not announced, logged or saved.

#### Verification of creating an instance

These are fixture and client checks. No request was sent to a real or installed Macus, and no image was downloaded. All facts about Incus come from reading the source of 7.0.2.

With `2d3327a`, the locked workspace build, formatting, Clippy with warnings denied, the isolation check, the candidate script tests and strict OpenSpec validation passed on Apple Silicon. 829 workspace tests passed, with 4 ignored: two that other tests start, one for disk images and the ten-minute measurement. A release candidate was built from a clean checkout and verified.

On x86-64 and ARM64 Linux, the [native jobs](https://github.com/upmaru/opsmaru-desktop/actions/runs/51923664532) passed for `ac8257f` with the build, tests, formatting, Clippy, the isolation check and a verified candidate. `2d3327a` differs from it only in the tool that renders the frames. The Linux app offers none of this and contains no creation request.

- **Requests** ran against a local TLS 1.3 server with synthetic replies. The tests cover the exact body for each image and kind, the reads before the click and after it, a connection that ends at each point, eight 4xx statuses, 500, 502, 503 and 504, every end of an operation, lost waits, a hidden window, lost access, another installation and quitting. They also cover each way to find out what became of a request. The server counted the requests, and no case sent a second one. Undoing each of 37 safeguards, one at a time, made a test fail.
- **Page** ran in GPUI's headless window with invented instances and the product's own rules: each reason why the form cannot be sent, the name that follows the image, focus, Tab, arrows, Enter, Escape, double clicks, late answers, each step and result with its announcement, and the new instance while it is being made. Undoing 43 safeguards, one or two at a time, made a test fail in 38 cases. The other five repeat a check made elsewhere.
- **Appearance**: the design review rendered 184 frames of the button, the form, the steps and the results, at 960 × 640 and 800 × 540 in both themes. Each of the 46 states was looked at in both themes and at both sizes. Each was also looked at with the colors of Increase Contrast at 800 × 540, twelve of them in both themes. A temporary change turned these colors on.
- **Boundaries**: the isolation check found the creation request in the macOS desktop only, and no Incus path in the shared crates. The name of the image server is in the shared crates as text. Only the code that writes the request for Incus makes an address of it. The change adds no permission and no dependency.

**The check of the whole profile** was added later. With `ef837c9`, the same checks passed on Apple Silicon, with 874 workspace tests passed and 4 ignored, and a release candidate was built and verified. The tests change a value behind the same names, such as the folder of a disk, the pool or the only network. Nothing was sent until a second click, which then sent one request with the new root disk. Undoing each of 8 safeguards made a test fail. That Incus sends the ETag comes from reading the source of 7.0.2, and that the gateway passes it on from its source and tests. Neither was tried on a real Macus.

Not covered: the packaged app, a native window, VoiceOver, a real Macus, a real download and real instances.

### Shell connection

[`crates/macus/src/shell.rs`](../crates/macus/src/shell.rs) is section 3 of the [plan for a terminal](../openspec/changes/add-macus-instance-terminal/design.md). It opens one shell in the open instance over the native Incus API, with this app's certificate. Only **Open shell** in [the Terminal tab](overview.md#terminal) calls it.

1. The app sends one `POST /1.0/instances/NAME/exec?project=PROJECT`. It asks for one fixed script, which runs `su -l USER`, or `sh -l` for root in an image without `su`. The user name is an argument of its own. A lost answer is never followed by a second request.
2. It opens the two connections that Incus offers for it, one for the text and one for the size of the window.
3. When the shell ends, it asks once for the exit status. Leaving the page or quitting closes both connections, and Incus then ends the command.

**The time limit** is the longest time that Macus keeps a native connection open: one hour in the version that was read, `a9b17ee`. A [change in Macus](../openspec/changes/add-macus-instance-terminal/tasks.md) is planned to raise it to 24 hours. Macus does not tell the app its limit, so the app cannot warn.

**In the access history** a shell shows as rows with the certificate of this app: the request, which names the instance, and later the two connections with their length and byte counts. A shell that ends by itself adds the question for its status. No row holds the user, the secrets of the connections, or anything typed or shown. Other Incus clients can see that the command runs and for which user.

The requests, answers and ends follow the source of `opsmaru_incus` 0.2.11, which Macus `cf202b2` uses, and of Incus 7: `cmd/incusd/instance_exec.go`, `cmd/incusd/operations.go` and `shared/ws`. The answers in the tests are written by hand from them.

| Task | Checked by tests against a local TLS server |
| --- | --- |
| 3.1 Request and two connections | The exact request, names that need encoding, the certificate, no owner credential, answers with a length and in chunks, 25 answers that open nothing, a wrong certificate, a silent server, and one connection that is refused or never opens. One click sends one request. The script runs with invented programs in place of `su` and `sh`. |
| 3.2 Input, size and output | All 256 byte values both ways, sizes as text and at most every 50 ms, a program that waits while nobody reads, Control-C meanwhile, a full queue that refuses a paste as a whole, and a message of 1 MiB and of one byte more |
| 3.3 The end | Every row of decision 6, exit with 125, 126, 127 and 129 early and after something happened, output that arrives with the end, `control` closing first, a missing or malformed status, both close texts of the gateway |
| 3.4 The instance | Stopping, a restart with and without Stopped in the list, the 5 seconds after the end, pausing, resuming, removal, the same name again, a hidden window, leaving the page in four ways, letting go at each moment of the opening, quitting, removed access, a restarted server, another installation and a lost live connection |
| 3.5 Privacy | A process of its own runs refused answers and each kind of end with marked text and secrets. Its output, its errors and the app's files hold none of it. |

**Not covered.** Nothing here has met a real Macus, Incus or shell. The time limit, a quiet shell for minutes and what goes on running after the end need the [checks of section 8](../openspec/changes/add-macus-instance-terminal/tasks.md).

### Connect to workloads

**Connect to workloads** on [Now](overview.md#access-to-your-instances) asks the selected Macus to trust this app's own certificate. Starting the app, opening a page and reconnecting never do. One click makes one attempt.

1. Load the app's identity, or create it the first time.
2. Ask the [bundled helper](macus-helper.md#enrollment-token) for a token that only this certificate can redeem. It expires after five minutes.
3. Read the token, delete its file and check that the token names the published server.
4. Send one `POST /1.0/certificates` over a new TLS 1.3 connection to the published certificate. It carries the app's certificate and the token, and not the owner-local credential.
5. Connect `/live` again with the certificate and ask for the list. Only that answer decides whether the app is connected.

The identity is a P-256 key and a self-signed certificate named `Macus.app`, valid for ten years. Both files are in `~/Library/Application Support/Macus/app-identity`, readable by the owner only. Every state directory uses the same identity. If a file is missing, has another owner or mode, is a link, does not match the other file or has expired, the app says so and does not use the identity. It never repairs or replaces one. **Anyone who can read the key can control instances**, because Macus has no read-only scope for them.

| What happened | What the app does |
| --- | --- |
| Macus accepted the certificate | Connects again and shows the list. |
| Macus already had the certificate (409) | Revokes the token and connects again. If the list is refused, the certificate is trusted for Docker only, and the page says how to remove it. |
| Any other answer | Revokes the token and reports the failure. |
| No answer after sending | Revokes the token and connects again. It never sends the request twice. |
| The app has no bundled helper, or the helper is too old | Says so. The other facts and History continue. |
| Another installation was selected | Stops the attempt and ignores a late answer. If the helper is still working, it finishes and its token is revoked. |
| The app quit during the attempt | The token expires after five minutes. A file left behind is deleted by a later attempt. |

When the owner removes the certificate, Macus closes the connection without saying which credential was removed. The app connects again once. If Macus refuses that, the page shows **Access denied**. If only the list is refused, the rows are cleared, the page says that access was removed and the other pages continue. A server that keeps closing the connection is asked again after 1 second, then more slowly, up to 30 seconds.

The enrollment contract follows [Macus 8884857](https://github.com/upmaru/macus/tree/8884857303b601d0abd5e942d62a3a5cd2236f6c).

- `server/lib/macus/proxy/{host,enrollment,trust}.ex` and `server/test/macus/proxy/enrollment_test.exs` define the request, its answers and who may redeem a token.
- `server/lib/macus_web/live_socket.ex` and `server/lib/macus/live/revocation.ex` define how a certificate is admitted and what closing means.
- `Sources/Macus/Client/{MacusCLI,ServerAdministration}.swift` define the helper's arguments and replies.

#### Verification

These are fixture and client checks. They do not show that an installed Macus behaves the same way.

On Apple Silicon, with the production code of `0dfb894`, the locked workspace build, formatting, Clippy with warnings denied, the isolation check and strict OpenSpec validation passed. 228 workspace tests passed with the 2 opt-in disk image tests ignored. The candidate script tests passed, and a release candidate was built and verified.

- **Helper requests** ran against a recording test double and [fixtures](../crates/macus-helper/tests/fixtures/README.md) written from the Macus source.
- **Enrollment** ran against a local TLS 1.3 server that reads the client certificate, with a stand-in for the helper. The tests cover every row of the table above except the app quitting, plus a wrong certificate, a token for another server, repeated clicks, removal and a server that keeps closing. Undoing each of eight safeguards, one at a time, made a test fail.
- **Isolation** found the identity and enrollment code in the macOS desktop only, not in design review. The Linux result comes from the CI run of the pull request.

Not covered by these checks: the packaged app with its helper, a real Macus, real instances and VoiceOver. The [hardware check](#hardware-check) covers all of them except VoiceOver.

#### Hardware check

Run on December 24, 2026, with the owner's approval, against an isolated Macus with real containers and virtual machines. This is separate from the fixture evidence above.

| Item | Value |
| --- | --- |
| Mac | Mac16,5, Apple M4 Max, 64 GB |
| macOS | 27.2.1 (26B131) |
| Desktop | `298f0f6bc7ac64690c753e1191adc181087234b9`, the attested CI build |
| Macus | `2ae18b39d2443f6a8bdea520cf48f8513c4906fa`, helper and server in the same ad-hoc signed `Macus.app` |
| Linux image | `exos-26.05-lts-2` with Incus 7.0.2 |
| Instances | Alpine 3.22 container `web` and VM `box`, with the same names in the projects `default` and `hw-two` |

The state directory, port, launchd labels, client configuration and app home were separate from the owner's Macus. The app starts its helper with the account's real home, and launchd does the same for both services. In a separate run with the real home blocked, issuing and revoking a token worked, and the only file there that the helper and server tried to read was `.CFUserTextEncoding`. The service that runs Linux was not part of that run. Afterwards the owner's Macus had the same launchd jobs, and its settings and credential files had the same names, sizes and modification times.

| Task | Result |
| --- | --- |
| 5.1 Connect | Passed. With the page open and no click, there was no identity, helper process, token or request. One click created one identity, one redeemed token with the `incus` scope and one unrestricted `Macus.app` trust entry for that certificate. After a relaunch the list was live with the same identity and no new token, entry or request. |
| 5.2 Changes | Passed. Creating, starting, stopping and deleting showed correctly for all four instances each time. In the first round a stale row from a failed create, described below, was also listed. The four changes were repeated after a server restart and after an upgrade, with the same result. |
| 5.2 Server restart | Passed. The page showed "Last known list" while the server was away, then a complete live list. It did not enroll again. |
| 5.2 Upgrade | Passed for the page. While Incus was closed it showed "Last known list" and "Incus is closed to clients, for example during an upgrade." It returned to a live list by itself. |
| 5.3 Removal | Passed. The rows were gone from a capture taken about half a second after the removal was sent. Nothing connected again in the next 25 seconds or after switching pages. One new click added one token and one entry. |
| 5.4 VoiceOver | Not run. |

The upgrade used a second isolated state made by Macus `159babd3b742fabf3d743422e2ec1ee4d457b9e4`. That revision has the same Linux image with an older guest payload, so this was a reversible upgrade with no change of Incus version. It ran twice, with a rollback between. Only the second run was captured while Incus was closed.

The owner made the first connection in the window before the check had control of it. The check removed that entry and repeated the connection with an empty home, and the results for 5.1 are from the repeat. A press sent while other windows fully covered the app had no effect, so the app was restarted in view and the press repeated.

The check found three faults in Macus. None is fixed here.

- **A failed create leaves a row on a live list.** Creating a VM with too small a disk failed. `incus list` did not show it, but the page did, as Stopped. The rows were still there 20 seconds later, and one stayed for about a minute until the server restarted. Incus reported `instance-created` and then a failed operation, but no `instance-deleted`. The server's list follows lifecycle events only, so the app received no removal.
- **`macus runtime upgrade` reported a lost connection although the upgrade finished.** Both runs failed 60 seconds after the request. That equals the server's default idle timeout, which is the likely cause but was not confirmed.
- **`macus services remove` failed while a job was stopping.** launchd reported `SIGTERMed`, a state the helper does not accept. Running the command again finished the removal.

Not covered: VoiceOver, an upgrade that changes the Incus version, the trust of a certificate for Docker only, the menu and a notarized app.

### Terminal prototype

Task 1.1 of [`add-macus-instance-terminal`](../openspec/changes/add-macus-instance-terminal/design.md#2-the-terminal-engine) asked whether `alacritty_terminal` and GPUI Kit can carry a terminal. The prototype is on the branch [`feature/terminal-prototype`](https://github.com/upmaru/opsmaru-desktop/tree/99a849d38067ad5c2e34720426f0a50f4530a1cc/crates/terminal), which is not merged. All of its content is invented. It opened no connection, and no Macus was involved.

**`alacritty_terminal` stays the engine.** `vt100` was not built. The problems that appeared, unlimited memory and slow first drawing, are solved in our own code.

| Point | Result | How it was checked |
| --- | --- | --- |
| Keys before Kit's shortcuts | Passed. Tab, Escape, arrows, function keys and Control with every letter are sent. Command is never sent. Control-Tab and Control-Shift-Tab leave the terminal. | Headless window with Kit's own root and a page where Escape goes back, and key events in a hidden macOS window. macOS passes on the first press of a letter only in the active window, so the test makes that one call itself. |
| Key repeat | Passed. A held letter repeats and offers no accents. | Repeated key events in the hidden window |
| Input method and dead keys | Passed as far as it could be checked. Composed text stands at the cursor and is not sent, and the list of candidates belongs directly under it. Accepting sends the text once. Cancelling sends nothing. | The calls that macOS makes, in the hidden window. **No real input method or dead key was used.** |
| VoiceOver | Passed as far as it could be checked. macOS gets the name, the hint, every visible line with its place, the cursor and new output. | The questions that VoiceOver asks, in the hidden window. **VoiceOver was not turned on.** |
| 100 MB of output | Passed. No update took longer than 10 ms, and memory did not grow. | Release build, measured below |
| Endless zero-width characters | Passed with a limit before the engine. 20 MB of them take 98 MB in the engine alone and 2 MB with the limit. | Counted allocations |
| Clipboard and answers | Passed. Clipboard, title, link and notification sequences cause nothing. Every answer has a fixed form. Only numbers in it vary: the cursor's position, the size, and the number and state of a mode. | Written sequences, and 1.6 MB of random ones without a panic |

The engine showed one more fault. 100 MB inside a title that never ends take 192 MB in the engine alone. With the limit of 4 KiB they take 6 KB.

#### Speed and memory

Release build of `5a1a8b2`, which differs from `99a849d` only in how the test runs on Linux, on Apple M4 Max with 64 GB, macOS 27.2.1, 2026-12-25. The window has 150 × 40 cells at double resolution and updates 60 times a second. The output arrives as fast as it is read, on another thread. Drawing used the Mac's own text system and graphics, without showing the window. `cargo test --release -p terminal --test speed` repeats it.

| 100 MB of | Read in | One update: middle, longest | Control-C sent within | Heap after 50 MB, 100 MB |
| --- | --- | --- | --- | --- |
| Log lines | 0.6 s | 0.8 ms, 2.1 ms | 2.0 ms | 28 MB, 26 MB |
| A new color for every cell | 0.4 s | 1.6 ms, 8.3 ms | 4.0 ms | 44 MB, 34 MB |
| 21,000 different wide characters | 0.4 s | 5.5 ms, 5.8 ms | 10.7 ms | 56 MB, 57 MB |

100 MB pass so quickly that each row has only 30 to 37 updates. 1,000 MB gave 222 to 355 updates. The longest took 8.0 ms, Control-C was sent within 15.3 ms, and the heap stayed at or below 63 MB. An update is the work on the UI thread. Sending Control-C includes one more update. Drawing the picture on the graphics chip and reading it back took at most 10.4 ms, measured apart. An app does not read it back. The time from Control-C to a program that stops needs a real connection, so task 6.2 measures it.

A full scrollback of 5,000 lines with 200 cells takes 25 MB, or 110 MB if every cell has its own accents.

#### Packages and size

The release build of the app grows from 36,904,304 to 37,618,560 bytes, by 0.7 MB. For this the terminal was linked into the app in a build that was not kept.

| Added to the macOS app | License |
| --- | --- |
| `alacritty_terminal` 0.26.0 | Apache-2.0 |
| `cursor-icon` 1.2.0 | MIT, Apache-2.0 or Zlib |
| `home` 0.5.12 | MIT or Apache-2.0 |
| `rustix-openpty` 0.2.0 | Apache-2.0 with LLVM exception, Apache-2.0 or MIT |
| `signal-hook` 0.4.6 | MIT or Apache-2.0 |
| `vte` 0.15.0 | Apache-2.0 or MIT |

The lock file also gains `miow` 0.6.1 and `windows-sys` 0.59.0, both MIT or Apache-2.0. They are only for Windows and are not built.

#### Linux

The prototype [builds and passes its tests in CI](https://github.com/upmaru/opsmaru-desktop/actions/runs/51803303253) on Ubuntu 24.04 with x86_64, at `99a849d`. Those are the engine tests, the headless keys, focus and accessibility tests, and a debug run of the speed test with 2 MB. The checks in a hidden window are for macOS only. CI has no graphics device, so no picture was drawn there, and speed in a release build was not measured on Linux. The Linux app will not link the terminal.

#### Checks that need a person

These need the keyboard, the input sources and the voice of the Mac, so no test covers them. The window shows an invented shell that starts no program.

```bash
git fetch origin feature/terminal-prototype
git worktree add --detach ../terminal-prototype origin/feature/terminal-prototype
cd ../terminal-prototype
cargo run --release -p terminal --example try
```

1. Type `hello` and press Return. It answers `You typed: hello`. Hold `a`. It repeats, and no list of accents opens.
2. With the ABC or U.S. layout, press Option-E, then E. An accent appears at the cursor, then `é`.
3. Choose a Japanese input source and type `nihongo`. The text is underlined at the cursor. Press Space, and the candidates appear under it. Return accepts them. Type again and press Escape until the text is gone. Nothing of it stays.
4. Type `keys` and press Return. Press Tab, Escape and the arrows. Each prints what it sends. Control-Tab moves to the button below. Shift-Tab comes back. Control-D ends it.
5. Type `flood`, press Return and wait a few seconds. The window can still be moved and resized. Control-C stops the output at once.
6. Press Command-F5 to turn VoiceOver on. It says "Terminal, sample, shell open as root" and how to leave. Read the lines with Control-Option-arrows. Press Command-F5 again.

Report what differs. Task 1.1 can be ticked when all six behave as written. A fault they show is fixed in the [component](#terminal-component), which is built meanwhile. `git worktree remove ../terminal-prototype`, run in the first folder, cleans up.

### Terminal component

[`crates/terminal`](../crates/terminal/src/lib.rs) is section 2 of the same change. It has the engine, the view, the keyboard, selection and paste. It opens no connection. The Mac app and [design review](../README.md#offline-design-review) link it, the Linux app does not.

| Task | Checked by tests |
| --- | --- |
| 2.1 Drawing | Colors, wrapping, resizing, the alternate screen, wide and combining characters, 5,000 lines of scrollback, a view that stays in place, both themes at 800 × 540 and 960 × 640. The 16 colors have at least 4.5 to 1 against the background, except the one closest to it. |
| 2.2 Keyboard and pointer | Each key of the design's table, every key that Kit or a page binds, 48 keys with four combinations of Command, composed, accepted and cancelled text, drag, double-click, triple-click and the wheel |
| 2.3 Paste | Control characters, the end sequence, four forms of a line break, the question with its three ways out, every character that Unicode calls ignorable shown in it, 1 MiB, and one byte more, which is refused |
| 2.4 Untrusted output | Written sequences, and 1.7 MB of random ones with resizing, scrolling and selecting. Nothing panicked, memory stayed below 8 MB, and each answer had one of the fixed forms. |
| 2.5 Privacy | A process of its own prints, types, pastes and copies marked text, with logging and full error traces requested. Its output, its errors and the files in its home hold none of it. |
| 2.6 Design review | 22 states in both themes and sizes. Typed and pasted text changes nothing on the page. |

**Speed.** Release build of `a1b9ce0`, measured like [the prototype](#speed-and-memory) on the same Mac, 2026-12-25, six runs while other builds kept it busy. The worst value of all runs:

| 100 MB of | One update: middle, longest | Control-C sent within | Heap after 50 MB, 100 MB |
| --- | --- | --- | --- |
| Log lines | 1.1 ms, 13.0 ms | 11.1 ms | 28 MB, 26 MB |
| A new color for every cell | 1.9 ms, 9.3 ms | 4.7 ms | 44 MB, 34 MB |
| 21,000 different wide characters, most of them never drawn before | 5.6 ms, 7.8 ms | 12.2 ms | 57 MB, 57 MB |

In the other five runs no update with log lines took longer than 5.2 ms.

**Not covered.** The six [checks that need a person](#checks-that-need-a-person) are open. On Linux, CI runs the tests without a graphics device, so no picture is drawn there. Blocks such as `█` side by side show a faint line between them, because the font draws them slightly narrower than a cell. Nothing here has met a real shell.

### Terminal tab

This is section 4 of the same change. The tab is in [`crates/workspace-ui/src/shell.rs`](../crates/workspace-ui/src/shell.rs), which knows no connection. [`crates/desktop/src/shell.rs`](../crates/desktop/src/shell.rs) joins the connection with the terminal, on the Mac only.

| Task | Checked by tests |
| --- | --- |
| 4.1 Tabs | Pointer, keyboard and accessible press, that the page opens on Processes, that a shell and the reading continue across tabs, no tabs without a shell from the host, and the top row at 800 × 540 with every button and reason |
| 4.2 States | Valid and invalid names, one shell for a double-click, each reason why none can open, each end, focus, accessible names and one announcement for each state |
| 4.3 Leaving | Each row of decision 7 inside the window, with and without typed input, both answers by keyboard and pointer, Escape, a shell that ends while the question is open, and lost access |
| 4.4 The Mac app | Text in both directions, the answer to a program, the size, a full queue, the menu line, that leaving drops the shell, its text and its threads, and an adapter that stops. The shell is invented. The menu item was tested with real AppKit parts, without opening the menu. |

**Boundaries.** The isolation check found the engine, the script and the two connections in the macOS desktop only. Design review has the tab and the terminal but no connection. The change adds no permission and no embedded file, and no package that was not in the lock file.

With `e7ffa13`, every README check passed on Apple Silicon with 580 tests. A release candidate was built from a clean checkout. Its executable has 39,674,560 bytes and the same 23 embedded files as before. The 96 frames of the tab were rendered at both sizes in both themes and looked at.

`906c604` corrected which marks after an emoji the question before a paste leaves alone, and a test that used a key of the Mac on Linux. Every README check passed again, with 581 tests.

**Not covered.** The packaged app, a native window, the question after **Quit Macus** in a hidden window, VoiceOver, a real Macus and a real shell.

The output in the tests and in design review is written by hand or generated from fixed numbers. None comes from an instance.
