# Observe a local Macus installation

Build on Apple Silicon with the repository toolchain. Launch with an absolute directory to inspect one installation.

```sh
cargo run --locked -p opsmaru-desktop -- --state-dir "$HOME/.tama/incus-mac"
```

Use `--state-dir PATH` or `--state-dir=PATH` once. The selection function accepts a saved Settings path after that override. This build has no Settings editor. With neither, the client checks `MACUS_STATE_DIR`, then `TIM_STATE_DIR`, then the home default shown above. An invalid selection stops discovery. It never chooses a different installation, creates state, runs the CLI or starts the service.

The packaged app also exposes a separate [read-only helper diagnostic](macus-helper.md). Opening or reconnecting the workspace never runs that check.

The window and Mac menu share a runtime subscription. Close the window to keep the menu status, choose **Show Macus** to return, or **Quit Macus** to end observation. Launch with `--no-menu` for a window alone. When the runtime is ready during an upgrade, check the phase and instance access separately. A stale snapshot is the previous authenticated reading.

Select **Access history** to focus the request filter once access is verified. If access is lost while you use the filter or table, focus moves to **Access history** in the sidebar and returns to the filter with access. Focus anywhere else stays where it is. Search is case insensitive across displayed fields, including admission and loss details. Up and Down select a result. Use horizontal scrolling for later columns. Escape clears a nonempty filter. Escape with an empty filter returns to Overview.

| Source | What you can see |
| --- | --- |
| Checking access | The initial owner check is pending. Requests stay hidden. |
| Saved history | The selected owner's files are readable, including offline. The first read loads up to 5,000 recent records. |
| Catching up with local history | The reader follows rotation while it waits for file and stream records to overlap. |
| Live history | The gateway's recent batch and pushes join saved records. The table retains up to 50,000 requests. |
| Cannot verify local history | Ownership or file checks failed. |
| Access denied | Authorization was refused or revoked. |

A warning by the time marks loss. The Loss column distinguishes reported drops from gaps in sequence numbers. Selection follows the request while it remains in the results. Losing access or changing installation clears the rows, filter and selection.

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

- The client joins only while the Instances page is open in a visible window. The menu never joins. Opening another page, or hiding or closing the window, leaves the topic and drops the list.
- A complete list replaces every row. Other messages add, change or remove single rows, identified by project and name. Once a list is not current, only a complete list makes it current again. The client does not poll.
- If only this topic is lost, or a join fails or gets no answer within 10 seconds, the last rows are marked as not current. The client joins again on the same connection after 1 second, then doubles the wait up to 30 seconds. A current list resets the wait. Runtime status continues.
- If Macus answers that this app is not trusted, the rows are cleared. The client does not ask again on that connection. Any other failed join is tried again as above. A server without the topic counts as unsupported.
- A message with another version, or with a missing or mistyped field, stops only the list. The client leaves the topic and keeps the last rows as not current. It asks again when the owner reopens the page or the connection is made again. Runtime status continues.
- The page gets at most 10,000 rows, the first by project and name, and whether there are more. The client reads messages up to 16 MiB. A larger list ends the connection once. The client then reconnects without the list and asks again only when the owner reopens the page. Unknown types and statuses stay as received.

### One instance

The app reads one instance at a time, while its [view](overview.md#one-instance) is open. The `instance:PROJECT:NAME` topic follows [Macus 11785ec](https://github.com/upmaru/macus/tree/11785ec20d8e065ba667298d7c3229db814218eb).

- `server/lib/macus_web/instance_channel.ex` defines the topic name, who may join, the join replies and the messages.
- `server/lib/macus/live/instance.ex` defines when there is no reading and why.
- `server/lib/macus/live/instance/snapshot.ex` defines the fields of a reading.
- `server/test/macus_web/instance_channel_test.exs` gives the expected exchanges.

[instance-messages.json](../crates/macus/tests/fixtures/instance-messages.json) was written by hand from that source with an invented instance, processes and addresses. Nothing was recorded from a server or an instance. The topic has not been checked against a real Macus.

It needs the same certificate as the list. While the app is joined, Macus runs a small script inside the instance every 2 seconds.

- The client joins only while an instance is open on the Instances page in a visible window, and only after a current list contains it. It holds one such topic at a time. Leaving the view or the page, or hiding or closing the window, leaves the topic and drops the reading.
- A new reading replaces the last one. The client does not poll, and a reading never becomes old by its age.
- If the topic or the connection is lost, the last reading stays as last known, with the reason and the time. The client joins again after 1 to 30 seconds, as for the list. The list and Overview continue.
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

### Connect to workloads

**Connect to workloads** on the [Instances page](overview.md#instances) asks the selected Macus to trust this app's own certificate. Starting the app, opening the page and reconnecting never do. One click makes one attempt.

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
| The app has no bundled helper, or the helper is too old | Says so. Overview and Access history continue. |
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
