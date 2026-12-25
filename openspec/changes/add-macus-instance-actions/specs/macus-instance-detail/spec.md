# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Read-only instance view`
- TO: `### Requirement: Limits of the instance view`

## MODIFIED Requirements

### Requirement: Limits of the instance view

The view SHALL offer to start, stop and restart the instance only as `macus-instance-actions` allows. It MUST NOT offer to create, change, freeze, resume, snapshot or delete the instance, signal a process, open a terminal or run a command. It SHALL say that Macus runs a small script inside the instance while the view is open.

#### Scenario: Select a process

- **WHEN** the owner selects a process
- **THEN** its details are shown and no control to end it is offered

#### Scenario: Other changes

- **WHEN** the owner views any instance
- **THEN** the only controls that change it are those to start, stop or restart it
