# Open a shell in a Macus instance

## Why

The app shows what runs inside an instance, but the owner still needs another terminal and the `incus` command to do anything there. Macus already planned a terminal for its app and accepts the connection it needs.

## What Changes

- Give the instance page two tabs, **Processes** and **Terminal**.
- Open a login shell when the owner chooses **Open shell**, as root or as another user they type. Nothing opens by itself.
- Draw a full terminal with colors, scrolling, selection, copy and paste, in both themes and at every window size.
- Keep one shell at a time. It ends when the owner leaves the instance. The app asks first if they have typed in it.
- Say why a shell cannot be opened or why it ended. Never open it again or send input again by itself.
- Treat everything a shell prints as untrusted. It cannot reach the clipboard, links or the window title.
- Keep what is typed and shown in memory only.

Several shells at once, tabs of shells, splitting, clickable links, search, mouse support inside programs, file transfer, the VM console and Omacus are left for later changes.

## Capabilities

### New Capabilities

- `macus-instance-terminal` covers opening and ending a shell, the terminal itself, its states, safety, privacy and keyboard use.

### Modified Capabilities

- `macus-instance-detail` says today that the instance view never opens a terminal. That rule becomes one about the process list.

## Impact

Behavior follows Macus [`add-native-app`](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/openspec/changes/add-native-app/design.md), decision 7 and task 6.4. The [design](design.md#compared-with-the-plan-in-macus) lists the small differences.

**Macus does not have to change before this works.** One change there should ship before the terminal does: the gateway ends every connection after one hour, so a longer shell is cut. The [design](design.md#macus) says exactly what to change.

The change adds a new crate, `crates/terminal`, and one third-party library, `alacritty_terminal`. It touches `crates/macus`, `crates/observation`, `crates/workspace-ui`, `crates/design-review` and the macOS part of `crates/desktop`. The Linux app gets none of it.

It builds on [`add-macus-instance-detail`](../add-macus-instance-detail/proposal.md), whose code is merged. Separate changes plan coding agents and start, stop and restart on the same page. The design says [where each fits](design.md#1-a-terminal-tab-on-the-instance-page).

## Owner's choices

Work starts after the owner has approved the plan and answered these.

| # | Question | Recommendation | Otherwise |
| --- | --- | --- | --- |
| 1 | What happens to a shell when you go to another page or instance? | **It ends, and the app asks first.** This is what Macus planned, and no shell is forgotten. | Up to four shells keep running and the Instances page lists them. Better for long jobs, but more to build and it changes the plan in Macus. |
| 2 | What happens when you close the window and Macus stays in the menu bar? | **The shell keeps running**, and the menu says that a shell is open. | It ends, after asking. |
| 3 | Macus ends every shell after one hour. Should that change? | **Yes, to 24 hours, before the terminal ships.** It is a small change in Macus. | Ship with one hour. The app says why the shell ended. |
| 4 | May the app use the library `alacritty_terminal`? | **Yes.** It is the terminal engine of the Alacritty app, free to use under Apache 2.0. | Write our own engine. That takes far longer and would have more faults. |
