# Spec Delta

## MODIFIED Requirements

### Requirement: Limits of the instance view

The summary and the process list MUST NOT offer to signal a process or run a command. Reading an instance MUST NOT change it. The view MUST NOT change, start, stop or delete an instance or run anything in it by itself. An action in it SHALL exist only if another capability defines it and SHALL happen only when the owner chooses it. `macus-instance-actions` defines start, stop and restart. `macus-instance-terminal` defines opening a shell. The view SHALL say that Macus runs a small script inside the instance while the view is open.

#### Scenario: Select a process

- **WHEN** the owner selects a process
- **THEN** its details are shown and no control to end it is offered

#### Scenario: Other changes

- **WHEN** the owner views any instance
- **THEN** no control to create, change, freeze, resume, snapshot or delete it is offered

#### Scenario: Open an instance

- **WHEN** the owner opens an instance and does nothing else
- **THEN** its processes are shown, no request to change it is sent and no shell is opened
