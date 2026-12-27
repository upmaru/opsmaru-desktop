# Spec Delta

## Purpose

Hold the choices and the details of this Mac outside the daily pages.

## ADDED Requirements

### Requirement: Settings window

Macus SHALL show Settings in a window of its own with the tabs General, Agents and This Mac. There SHALL be at most one. Opening it again SHALL bring it forward on the requested tab. It MUST NOT show a tab or a control for something the app cannot do. Closing it SHALL leave the main window as it is.

#### Scenario: Command-comma

- **WHEN** the owner presses Command-comma twice
- **THEN** one Settings window is open and in front, and the page and shell in the main window are unchanged

#### Scenario: Main window closed

- **WHEN** the owner closes the main window and the app has no menu bar item
- **THEN** the app asks about a used shell as before, and otherwise closes Settings and quits

#### Scenario: Hidden app

- **WHEN** the owner closes the main window while the menu bar item exists
- **THEN** both windows hide, and showing the app again brings the main window back

### Requirement: Appearance in Settings

General SHALL offer System, Light and Dark. A choice SHALL change both windows at once and keep their pages, focus and reading. It SHALL say that the choice ends when the app quits.

#### Scenario: Choose Dark

- **WHEN** the owner chooses Dark while a shell runs in the main window
- **THEN** both windows turn dark, and the shell and its text stay

### Requirement: Status and facts of this Mac

This Mac SHALL show the state with its explanation, the health of the service, the connection, the freshness, the installation, the target, the last verified scope and any upgrade phase. After a lost connection, health and target SHALL be marked as last known and freshness as stale. Only a new verified response SHALL make them current. When access is denied or the installation changes, the protected values SHALL disappear at once.

#### Scenario: Interrupted

- **WHEN** a verified installation loses its connection
- **THEN** target and health stay, marked as last known, with the reason

#### Scenario: Nothing verified

- **WHEN** Macus never answered
- **THEN** the target is unverified, health is unknown, scope is unavailable, and the installation is still named

#### Scenario: Long target

- **WHEN** a target has 128 characters in the smallest Settings window
- **THEN** it wraps and can be read in full

### Requirement: Access to workloads in Settings

This Mac SHALL say whether the app is connected to workloads. It SHALL offer **Connect to workloads** when that can be done, with what it allows and how to undo it, and every reason for a failed attempt.

#### Scenario: Connect in Settings

- **WHEN** the owner presses **Connect to workloads** in Settings
- **THEN** one attempt starts, and Now and Settings show the same progress and result

### Requirement: Agents in Settings

Agents SHALL list Claude Code, Codex and Other MCP client with the access that Macus reported last and when it ends, or say that it is not known. **Manage…** SHALL open Ready for that agent in the main window. For an agent without access the same button SHALL say **Connect…**. Settings MUST NOT change access itself. Opening Settings MUST NOT run the helper.

#### Scenario: Manage an agent

- **WHEN** the owner presses **Manage…** for Codex
- **THEN** the main window comes forward with Ready for Codex, and **Done** returns to its page

#### Scenario: Agent without access

- **WHEN** Macus reported that Codex has no access, or that its access has ended
- **THEN** its button says **Connect…** and opens Ready for Codex

#### Scenario: Setup is open

- **WHEN** setup takes the main window
- **THEN** Settings cannot be opened
