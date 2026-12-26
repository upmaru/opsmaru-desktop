# Connect the app and an agent to Macus

## Why

The first run of the Macus app has four steps: Welcome, Set up, Connect and Ready. [`add-macus-first-run`](../add-macus-first-run/proposal.md) builds the first two and ends at the app's existing pages. An owner who wants an agent to work with Macus still has to find `macus mcp client add` in the documentation, and needs `macus` on the PATH, which an owner who installed only the app does not have.

The Macus plan [`add-first-run-onboarding`](https://github.com/upmaru/macus/tree/952cd0a/openspec/changes/add-first-run-onboarding) describes the last two steps. The owner approved it, and decided on 26 December 2026 what a connected agent may do: look only, with a switch that allows changes for one agent. This change builds its task 4.4 here.

## What Changes

- After setup, show **Connect**. It connects the app to workloads with the existing enrollment. **Continue** needs that connection. An installation that Homebrew or another copy set up comes here too.
- Then show **Ready**, with a tab for Claude Code, Codex and other MCP clients. Each has the one command to paste, **Copy**, the switch **Allow changes** and a first request to try.
- **Copy** gives the agent a token only when it has none that works. The secret never reaches the clipboard, the screen or a log, because the command names the token's file.
- The switch is off by default. It shows the access that Macus reports for this agent. Changing it replaces the token of this agent only.
- **Remove Access** ends the access of one agent.
- Open Ready again with **Connect an Agent…** in the Help menu. The app gets a menu bar for it.

The app never changes the settings of Claude Code, Codex or another program, and never runs them.

Not part of this change:

- **The link to the command line tool** (`add-app-distribution` 4.5 in Macus). It is not built, so the commands name the full path of the `macus` inside the app.
- **Clients that connect to an address** instead of starting a command. The Macus plan has an **Issue Token…** sheet for them, which shows a secret once. Here no secret is shown. Such a client can be set up as [Macus describes](https://github.com/upmaru/macus/blob/952cd0a/docs/mcp.md#with-the-address).
- Other scopes, another expiry than 90 days, and names chosen by the owner.

## Capabilities

### New Capabilities

- `macus-agent-connection` covers the Connect and Ready steps, the access of an agent, the command to paste and opening Ready again.

### Modified Capabilities

- `macus-bundled-helper`: new requests that add, list and remove the access of an agent, for the state that the app observes.

## Impact

The contract is Macus's: `macus mcp client add|list|remove` and the bridge `macus mcp`, merged in Macus [`952cd0a`](https://github.com/upmaru/macus/tree/952cd0a). An older helper or server gets an explanation and nothing is changed.

The change touches `crates/observation` for plain types, `crates/macus-helper` for the requests, `crates/workspace-ui` for the screens, `crates/design-review` and the macOS part of `crates/desktop`. Linux gets none of it. No crate is downloaded.

It builds on [`add-macus-first-run`](../add-macus-first-run/proposal.md) and on the enrollment of [`add-macus-instances`](../add-macus-instances/proposal.md). The requests need neither.
