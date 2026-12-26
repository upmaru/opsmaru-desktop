# Design

## Context

The Macus plan settles what Connect and Ready are for (its decisions 6 and 9), which access an agent can get (8) and when the app may run its bundled `macus` (10). This design covers how this repository carries it out. It was written against Macus [`952cd0a`](https://github.com/upmaru/macus/tree/952cd0a), whose source and tests were read for the facts below.

**Nothing here has been run against a real Macus, Claude Code or Codex.** Tests use synthetic replies, temporary folders and a small program in place of the helper.

### What `macus mcp client` does

| Command | Reply with `--json` |
| --- | --- |
| `add NAME [--allow-changes]` | `client` with `name`, `allow_changes`, `scopes`, `token_id`, `token_state`, `created_at`, `expires_at`, `last_used_at`, `token_file`, `command` and `bridge`, and beside it `replaced` |
| `list` | `clients`, each with the same fields except `command` and `bridge`, and with `in_token_file` |
| `remove NAME` | `removed` with the name |

- No reply has a secret. The secret is only in `STATE/clients/NAME.token`, mode `0600`.
- `add` always issues a new token with the access named this time. It puts the token in the file and then revokes the earlier one. If the last step fails, `add` fails, both tokens work and `list` shows both. The next `add` or `remove` of that name revokes them.
- `list` has only clients that were not removed. A token that expired or was revoked by its ID is still listed. Its `token_state` can be `active` for some time after `expires_at`.
- The server must be running. Without it every command fails with `unavailable`.
- A server from before this feature answers `not_found` to `add` and `list`. A helper from before it answers `invalid_request` with exit status 2.
- Each request to the server can take 30 seconds and the lock 5 seconds, so `add` can take 65 seconds. `--timeout` is not accepted.

### What Macus does not offer

None of these stops this change. The last column says how the app gets by.

| Missing in Macus | Here |
| --- | --- |
| `add` fails with the same codes before and after the new token is in the file. Only the message differs. | The app never reads the message. After any failure it asks for the list. |
| The replies of `list` and `remove` do not name the state directory. | The state is an argument, and the reply of `add` names the token file. |
| `not_found` does not say whether the server is too old or, for `remove`, whether the name is unknown. | `add` and `list` have only the first meaning. After `remove` the app asks for the list. |
| `add` cannot be told to do nothing when the client has a token. | The app asks for the list first. If another program adds the client in between, the file still holds the newest token. |
| `command` names `macus` and not the program that ran. | The app writes its own command. |

## Goals / Non-Goals

The owner gets from a running Macus to a connected agent with one paste, knows what that agent may do, and can take it back. The app shows only access that Macus reported.

The app does not check whether the agent connected. It does not install, start or configure an agent.

## Decisions

### 1. Where each part lives

| Part | Place |
| --- | --- |
| An agent, its access and what is known of its tokens, as plain types | `crates/observation` |
| The three requests, decoding, and the command for the owner | `crates/macus-helper`, macOS only, in files of their own |
| Both screens, their order of requests and wording | `crates/workspace-ui`, from supplied data and functions |
| Joining the two, and the menu bar | the macOS part of `crates/desktop` |
| Invented examples of each screen | `crates/design-review` |

The shared views know no command or path except as text to show. `scripts/check-isolation.py` verifies that the Linux app and design review contain no part of the requests.

### 2. The requests

There are exactly three agents, with fixed names: `claude`, `codex` and `other`. No request takes a name, scope, expiry or path as text from a caller.

| Request | Arguments | Deadline |
| --- | --- | --- |
| List | `--state-dir STATE mcp client list --json` | 40 s |
| Add | `--state-dir STATE mcp client add NAME [--allow-changes] --json` | 75 s |
| Remove | `--state-dir STATE mcp client remove NAME --json` | 45 s |

The deadlines leave room for Macus's own limits, because stopping `add` halfway can leave two tokens that work.

Like the enrollment token, these requests accept the state that the app observes and run beside other work. They use the same verified executable, environment and limits.

**Replies.** Any reply that does not fit is refused as a whole:

- `add` must name this agent, this state's token file, the bridge command that decision 5 expects, a token that works, and exactly the scopes of the access asked for. `allow_changes` must agree with the scopes.
- An entry of `list` for one of the three agents must have exactly the scopes of one of the two accesses and name this state's token file. Entries with other names are ignored. They belong to the owner's own use of `macus`.
- `remove` must name this agent.

The token ID is checked and dropped. No text of a reply is shown, logged, copied or run.

### 3. When a request runs

Each needs an action of the owner: opening Ready with **Continue** or from the menu, **Copy**, the switch, **Remove Access** or **Try Again**. Nothing runs at launch, when the window comes back, or by itself while Ready is open.

One request runs at a time. Meanwhile a second press does nothing, on every tab. If the owner leaves Ready, a request that was sent ends on its own, because stopping it halfway can leave two tokens. Its late answer changes neither the page nor the clipboard.

### 4. What is known of an agent

From the list and the time:

| Entries for the agent | Shown as |
| --- | --- |
| None | No access yet |
| One that works, and the file holds it | Has access: look only or changes allowed, and until when |
| The file holds one that works, and another works too | As above, with a warning that an earlier token still works and what it allows, and **Try Again** |
| At least one works, and the file holds none of them | The agent cannot connect, with a warning that an earlier token still works and what it allows |
| None works | Access has ended |

A token works if its state is `active` and it has not expired. A token that works is never left out, because someone could still use a copy of it. If more than one such token is left, the warning names the wider access.

**The switch** shows the access of the token in the file. Without such a token it shows the owner's choice for the next one, off at first, and changing it runs nothing. With one, changing it asks Macus for a new token and shows the new access only after Macus reported it. After access has ended, the switch is off again, so a renewal never keeps the wider access unnoticed.

**Copy** first asks for the list. If the file holds a token that works, it copies the command and changes nothing, even if that access is not the one on the page. The page then shows the access that the agent has, and says so. Otherwise it adds the agent with the access on the page, which also revokes any earlier token, and copies the command after Macus reported the new one.

**Try Again** after an unfinished replacement adds the agent once more with the access of the token in the file.

**Remove Access** needs no confirmation: Copy gives access again, and an agent that is set up then works as before. The button is there as long as any token of the agent works, also if its file does not hold it.

After a failed Add or Remove the app asks for the list and shows what holds now, with the reason. If the list fails too, the page shows neither access nor command until **Try Again** succeeds.

### 5. The command

| Tab | Command |
| --- | --- |
| Claude Code | `claude mcp add --scope user macus -- HELPER mcp --token-file FILE` |
| Codex | `codex mcp add macus -- HELPER mcp --token-file FILE` |
| Other MCP client | `HELPER mcp --token-file FILE` |

`HELPER` is the full path of the `macus` inside this app, because the link to the command line tool does not exist. `FILE` is the agent's token file in the observed state. For a state other than the default, `--state-dir STATE` follows `mcp`, as in Macus. `--scope user` makes Claude Code use Macus in every folder.

The app writes the command itself. A word with anything but letters, digits and `/ . _ : -` is put in single quotes. A path with control or invisible characters gives no command.

The agent keeps this path. So Ready gives a command only when the app is in an Applications folder, and otherwise shows the existing request to move it. If the owner moves the app later, the command has to be run again.

### 6. Connect

Connect shows what the app may do with the connection, in the words of the Instances page, and **Connect to workloads**. It uses the same enrollment, states and explanations as that page. While Connect is open, the app observes what that page observes.

**Continue** is enabled when Macus sent the list of instances, or sent one before. That answer alone shows that the app is trusted. A copy that is already connected finds it enabled at once.

**Not Now** ends the flow at Overview, because an enrollment can fail for a reason that the owner cannot fix here, such as an old helper. Connect does not come back by itself. Instances has the same button.

Every **Continue** of the setup flow leads here: after setup, after a failed setup with a published endpoint, and for an installation of Homebrew or another copy.

### 7. Ready

| Part | Text |
| --- | --- |
| Tabs | Claude Code, Codex, Other MCP client |
| Switch | **Allow changes.** This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step. |
| Switch off | While this is off, the agent can look at everything and change nothing. That includes the settings of your instances, with any password stored there. |
| First request | List my Macus instances |
| Claude Code | For Claude Code 2.1.292 or later. An older version may not connect. |
| Codex | For Codex 0.173.0 or later. An older version does not connect with its default settings. |
| Other MCP client | For a client that starts MCP servers as commands and uses MCP version 2026-07-28. All clients with this command share one access. |

The versions come from Macus's documentation, which took them from Claude Code's changelog and Codex's source. Neither was tried, and the guide says so.

At the end of the first run **Open Macus** opens Overview. From the menu the button is **Done**, and it returns to the page that was open. A shell in an instance stays open meanwhile.

The page below goes on as if it were still shown, with two differences. Nothing there can take the focus or a key, and what would have moved the focus decides where it goes after **Done**. Quitting or closing the window asks about a used shell as usual, over Ready. If the shell, the instance or the access goes meanwhile, Ready stays, and the page after **Done** says what happened.

### 8. The menu bar

The app has no menu bar of its own today. It gets two menus: **Macus** with Quit Macus, because macOS uses the first menu for the app, and **Help** with **Connect an Agent…**. Quit does what the menu item in the status bar does, with its question about an open shell. **Connect an Agent…** is disabled while the setup flow or Ready shows and while a question is open.

### 9. Accessibility

The page's title has the focus when a step opens. The tabs, the switch and the buttons have names and roles, and the switch has its state. The explanation is part of the switch's name, because Kit's switch has no description. After Remove Access the button is gone, so the focus goes to Copy.

The page scrolls to a control that gets the focus from the keyboard. A message can push the pressed control out of a small window, so the page then scrolls to it too.

One live region says that a request started and what came of it: copied, the new access, removed, or the reason for a failure. It says nothing that the owner did not ask for.

## Risks

- **A wrong idea of the access.** The page can be out of date if the owner uses `macus mcp client` in a terminal while Ready is open. Copy asks again, and every other press shows what Macus answers.
- **The command names the app's path.** Moving or deleting the app breaks the agent's connection. The guide says so.
- **An agent does not connect.** The app cannot see that. Ready names the versions, and the bridge answers with its own explanation.
- **The syntax of `claude mcp add` or `codex mcp add` changes.** Macus checks its own commands. The two texts here are the same, and a test compares them with examples from Macus.

## Migration

None.
