# Spec Delta

## Purpose

Take the owner from a running Macus to an agent that can use it, with one command to paste and no doubt about what the agent may do.

## ADDED Requirements

### Requirement: Connect the app before going on

After setup, and for an installation that Homebrew or another copy set up, the first run SHALL show Connect. It SHALL offer the existing enrollment, explain what it allows, and enable **Continue** only when the gateway accepted this app and sent its instances. It MUST NOT enroll the app without a press. The owner SHALL be able to leave without connecting.

#### Scenario: Not connected

- **WHEN** Connect opens and the app is not trusted with workloads
- **THEN** **Connect to workloads** is offered and **Continue** is disabled

#### Scenario: Connected

- **WHEN** the list of instances arrives
- **THEN** **Continue** is enabled and opens Ready

#### Scenario: Already connected

- **WHEN** a Homebrew installation already trusts this app
- **THEN** **Continue** is enabled without another enrollment

#### Scenario: Cannot connect

- **WHEN** the enrollment fails
- **THEN** the page gives the reason, **Continue** stays disabled and **Not Now** opens Overview

### Requirement: One command for each agent

Ready SHALL have a tab for Claude Code, Codex and other MCP clients, each with one command that connects the agent through the bridge. The command SHALL name the full path of the `macus` inside the app and the agent's token file, quoted for a shell. The app MUST NOT put a secret on the clipboard, on the screen or in a log, MUST NOT write another program's settings and MUST NOT run an agent. When the app is not in an Applications folder, it SHALL explain that and give no command.

#### Scenario: Copy for Claude Code

- **WHEN** the owner presses **Copy** on the tab of Claude Code
- **THEN** the clipboard holds `claude mcp add --scope user macus -- <path of macus in the app> mcp --token-file <path of the token file>` and no secret

#### Scenario: Path with a space

- **WHEN** a path has a space or a quote
- **THEN** a shell reads it from the command as one word

#### Scenario: App in Downloads

- **WHEN** the owner opens Ready in a copy outside the Applications folders
- **THEN** the page asks the owner to move the app and offers no command

#### Scenario: Oldest versions

- **WHEN** the owner looks at the tab of Claude Code or Codex
- **THEN** it names the oldest version that should connect, and does not claim that it was tried

### Requirement: Issue a token only when there is none

**Copy** SHALL ask Macus for the agent's access first. Only when the agent has no token that works in its file SHALL it issue one, once, with the access shown. It SHALL copy the command only after Macus reported the token.

#### Scenario: First copy

- **WHEN** the agent has no access and the owner presses **Copy** twice
- **THEN** one token is issued and the command is copied

#### Scenario: Copy again

- **WHEN** the agent has access and the owner presses **Copy**
- **THEN** the command is copied and no token is issued

#### Scenario: Token expired or revoked

- **WHEN** no token of the agent works any more
- **THEN** the page says that access has ended, and **Copy** issues a new token that can only look unless the owner allows changes again

#### Scenario: Issuing fails

- **WHEN** Macus cannot issue the token
- **THEN** the clipboard is not changed, and the page gives the reason and the access that Macus reports now

### Requirement: Show and change the access of one agent

Ready SHALL have a switch **Allow changes** for each agent, off by default, with the text: "This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step." It SHALL show the access that Macus reported for the agent's current token, and never one that was only asked for. Changing it SHALL replace the token of this agent and leave every other agent alone. Before an agent has a token, the switch SHALL only choose the access of the first one. The app MUST NOT ask for any other scope.

#### Scenario: Allow changes

- **WHEN** Claude Code has look-only access and the owner turns on its switch
- **THEN** a new token is issued for Claude Code, the switch is on after Macus reported that access, the command stays the same and the switch of Codex stays off

#### Scenario: Change fails

- **WHEN** Macus does not replace the token
- **THEN** the switch shows the access that Macus reports now, and the page gives the reason

#### Scenario: Both tokens work

- **WHEN** Macus issued the new token but could not revoke the earlier one
- **THEN** the page says that an earlier token still works and what it allows, and **Try Again** replaces both

#### Scenario: A token that works outside the file

- **WHEN** the agent's file holds no token that works, but Macus lists another one that does
- **THEN** the page says that the agent cannot connect and that an earlier token still works, with what it allows, and offers **Remove Access**
- **AND** **Copy** issues a new token, after which the earlier one no longer works

#### Scenario: Access unknown

- **WHEN** the access cannot be read, because Macus is not running or is too old
- **THEN** the page gives the reason, shows neither access nor command and offers **Try Again**

#### Scenario: Changed in a terminal

- **WHEN** the owner changed the agent's access with `macus` while Ready was open and then presses **Copy**
- **THEN** no token is issued, and the page shows the access that the agent has

### Requirement: Remove the access of an agent

While any token of an agent works, Ready SHALL offer **Remove Access**, which revokes all of them. It SHALL say that the agent has no access only after Macus reported it.

#### Scenario: Remove

- **WHEN** the owner removes the access of Codex
- **THEN** the page says that Codex has no access, and Claude Code keeps its own

#### Scenario: Removed elsewhere

- **WHEN** the agent was already removed in a terminal
- **THEN** the page shows that it has no access

### Requirement: Ask Macus only on request

The app SHALL run its helper for Ready only when the owner opens Ready or presses a control there, one request at a time. Opening the app, showing its window and an open Ready page MUST NOT run it. Leaving Ready MUST NOT stop a request that was sent, and its answer MUST NOT change the clipboard.

#### Scenario: Launch

- **WHEN** the owner opens the app on a Mac that is set up
- **THEN** no helper runs

#### Scenario: Leave while a token is issued

- **WHEN** the owner leaves Ready before Macus answers
- **THEN** the request finishes, the clipboard is not changed, and Ready shows the new access when it is opened again

### Requirement: Open Ready again

The app SHALL offer **Connect an Agent…** in its Help menu, which opens Ready with the current access. Leaving it SHALL return to the page that was open, and a shell in an instance SHALL stay open. Nothing typed or pasted on Ready SHALL reach that shell. Quitting SHALL ask about the shell as it does on the instance page. Ready MUST NOT start, repeat or change a setup, and the menu item SHALL be disabled while the setup flow shows.

#### Scenario: From an instance

- **WHEN** the owner opens Ready while a shell is open and then presses **Done**
- **THEN** the instance is shown again with the same shell, the output that arrived meanwhile, and the focus in the terminal

#### Scenario: Keys on Ready

- **WHEN** the owner types, pastes or presses Control-C on Ready
- **THEN** the shell receives nothing

#### Scenario: Quit from Ready

- **WHEN** the owner quits from Ready and has used the shell
- **THEN** the app asks about the shell over Ready, and **Keep shell** returns to Ready with the shell open

#### Scenario: The instance goes meanwhile

- **WHEN** the shell ends, the instance is removed or the app loses its access while Ready shows
- **THEN** Ready stays, and **Done** leads to a page that says what happened and has the focus

### Requirement: Keyboard and assistive technology

Every control of Connect and Ready SHALL be usable with the keyboard and have a name, a role and, for the tabs and the switch, a state. When a step opens, focus SHALL be on its title. When a control with focus goes away, focus SHALL move to one that is there. A control that gets focus from the keyboard SHALL be in view. The result of each press SHALL be announced once.

#### Scenario: Screen reader

- **WHEN** the owner turns on the switch
- **THEN** the switch is announced with its name, and the new access is announced after Macus reported it

#### Scenario: The button goes away

- **WHEN** the owner presses **Remove Access** with the keyboard
- **THEN** focus moves to **Copy**
