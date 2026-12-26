# Design

## Context

The Macus plan settles the contract and most behavior: when the flow appears, the plan, the progress file, the detached run, retry and diagnostics. This design covers only how this repository carries it out. It was written against Macus [`a370089`](https://github.com/upmaru/macus/tree/a3700893a4a1), which has `start --plan --json` and `start --progress json --progress-file`.

**Nothing here has been run against a real Macus.** Tests use recorded examples, temporary folders and a small program in place of the helper.

## Goals / Non-Goals

The owner gets from opening the app to a running Macus without a terminal, always knows what happens, and loses nothing by quitting. No setup starts without a click. The app gains no way to run anything but its own bundled `macus`, and never opens the private sockets.

Connect, Ready, removal, updates and the command line tool are left out. So is recovery of a registration whose app is missing.

## Decisions

### 1. Where each part lives

| Part | Place |
| --- | --- |
| The stages, plan and run as plain types without dependencies | `crates/observation` |
| Decoding, requests, starting the run, reading files and processes | `crates/macus-helper`, macOS only |
| Screens, wording, estimates | `crates/workspace-ui`, from supplied data and functions |
| Joining the two | the macOS part of `crates/desktop` |
| Invented examples of each screen | `crates/design-review` |

The shared views receive data and functions. They know no file, process or command. `scripts/check-isolation.py` verifies that the Linux app and design review contain no part of the setup code.

### 2. What to show at launch

Only the default state gets the flow. An app that watches another state never shows it.

The app reads two things once, before the first frame: `setup/progress.jsonl` and whether `server/endpoint.json` exists. In this order:

1. The run in the progress file is going, failed or was interrupted: show it.
2. An endpoint is published: no flow.
3. Otherwise: Welcome.

A progress file that ends with `ready` does not count, nor does one that cannot be read, has no complete header or has a newer version than 1. In those cases only the endpoint decides. That is safe, because the helper takes its own lock and keeps an unreadable file before it writes a new one.

A Mac that is already set up needs one read and no thread. While the flow shows, a thread reads the file, the endpoint and the process about once a second, and only sends what changed. It ends with the flow.

**Leaving.** Welcome and the review end when an endpoint appears, because someone set up Macus elsewhere. A failed or interrupted run ends when this app has a certificate and the gateway reports the runtime ready. A run that is still going stays on screen.

### 3. Reading the progress file

Open it without following links, and accept only a regular file that belongs to the user, is not writable by others and is at most 1 MiB. Read complete lines only; the last one may be half written. Ignore unknown fields, lines, stages and states, so that a later Macus can add some. A stage's times come from its first and last lines.

**Is it still running?** A result line means that the run ended. Without one, ask the kernel for the process with the header's `pid`. It is running only if its start time, in whole seconds, equals `started_at`. A process ID that was used again therefore shows as interrupted. A run can end between the two reads, so the file is read again after a process turns out to be gone.

The kernel's start time is wall-clock time as it was when the process started, so a later clock change does not affect it.

### 4. Get Started

A copy that is not in Applications gets the existing warning in place of the button. Otherwise the app runs `services inspect --json`, and then depends on the answer:

| Answer | Next |
| --- | --- |
| Nothing registered, or this copy | `start --plan --json --without-client`, then the review |
| Homebrew or another copy | "Macus is already set up", which copy, and Continue. Nothing is changed. |
| A copy that is missing | An explanation: open that copy again, or remove the leftover services with `macus services remove --stale`. No action here. |
| Anything unclear | An explanation and **Check Again** |

When the plan fails because this Mac or the state cannot be used, the page shows the helper's reason and **Check Again**. This is the only message of a request that the adapter passes on.

An older or newer helper that does not know a request, or answers with another version number, stops the flow with "This version of Macus does not fit the app". Nothing is changed and no other copy is tried.

### 5. The review and Set Up

The review shows the plan's figures and folder, and the steps that will run. The app has no such figures of its own.

**Set Up** and **Try Again** first repeat the location check, the inspection and the plan. This is the check of the contract before a change, and it notices what happened since the page was shown. If the figures of the review changed, the app shows the new ones and asks again. A second press while one is under way does nothing.

### 6. The run

After these checks the app creates missing folders of the state and `setup` with mode `0700`, refuses links and folders of other users, opens `setup/start.log` for appending with mode `0600`, and starts:

```
macus start --without-client --progress json --progress-file STATE/setup/progress.jsonl
```

The child is the same verified executable as for every other request and starts suspended until its identity is checked. It gets its own session, no input, the log for both outputs and default signal handling. The app keeps no pipe to it, sends it no signal and does not wait for it, except that a thread collects its exit status while the app is open.

The app then waits until the progress file's header names the child's `pid`. From then on only the file counts. If the child exits first, setup failed before it had a file: a held lock, a refused folder or a wrong option. If the file shows another run that is going, the app follows that one. Otherwise it shows that setup could not start, with the last message from the part of the log that this child wrote.

There is no Cancel, because Macus defines none for a detached run. The app never starts a run by itself, even when it cannot tell how the last one ended.

`setup --json` with attached progress is removed from the adapter with its two request types. No screen offered it.

### 7. Progress

**Steps.** The titles and explanations are the app's own. `client_setup` is not shown, because the app leaves it out. `readiness` is reported as active from the start of provisioning, so it shows as pending until provisioning is complete. Acquisition with the detail `cached` and skipped steps show "Already done". A failure without a failed stage shows on its own.

**Weights.** Each step has a typical duration, a constant in the app. The download counts by its size, at 12 MB each second until the real speed is known. These are guesses until a hardware run is recorded, and one table holds them.

**Time left.** For the active step, use the measured speed of the last ten seconds, or the typical duration less the time it has run. When a step takes longer than typical, assume that it needs a further 15 % of the time so far, so the estimate grows and never reaches zero. Show "About 4 minutes left" or "Less than a minute left". Show none while a download stands still. The bar never moves back within one run. Between lines the app counts the time itself.

**Screen reader.** One live region says each new step, the failure and the end, and not every number. The bars have a value in percent.

### 8. Failure

The failed step stays open with the message from the file, cleaned and shortened, and finished steps collapse to their titles. The page always says that the disk and Incus data were kept. It says that a finished download was kept, or that an unfinished one starts from the beginning. **Continue** is offered as well when an endpoint is published.

Interrupted means that the run ended without a result, for example because the Mac was switched off.

**Copy Diagnostics** runs `runtime status --json` after the click and copies the few known fields of its answer, or only the kind of its failure, followed by the last 200 lines of `start.log`. The home folder becomes `~`, and values that look like secrets are masked with the rules that the process list uses. Macus writes no secret to that log; the masking is a second barrier. Nothing is sent, and the page says to read the text before sharing it.

### 9. The end

After `ready` the page says that Macus is running, with one button to the app. Until Connect exists, that button and every Continue open Instances, where **Connect to workloads** is. The flow never shows steps that do not exist yet.

### 10. The page

The flow fills the window. The sidebar would show pages without content. The strip at the top stays, for dragging and the appearance control. At launch, focus is on **Get Started**. On the review and after a failure it is on the page, not on the button, so that pressing Enter twice does not start setup.

## Risks

- **A hung setup.** Nothing in the app stops it. Macus's own time limits apply, and Copy Diagnostics still works.
- **The state folder is created by the app.** Macus accepts an existing private folder, and the app creates it only after Set Up.
- **Weights are guesses.** The bar can be uneven, but not wrong about what is done.
- **Two windows or two copies of the app.** Macus's lock lets one setup run. The other app follows it.

## Migration

None. An installation that works shows no flow.
