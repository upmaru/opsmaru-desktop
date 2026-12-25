# Start, stop and restart a Macus instance

## Why

The app shows instances and what runs in them, but the owner must use the `incus` command to start or stop one. On 25 December 2026 the owner agreed to plan these three actions, each with a confirmation.

## What Changes

- Add **Start**, **Stop** and **Restart** to the page of one instance. Each asks for confirmation first.
- Send the request to the native Incus API with the certificate the app already has. Send it once, and never again if it may have arrived.
- Follow the operation to its end and say what happened, including when the answer is lost.
- Stop and restart cleanly, waiting up to 60 seconds. Offer force only after that wait ran out, with a second confirmation.
- Check just before sending that it is still the same instance.
- Refuse to stop or restart a temporary instance, because Incus deletes it when it stops.
- Offer no actions for the instances that Macus runs for Docker.
- Replace the texts that call the page read-only.

Create, delete, configure, snapshot, freeze and resume are not part of this change. The list gets no buttons. The terminal and the agent list have their own plans.

## Owner's choices

Each can change without changing the rest of the plan.

| Choice | Recommendation | Why |
| --- | --- | --- |
| Where the buttons are | On the instance page only | You see what runs in the instance before you stop it. Buttons on the list can come later. |
| How long a clean stop may take | 60 seconds | Most systems need less. Incus would wait 10 minutes. |
| When force is offered | Only after a clean stop ran out of time | Force can lose unsaved data, so it should not sit beside Stop. |
| Temporary instances | Refuse Stop and Restart, and allow Start | Stopping one deletes it, and this change does not delete. |
| Docker's instances | No actions | Docker keeps its own record of them. Use the `docker` command. |
| Frozen and Error | No actions, with the reason shown | A clean stop fails or may hang there. The `incus` command remains. |
| Apps already connected to workloads | Do not ask again | Their certificate already allows this, and every action asks. |

## Capabilities

### New Capabilities

- `macus-instance-actions` covers when each action is offered, its confirmation, the request, its result, and what happens when any of that goes wrong.

### Modified Capabilities

- `macus-instances`: the list still offers no changes, but its text points to the instance page.
- `macus-instance-detail`: an action may exist on the instance page only if its own capability defines it, as these three are.

## Impact

**The rule in Macus must change first.** Macus says that its app changes nothing. The matching change is `allow-app-instance-actions` in [`upmaru/macus`](https://github.com/upmaru/macus). It changes rules only, not the server. The [design](design.md#permission) explains why the server already accepts these requests.

The change touches `crates/macus`, `crates/observation`, `crates/workspace-ui` and `crates/design-review`. Linux gets none of it. It builds on [`add-macus-instance-detail`](../add-macus-instance-detail/proposal.md), whose code is merged and whose checks on a real Macus are still open.
