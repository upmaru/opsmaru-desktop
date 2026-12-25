# Show the coding agents in a Macus instance

## Why

People run coding agents such as Claude Code, Codex and pi inside Macus instances. The instance page already lists their processes, but the owner has to look for them in the tree and select each one to see its folder. Several agents run through `node` or `python`, so the process name often does not say what they are.

## What Changes

- Add an **Agents** list to the page of an open instance, above its processes. It shows each known agent with its folder, age, CPU time, memory and number of processes below it.
- Recognize eight agents by the program or script they run: Claude Code, Codex, pi, Gemini CLI, OpenCode, Aider, Amp and Goose. The list is fixed.
- Selecting an agent selects its process in the tree, with its children below it and its details as today.
- Say that a listed agent's process exists, never that it is working or waiting.
- Show the folder of each agent without selecting it, with values that look like secrets hidden. Until now a folder shows only for the selected process.
- Name the agents that the app looks for when it finds none, and say nothing about agents when there is no reading.

Later: agents on the Instances list, a way to edit the list of agents, and more agents. The Instances list needs a [change in Macus](design.md#macus) first. Stopping an agent, reading its conversation and telling whether it waits for the owner are not planned.

## Capabilities

### New Capabilities

- `macus-instance-agents` covers how agents are recognized, what is shown for each, how the list follows the reading, and what the app may claim.

### Modified Capabilities

- `macus-instance-detail`: the working directory of a recognized agent is shown without selecting it. Command lines stay limited to the selected process.

## Impact

**Macus needs no change first.** The app already receives everything used here while an instance is open.

The change touches `crates/observation`, `crates/workspace-ui`, `crates/design-review` and the guides. `crates/macus` gets tests only. It adds no dependency, permission, subscription or stored file. Linux gets no Macus access. It builds on [`add-macus-instance-detail`](../add-macus-instance-detail/proposal.md), whose code is merged and whose packaged and real-Macus checks are still open.
