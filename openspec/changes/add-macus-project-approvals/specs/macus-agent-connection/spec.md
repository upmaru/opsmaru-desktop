# Spec Delta

## MODIFIED Requirements

### Requirement: Show and change the access of one agent

Ready SHALL have a switch **Allow changes** for each agent, off by default. Its text SHALL follow what Macus reports about how agents work:

- **Directly:** "This agent can create, change and stop your containers and virtual machines and run commands in them. Macus does not ask you before each step."
- **Through exOS:** "This agent can ask for projects and for containers in them. You approve each one. It can't change, stop or delete instances or run commands in them."

If the answer has no field for it, the first SHALL hold, because such a Macus has only the direct way. If the field says that it is not known, the access counts as one that cannot be read, and neither text SHALL be shown. Ready SHALL show the access that Macus reported for the agent's current token, and never one that was only asked for. Changing it SHALL replace the token of this agent and leave every other agent alone. Before an agent has a token, the switch SHALL only choose the access of the first one. The app MUST NOT ask for any other scope.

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

#### Scenario: Agents work through exOS

- **WHEN** Macus reports that agents work through exOS
- **THEN** Ready, the panel of an agent on Now and its panel on the map say that the owner approves each container, and none of them says that the agent can change or stop instances

#### Scenario: How agents work is not known

- **WHEN** the running Macus is older than the app, so the field is null
- **THEN** Ready says that this Macus is too old, as for any access that it can't read, and shows neither text and no command

#### Scenario: Macus goes back to the direct way

- **WHEN** Macus reports the direct way again after a rollback
- **THEN** the texts of the direct way return, and an agent that has to be connected again is shown without access

## ADDED Requirements

### Requirement: Allowing changes can need a confirmation

Giving an agent a token with changes allowed can need the confirmation of the owner, which Macus has macOS ask for. The app MUST NOT ask for Touch ID or the password itself. If Macus answers `not_confirmed`, Ready SHALL say that nothing was changed, except when the owner cancelled the question, SHALL show the access that Macus reports, and SHALL leave the clipboard as it was. For `not_set_up` it SHALL show the command that sets up the confirmation, for a terminal, and MUST NOT run it. Look-only access and removing access SHALL work without a confirmation.

#### Scenario: Confirmed

- **WHEN** the owner turns on **Allow changes** and confirms the question of macOS
- **THEN** the switch is on after Macus reported the new access

#### Scenario: Cancelled

- **WHEN** the owner turns on **Allow changes** and cancels the question
- **THEN** the switch is off, and the token from before still works

#### Scenario: Not confirmed on Copy

- **WHEN** the owner presses **Copy** for an agent with **Allow changes** on, and nobody confirms in time
- **THEN** no token is issued, and nothing is copied

#### Scenario: Not set up

- **WHEN** Macus reports `not_set_up`
- **THEN** Ready shows the command for a terminal with its own **Copy**, and the access stays as it was

### Requirement: First request on Ready

Ready SHALL name a first request that gives the agent a useful answer. If agents work directly, it SHALL be "List my Macus instances". If they work through exOS, it SHALL be "Ask Macus for a project for this repository", to say in the repository, for an agent with changes allowed. For an agent that can only look, Ready SHALL then say that it sees nothing until the owner gives it a project, and SHALL offer to open one.

#### Scenario: Agent that may ask

- **WHEN** Claude Code has changes allowed and works through exOS
- **THEN** Ready says to start it in the repository and to ask Macus for a project for it

#### Scenario: Agent that can only look

- **WHEN** an agent can only look, works through exOS and has no project
- **THEN** Ready says that it sees nothing yet and offers **Open a project…** with this agent chosen

#### Scenario: App that cannot answer yet

- **WHEN** agents work through exOS, and this app cannot answer requests or open projects
- **THEN** Ready says that the owner does this in a terminal, with the command, and offers no button for it

#### Scenario: Agent with a project

- **WHEN** an agent that can only look already has a project
- **THEN** Ready names the project, and the first request is about the instances in it

### Requirement: Access in projects

If agents work through exOS, the app SHALL take where an agent can look and ask only from what Macus reports as working in each project. A project that was only named, or a sign that exOS answers, MUST NOT count as access. If exOS does not answer, the app SHALL say that it cannot find out. An answer that contradicts itself SHALL be refused as a whole.

#### Scenario: Not confirmed yet

- **WHEN** a project was added for an agent and exOS has not confirmed it
- **THEN** the app says that it is not confirmed, and not that the agent can look there

#### Scenario: Agreement needed again

- **WHEN** Macus reports that the owner has to agree again before an agent can change something
- **THEN** the switch is off, and Ready says that the agent can only look until the owner allows changes again

#### Scenario: Earlier access has not ended

- **WHEN** Macus reports that exOS has not confirmed the end of an earlier access
- **THEN** Ready says so, and shows no project of the agent as confirmed

#### Scenario: exOS does not answer

- **WHEN** Macus reports that exOS does not answer
- **THEN** Ready says that Macus cannot find out now what the agent can do, and keeps the controls to remove its access
