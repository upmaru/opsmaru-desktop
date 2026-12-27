# Check a Macus desktop and helper pair

Use an assembled Apple Silicon application whose reviewed desktop revision includes this diagnostic. Older applications may ignore the argument and open a window. Verify the product pin, receipt and seal before executing the pair.

```sh
"$app/Contents/MacOS/Macus" --check-macus-helper
```

The desktop handles this option before creating GPUI, the menu or the observer. The check uses only `capabilities --json`. It reads no gateway credentials, provisions nothing and registers no services. A successful reply is one JSON line, `{"status":"compatible"}`, and exit 0. Exit 1 reports `unsupported_host` for a valid negative capability response, `refused` for local selection or identity refusal, or `incompatible` for other failures including timeout, launch or malformed output. Extra arguments give `invalid_request` and exit 2. Compatibility alone grants no permission to change a runtime.

## Internal operations

The macOS desktop is the only consumer of `macus-helper`. There are no removal buttons or CLI forwarding options. A caller must check installation location, ownership, eligibility and confirmation, pass the selected directory to `Operation::start` and discard the handle on identity change. [Setup](#setup) is not one of these requests, because it outlives the app. Removal, inspection, the plan and the status require the account default `~/.tama/incus-mac`. The two [token requests](#enrollment-token) use `Operation::token` and the three [agent requests](#access-for-agents) use `Operation::agent`. Both take any absolute state directory.

| Request | Fixed arguments | Deadline | Success |
| --- | --- | --- | --- |
| Capabilities | `capabilities --json` | 10 s | Apple VZ host support, including false |
| Remove | `services remove --json` | 650 s | Removed or no-op |
| Recover | `services remove --stale --json` | 650 s | Removed or no-op |
| Inspect | `services inspect --json` | 15 s | Registered installation of the default state |
| Plan | `start --plan --json --without-client` | 15 s | What setup would do, or why it cannot work on this Mac |
| Status | `runtime status --json` | 15 s | State, last error and readiness, for diagnostics |
| Issue | `--state-dir STATE server trust token issue --name Macus.app --client-fingerprint SHA256 --expires-in 5m --output FILE --json` | 15 s | The token's ID. The token itself is only in the file |
| Revoke | `--state-dir STATE server trust token revoke ID --json` | 15 s | Revoked |
| List agents | `--state-dir STATE mcp client list --json` | 40 s | The access of the three agents |
| Add an agent | `--state-dir STATE mcp client add NAME [--allow-changes] --json` | 75 s | The new access. The token itself is only in the agent's file |
| Remove an agent | `--state-dir STATE mcp client remove NAME --json` | 45 s | Removed |

The running executable must resolve to `<name>.app/Contents/MacOS/Macus`. Open the sibling `Helpers/macus` without following any links. Require a singly linked executable owned by root or the user without set-id or group/other write permissions. Darwin starts it suspended. Its kernel-reported path, mapped device and inode and reopened identity must agree with the pinned file before resume. Failure terminates the suspended child. Product signing and verification remain responsible for the authenticity of files already in the bundle.

The child gets EOF on stdin, the account home from the password database, the owner's PATH for CLI discovery (with a system fallback), `LANG=en_US.UTF-8` and `NO_COLOR=1`. No shell, PATH lookup of the helper, state or loader overrides, fixture switches or credential variables are involved.

## Location

`Location::current()` classifies the running copy without the helper, so it can run on launch and while disconnected. The physical path of the executable must be `<name>.app/Contents/MacOS/Macus`, strictly below `/Applications` or the `Applications` folder of the account home from the password database, through plain folders only. Either folder must itself resolve to that path, so a linked or redirected folder, a lookalike such as `/Applications2` or a copy inside another bundle is outside Applications. macOS must confirm the bundle is not translocated (`SecTranslocateIsTranslocatedURL`, looked up at run time) and that its file system is writable and the same one that holds the folder, so a disk image or another volume mounted inside the folder is refused. Any probe that fails gives `Uncertain`. A stable result grants nothing by itself.

| Result | Meaning |
| --- | --- |
| `Stable(System)`, `Stable(Account)` | In `/Applications` or `~/Applications` on a writable volume |
| `NotBundled` | Not running as `Macus.app/Contents/MacOS/Macus` |
| `Translocated` | macOS runs a quarantined copy from a randomized read-only mount |
| `ReadOnlyVolume` | A read-only volume, such as a mounted disk image |
| `MountedVolume` | Another volume mounted inside an Applications folder |
| `OutsideApplications` | Downloads, a writable disk image, a lookalike or linked folder |
| `Uncertain` | macOS could not confirm the location |

## Inspection

`Request::Inspect` reads which installation registered the default state's services. The bundled helper interprets both launchd jobs and their saved property lists. Only an explicit owner request may start it, never launch, observation or reconnection. The reply must contain exactly `installation`, `state_directory` and, except for `none`, `executable`. `current` must name this app's helper path exactly, and the other kinds must name another executable consistent with their kind: a Homebrew `opt/macus` or `Cellar/macus/<version>` path for `homebrew`, any other path for `other`, and an `.app/Contents/Helpers/macus` path for `missing_bundle`. Paths must be absolute, end in `/macus`, have no empty, `.` or `..` components, stay within 1,024 bytes and contain no control, format or direction characters. `Executable` is display text only. Its debug form is redacted, and it is never run, linked, logged or used in a command. An error, including an older helper's `invalid_request`, is a typed failure. A result is a snapshot and never authorizes a change.

## Setup plan and progress file

Macus describes both formats, version 1, in [its documentation](https://github.com/upmaru/macus/blob/a3700893a4a1/docs/setup-progress.md). The decoders turn them into the types of `observation::setup`, which know nothing about Macus.

`Request::Plan` changes nothing, but like an inspection it runs only when the owner asks. The plan must be for the default state and name the eight stages that the app shows, in order. Additional fields and stages are ignored, and `client_setup` is left out. A contradiction, such as a cached appliance that must be downloaded, is refused. When setup cannot work on this Mac, the reply is `Impossible` with the helper's reason: one line of at most 300 characters without control characters, for display only. An older helper that does not know the plan gives `InvalidRequest`.

`Record::decode` reads the progress file. It needs a complete header of version 1, and otherwise returns nothing. It leaves out a last line that is not complete and ignores lines, stages and states that it does not know. The first result line ends the run. An unknown result counts as a failure. It does not check whether the process in the header still runs.

## Setup

`Setup` belongs to the default state. `Setup::of` gives none for another selection.

**Reading.** `Setup::read` reads `setup/progress.jsonl` and looks whether `server/endpoint.json` exists. It runs nothing and writes nothing, so it can run at launch. The progress file counts only if it is a regular file of at most 1 MiB that belongs to the user, that others cannot change and that is not behind a link or in a folder that others can change. The account home itself can be a link. A run without a result goes on only if the process with its ID has the start time from the header. Otherwise the file is read once more, because the run can have ended in between, and then counts as interrupted. `Setup::follow` repeats this every second in a thread and sends each change until its receiver is dropped.

**Starting.** `Setup::start` runs the same verified helper with these arguments:

```
start --without-client --progress json --progress-file STATE/setup/progress.jsonl
```

It creates missing folders of the state with mode 0700 and refuses links and folders that others can change. The helper leads a session of its own, with no input and with `setup/start.log` (0600) as both outputs, and gets the usual handling of `SIGHUP`, `SIGPIPE`, `SIGINT` and `SIGTERM`. The app sends it no signal and keeps no pipe to it. A thread only collects its exit status. No other service work of this app can begin until the start is answered:

| Answer | Meaning |
| --- | --- |
| `Going` | The progress file names this process, or another setup that was there first and goes on |
| `Refused` | It ended without a progress file. The reason is the message after `Macus failed (…)` in its part of the log |
| `Deadline` | It runs, but wrote no header within 30 seconds. It is left alone |

**Screens.** `crates/desktop/src/setup.rs` gives the shared window functions for [the first run](overview.md#first-run). At launch it only reads. After **Set up this Mac** it asks for the location, `Inspect` and `Plan`, each only if the one before allows setup. **Set Up** repeats all three and starts nothing if the plan is another one. **Try Again** repeats them too, but accepts a new plan, because a failed run changes it. The shared view knows no path, process or command to run.

**Diagnostics.** `Setup::diagnostics` runs `runtime status --json` and returns a text with its known fields and the last 200 lines of `start.log`. The home folder becomes `~`, control characters are dropped, and values that look like secrets are masked by the rules for [command lines](macus.md). Nothing is sent.

## Enrollment token

`Token::Issue` and `Token::Revoke` serve [Connect to workloads](macus.md#connect-to-workloads). They do not touch launchd, so they accept the state directory that the observer selected and an app outside Applications. The state is an argument and never comes from the environment.

The state directory, fingerprint, token ID and output file are checked before launch. The reply must name the same state directory, and for a new token the same output file and fingerprint and only the `incus` scope. An ID in a refused reply is not used, not even to revoke, and that token expires after five minutes. An older helper rejects the option or answers without these fields, which the app reports as a helper that needs an update. Token requests can run beside another operation.

## Access for agents

`AgentRequest` lists, adds and removes the access of the owner's own agents, such as Claude Code. Macus calls them [agent clients](https://github.com/upmaru/macus/blob/952cd0a/docs/mcp.md#with-the-bridge). The page that [connects an agent](overview.md#connect-an-agent) uses these requests, one at a time. `add` and `remove` run only after a press. `list` runs when the page opens, and once by itself in each launch, after Macus is ready and outside the first run.

**What can be asked for.** There are three agents with fixed names: `claude`, `codex` and `other`. There are two accesses: look only, with the scopes `runtime.read` and `incus.read`, and changes, with `incus.write` and `incus.exec` as well. A caller chooses one of each and cannot pass a name, scope, expiry or path as text.

**What counts as a reply.** The reply of `add` must name the agent, its token file in the observed state, the bridge command that the app expects, a token that works and exactly the scopes asked for. Entries of `list` are checked in the same way, except the command. Entries with other names belong to the owner's own use of `macus` and are ignored. Token IDs are checked and dropped. No text of a reply leaves the decoder.

**What an agent has.** `observation::pairing::Grants` says how each agent stands at a given time. A token works if its state is `active` and it has not expired. The access of an agent is that of the token in its file. If another token still works, for example because Macus could not revoke it, that is reported too, with the wider access if there are several.

**Failures.** `InvalidRequest` means a helper from before this feature, and `NotFound` after `add` or `list` a server from before it. `add` can fail with the same codes before and after the new token is in the file, so ask for the list after any failure.

**Cancellation.** `add` replaces a token in steps, and stopping it halfway can leave two that work. An `add` or `remove` that was started therefore goes on to its end when the handle is cancelled or dropped, and only its answer is lost. The deadlines are longer than Macus's own limits for the same reason. Reading the list stops at once.

`agent_command` returns the command that connects an agent, for the owner to paste. It names the helper by its full path and the token by its file, puts words with other characters than letters, digits and `/ . _ : -` in single quotes, and refuses a path with control or invisible characters. It runs nothing. The agent keeps that path, so a caller must first check that the app is in an Applications folder.

These are fixture checks against the source of Macus `952cd0a`. Nothing was run against a real Macus, Claude Code or Codex.

## Results and cancellation

Only a matching exit-0 object on stdout with an empty stderr can succeed. A failure must have empty stdout and one error envelope on stderr. Exit 1 accepts `conflict`, `invalid_configuration`, `not_found`, `unavailable`, `timeout`, `io` or `invalid_request`. Exit 2 accepts only `invalid_request` and exit 130 only `interrupted`. Unexpected signals, invalid UTF-8, repeated keys, mixed replies and state mismatches fail the protocol. The adapter returns typed facts. No raw message, path or suggested command is logged, displayed or run, except the reason of a plan as described above.

A worker drains both streams fairly with 1 MiB per stream. Each handle has a single result and a one-slot progress queue with coalesced line counts. Await `finish` off the rendering path. Cancel or drop the handle when its context ends. A [change for an agent](#access-for-agents) goes on without it. Overlap returns Busy. Cancellation suppresses queued results and progress. Deadline, cancellation and stream overflow stop the direct child, with up to five seconds before forced termination and reaping. Descendants holding a pipe get at most five seconds of drain time after direct exit. Independent services receive no signals. Reobserve before offering another action. A cancellation cannot undo completed changes.

## Verification

Run `cargo test --locked -p macus-helper` and, after a locked workspace build, `python3 -B scripts/check-isolation.py`. [Protocol fixtures](../crates/macus-helper/tests/fixtures/README.md) use synthetic identities. Native child tests cover image substitution, redirection, all argument vectors, the detached setup and its life after the app, a hostile PATH, flooding, stalled readers, cancellation, reaping and inherited pipes. The isolation check verifies dependency and binary boundaries and runs the production diagnostic with a recording test double on Apple Silicon. The observer and shared views have no dependency on the adapter. Location tests use a synthetic file system for every refusal and the real probes for a temporary account folder. Run `cargo test --locked -p macus-helper -- --ignored disk_images` to mount real read-only and writable disk images with `hdiutil`.

A real pair also requires independent [candidate verification](candidates.md) and Macus assembly checks. Keep service activation, installed hardware, signing for distribution and notarization separate.

### Development verification

The [native checks for `ccbbebd`](https://github.com/upmaru/opsmaru-desktop/actions/runs/50367203098) cover locked builds and tests, formatting, isolation, Clippy and native candidates on Apple Silicon macOS and x86-64 Linux. The local Apple Silicon run passed 76 tests. A clean local combination of that commit and the Overview change at `88c66c8` passed 77. With a synthetic loopback endpoint, the window made two TLS connection attempts after an intentional disconnect. The recording helper received no calls.

The following evidence applies only to the local combined development pair. The Macus checkout started at `80dc95b` with a local candidate pin, the corresponding icon inventory and the desktop diagnostic added to the assembly check.

| Input | Reviewed value |
| --- | --- |
| Desktop, aarch64-apple-darwin | `98f66aaf90755f056b77e4418ed9acd1d251ec60` |
| Desktop tar SHA-256 | `0367d30a6194168674ff50d0d9399255da97ff6779f957817fd3c3773380b4d1` |
| External manifest SHA-256 | `77d06daff8c88a7940e14e8f5b3fe09dff88d51b38d3c6b88bb9dd3dd9430dc3` |
| Macus helper and server, both 0.1.0 | `17ac3ce2d650de3236f94a5b2a31d8ab5ff92567` |
| Signed helper SHA-256 | `d03888196d1f93cf085a98ed5feb126b76185dddf0f5bcf1e93ea42f1fd4c464` |
| Server build manifest SHA-256 | `0436f29df15801d3f018691d76df92b5a9d010a409e087bdf81b88d7070bbe19` |

Both verifiers recovered the clean release executable. The receipt, embedded helper identity and server build matched. The packaged desktop returned `compatible` with exit 0, the server launcher evaluated OTP 27 and 20 selected Macus CLI and service fixture tests passed. A corrupt input failed before staging and the original executable and resource seal hashes stayed unchanged. Deep strict signature verification and the pair check passed again after ZIP extraction. A brief launch with the menu disabled left an empty temporary state directory unchanged.

These local revisions are verification inputs only. Macus retains its existing product pin until a merged candidate passes its own review. No registered service, real VM, installed lifecycle, Developer ID signing or notarization was tested.

### Location and inspection verification

On Apple Silicon, the locked workspace build, formatting, Clippy with warnings denied and the isolation check passed, and 93 workspace tests passed. The isolation check ran the production `--check-macus-helper` diagnostic in a temporary synthetic bundle. Location tests cover both Applications folders and subfolders, lookalike, linked and redirected folders, Downloads, nested bundles, translocation, read-only and mounted volumes and every failed probe with a synthetic file system, plus the real probes on a temporary account folder. The opt-in `hdiutil` test mounted a read-only image, a writable image and an image inside a temporary account `Applications` folder, and they were refused as `ReadOnlyVolume`, `OutsideApplications` and `MountedVolume`. Inspection tests use the Macus `f717d0d` fixtures through the native test double and cover the recorded arguments, refused non-default selections, every installation kind, mismatched identities, unsafe paths, conflicting output, older helpers, overlap, cancellation, late replies, deadlines and a decoy first on PATH.

Real translocation was not exercised. At that revision no window showed these results (see [window integration verification](#window-integration-verification)), and no packaged pair or registered service was inspected. Product qualification remains task 3.1 of `check-macus-installation`.

### Window integration verification

The Macus window shows the running copy's location and its registration on the Overview page under **App installation**, connected or not. A refused location adds a warning at the top of the page that asks the owner to move Macus to an Applications folder and reopen it. The desktop classifies the location at launch and passes presentation data to the shared view. It binds a **Check installation** request to the observer's own selection only when that selection is the account default state. Any other selection shows that ownership cannot be established and offers no request. Activating the control starts one read-only `Inspect`. A retry or a change of target clears the previous result. A change of selection also forgets the request. Disposal cancels work in flight, and replies with an earlier token are ignored. The window offers no setup, removal or recovery. The Linux client and design review receive no installation facts and do not link the helper. The isolation check now also requires the translocation probe symbol in the macOS desktop only.

On Apple Silicon, the locked workspace build (including the offline variant), formatting, Clippy with warnings denied, the isolation check and strict OpenSpec validation passed, and 108 workspace tests passed with the 2 opt-in disk image tests ignored. Shared view tests cover every location with live, offline and missing connections. They also cover every registration result and failure from the keyboard in both themes with live and offline connections. Each case activates the check, then asserts focus, the shown owner and executable, retry and an empty set of runtime actions. Further tests cover overlap, retries, changes of target and selection, late replies, disposal, the non-default selection and observation with reconnection before any request. Desktop tests decode the Macus inspection fixtures with the adapter's decoder and map every failure to an unavailable result. They also check that only the default selection gets a request and that, outside a bundle, it is refused before a child starts. Mutations that removed the reply token check, the overlap guard, cancellation on reset or the reset on a context change were caught. So were a check started on presentation or on each observation update and a request for a non-default selection. A synthetic bundle of the debug desktop with a recording helper was launched for six seconds with a temporary state directory. The helper received no calls and the state directory was not created.

On x86-64 Linux, CI run [50866797801](https://github.com/upmaru/opsmaru-desktop/actions/runs/50866797801) at `fc04a2c` passed the clean offline build, formatting, Clippy, workspace tests, isolation and candidate verification. The isolation check confirmed that neither the Linux desktop nor design review contains the helper diagnostic or the location probe.

Not covered here: pixel-level review of the focus ring (the Kit theme enables it and the tests assert focus), real translocation and any inspection of a packaged pair or registered service. Product qualification remains task 3.1 of `check-macus-installation`.

### First run verification

**Fixtures and invented data only.** On 26 December 2026 the checks in the README passed on Apple Silicon for the change that added [the first run](overview.md#first-run).

- The decoders use the examples recorded by Macus at `a370089`. The setup run uses temporary folders and a small program in place of the helper. One test ends the process that started it and finds setup still running.
- The window tests supply every fact and reply themselves. They cover each answer, each end of a run, double presses, late replies, earlier runs, focus, tab order, names, roles and announcements.
- Important safeguards of the run and the screens were undone one at a time, 67 in all. A test failed for each, except for a second guard against ending setup if the app's own thread fails.
- All 96 pictures of the first run were looked at.
- The first run and [the Terminal tab](overview.md#terminal) were tested together. The first run never covers an open instance, so an open shell stays visible and quitting still asks about it. On the pages of the first run, the terminal's shortcuts do nothing and no key changes the page behind. Undoing each of 4 safeguards made a test fail. Design review goes through all 23 scenes in both sizes and themes.

Not done: a setup with a real Macus, the packaged app, VoiceOver, and measured durations. They are sections 5 and 6 of `add-macus-first-run`.

### Connect and Ready verification

**Fixtures and invented data only.** On 26 December 2026 the checks in the README passed on Apple Silicon for the change that added Connect and the page that [connects an agent](overview.md#connect-an-agent).

- The requests were checked against the source of Macus at `952cd0a`, with written replies, temporary folders and a small program in place of the helper. A shell read the same words from the commands, also with spaces, quotes and `$` in a path.
- The window tests supply every fact and reply themselves. They cover access that is missing, look only, with changes, ended, removed or changed elsewhere, both tokens of an unfinished change, each failure, double presses, late replies, leaving, the clipboard, the Help menu, focus, tab order, names, roles and announcements.
- The page and an open shell were tested together, with an unused and a used one. Output that arrives meanwhile is there after **Done**, and the focus returns to the terminal. No key, paste or Control-C on the page reaches the shell. Quitting asks about a used shell over the page, and the question goes away if the shell ends by itself. When the shell, the instance or the access goes meanwhile, the page after **Done** says so and has the focus.
- 30 safeguards of the two pages were undone one at a time. A test failed for each. Seven had no test at first, among them the one that keeps a late answer off the clipboard after leaving, and got one.
- All 122 pictures were looked at, and the four of the question over the page. In a window of 800 × 540 the message after **Copy** pushed the button out of view. The page now scrolls to it.
- The focus ring of the new controls has a contrast of at least 5.4:1 in Light and 6.2:1 in Dark.

The change was merged with [#80](https://github.com/upmaru/opsmaru-desktop/pull/80). For its last revision `766a9f8` the [native jobs](https://github.com/upmaru/opsmaru-desktop/actions/runs/51904809307) passed on Apple Silicon macOS, x86-64 Linux and ARM64 Linux: the clean build, formatting, tests, Clippy, the isolation check, the candidate tests, and a candidate that was built and verified. Strict OpenSpec validation [passed](https://github.com/upmaru/opsmaru-desktop/actions/runs/51904813458) too.

Not done: a request to a real Macus, the packaged app, VoiceOver, and a connection from Claude Code or Codex. They are sections 4 and 5 of `add-macus-agent-connection`.

### Packaged app check

The assembled `Macus.app` was opened on Apple Silicon with macOS 27.2.1. It pairs Macus `b3987d8fec0750a198ac392a94610c20d14649c3` with desktop `72df25aebb7b5702970bbd9275d8c6b7006a9b0a` and has an ad-hoc signature. The signature passed strict verification for every copy opened. The Mac had an ordinary Macus installation, set up by another copy and running, which was only read.

| Opened from | Location shown |
| --- | --- |
| `~/Applications` | In your Applications folder |
| `/Applications` | In Applications |
| A folder outside Applications | Outside Applications, with the request to move the app |
| A disk image mounted read-only | On a read-only volume, with the request to move the app |

- In `~/Applications`, **Check installation** showed "Registered by another installation" with the executable that registered the services. The helper in `/Applications` gave the same answer to the same request on the command line. The button was not used there, because the window was on a desktop that was not in view.
- Access history showed all 62 saved records, and a filter found the same 9 records as a search of the file.
- Afterwards the installation's settings, credentials, launchd jobs and the app's preferences were the same as before. Both copies were removed.

The check found two faults, both fixed after this revision:

- The window showed "Offline. The local service is unreachable" although the gateway was running. That Macus, built at `5486cd9`, has no `/live` route and answers 404. The observer treated the 404 as a temporary failure, so it kept retrying while the app was open, even with the window out of view, and never said that Macus was too old. The window now shows [Update required](macus.md) and waits for a restart.
- Until the first update arrived, the window showed "This build has no live adapter". Windows opened on a desktop out of view kept that message in their captures. It now shows Connecting.

Not covered here: translocation, a volume mounted inside Applications, an uncertain location, the other registration results, live status, dragging, full screen and macOS 26. Task 3.1 of `check-macus-installation` stays open.
