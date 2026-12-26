# Set up Macus from the app

## Why

Someone who has just downloaded Macus opens the app and sees a gateway that is offline. To get further they must open a terminal and run `macus start`. The Macus plan [`add-first-run-onboarding`](https://github.com/upmaru/macus/tree/a3700893a4a1/openspec/changes/add-first-run-onboarding) replaces that with four steps in the app: Welcome, Set up, Connect and Ready. The owner approved it on 26 December 2026. This change builds the first two here.

## What Changes

- Show **Welcome** on a Mac where Macus has never been set up. The app decides this from files alone, runs nothing and writes nothing.
- After **Get Started**, check for an existing installation and show what setup would do: the download, processors, memory, disk and folder.
- After **Set Up**, run the bundled `macus start` on its own, so that it continues when the app quits.
- Show its progress: an overall bar with an approximate time left, each step with a plain explanation, the download and the phases of the first boot.
- When the app opens again, continue with a setup that is still running, failed or was interrupted.
- After a failure, say what failed and what was kept, and offer **Try Again** and **Copy Diagnostics**.
- Leave an installation that belongs to Homebrew or another copy alone.
- Remove the attached setup request that no screen ever offered.

Connect and Ready are not part of this change. They wait for agent tokens in Macus and get their own tasks. Until then, the flow ends at the app's existing pages, where **Connect to workloads** already is. Command line linking, updates, removal, signing and the disk image are not part of it either.

## Capabilities

### New Capabilities

- `macus-first-run` covers when the flow appears, the checks before setup, the detached run, following it, its progress, failure and diagnostics.

### Modified Capabilities

- `macus-bundled-helper`: setup is no longer a request that ends with the window, and the start plan and runtime status are new read-only requests.

## Impact

The contract is Macus's: the start plan, the progress file and the rules for the app's authority are defined and tested there. This repository decodes them with the examples that Macus recorded.

The change touches `crates/observation` for plain types, `crates/macus-helper` for the requests, the run and the files, `crates/workspace-ui` for the screens, `crates/design-review` and the macOS part of `crates/desktop`. Linux gets none of it. No crate is downloaded.

It builds on [`add-macus-bundled-helper`](../add-macus-bundled-helper/proposal.md) and [`check-macus-installation`](../check-macus-installation/proposal.md), whose code is merged.
