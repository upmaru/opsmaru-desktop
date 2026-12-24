# Show one Macus instance and its processes

## Why

The Instances page shows which containers and virtual machines exist, but not what runs in them. Macus already sends the processes, addresses and resource use of one instance on a live channel. The app does not use it yet.

## What Changes

- Open an instance from the list with **Open**, Enter or a double-click, and go back to the same row.
- Show a summary with status, start time, CPU, memory and addresses.
- Show its processes as a live tree. Selecting one shows its command line and working directory.
- Hide values in them that look like passwords or tokens, with a button to show them for that process. This is best effort, and the page says so.
- Subscribe to that instance only while its view is on screen.
- Say why processes are missing or out of date, and mark old readings as last known.
- Keep command lines and working directories out of logs, errors, files, fixtures and evidence.

Everything is read-only. The terminal is the next change. Finding coding agents among the processes, filtering, sorting and collapsing the tree come later. Start, stop, create and delete are not planned here.

## Capabilities

### New Capabilities

- `macus-instance-detail` covers opening and leaving an instance, its subscription, the summary, the process tree, each state, and how process details are protected and secrets in them hidden.

### Modified Capabilities

None. The view is part of the Instances page, so the requirements in `macus-instances` still apply to it.

## Impact

**Macus needs no change first.** Its [`instance:PROJECT:NAME` channel](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus_web/instance_channel.ex) already sends everything used here. The [design](design.md#macus) lists its limits.

The change touches `crates/macus`, `crates/observation`, `crates/workspace-ui` and `crates/design-review`. It adds no dependency. Linux gets none of the Macus access. It builds on [`add-macus-instances`](../add-macus-instances/proposal.md), whose code is merged and whose checks on a real Macus are still open.
