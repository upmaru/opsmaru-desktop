# Spec Delta

## MODIFIED Requirements

### Requirement: Independent local workspace

The client SHALL open under its product identity without contacting central Opsmaru or requiring an account. It SHALL show the selected installation, target when verified, health and freshness. It MUST NOT start, stop or configure the host. It MUST NOT enroll with it, except that the macOS Macus app may enroll its own certificate when the owner asks to connect to workloads.

#### Scenario: Local use without a network account

- **WHEN** an owner opens the client against a supported local service with central access disabled
- **THEN** the app shows the verified target and service state, on Now for Omacus and on Now and in Settings for Macus, without requesting sign-in or registering the machine

#### Scenario: No service installed

- **WHEN** the selected local service has never been configured
- **THEN** the workspace reports the missing setup without creating state, choosing another installation or inventing a running target

#### Scenario: Quit during work

- **WHEN** the owner quits while an independently submitted operation runs
- **THEN** the client releases observations and the service, operation and CLI remain available

### Requirement: Accessible capability-based navigation

The workspace SHALL limit its controls to supported capabilities, allow keyboard navigation and expose control names, states and changes to platform assistive technology. Color alone MUST NOT communicate availability.

#### Scenario: Refresh during keyboard use

- **WHEN** data changes while the selected row remains present
- **THEN** focus stays with that row and a screen reader can identify the selection and current connection state

#### Scenario: History access changes during keyboard use

- **WHEN** Access history gains or loses access while focus is on a control that remains, such as Find or the appearance selector
- **THEN** focus stays on that control

#### Scenario: Focused history is removed

- **WHEN** the filter or table has focus and Access history loses access
- **THEN** focus moves to the history page in the sidebar, or to Now if the product no longer offers history
- **AND** if access returns while focus is still there, focus moves to the filter

#### Scenario: Unsupported capability

- **WHEN** a local service exposes status only
- **THEN** the workspace omits VM controls and offers no unsupported actions
