# Spec Delta

## Purpose

Give owners a consistent, accessible local workspace that identifies the selected machine and the freshness of its observations.

## ADDED Requirements

### Requirement: Independent local workspace

The client SHALL open under its product identity without contacting central Opsmaru or requiring an account. It SHALL show the selected installation, target when verified, health and freshness. It MUST NOT start, stop, enroll or configure the host.

#### Scenario: Local use without a network account

- **WHEN** an owner opens the client against a supported local service with central access disabled
- **THEN** the overview shows the verified target and service state without requesting sign-in or registering the machine

#### Scenario: No service installed

- **WHEN** the selected local service has never been configured
- **THEN** the workspace reports the missing setup without creating state, choosing another installation or inventing a running target

#### Scenario: Quit during work

- **WHEN** the owner quits while an independently submitted operation runs
- **THEN** the client releases observations and the service, operation and CLI remain available

### Requirement: Context isolation

The client SHALL bind displayed data to the verified installation, principal, target and current connection. It MUST discard superseded observations, clear protected content on access denial or identity change and never redirect work to another context.

#### Scenario: Switch away and return

- **WHEN** the owner selects A, then B, then A and a response from the first A connection arrives
- **THEN** the workspace ignores that response and retains only results from the current A connection

#### Scenario: Interrupted connection

- **WHEN** a connection fails while the last verified status is visible
- **THEN** the view marks that status stale until a fresh authenticated snapshot arrives and never switches hosts

#### Scenario: Authorization revoked

- **WHEN** the service denies a previously permitted observation
- **THEN** the client clears the affected protected view and reports denial without trying another credential or source

### Requirement: Accessible capability-based navigation

The workspace SHALL limit its controls to supported capabilities, allow keyboard navigation and expose control names, states and changes to platform assistive technology. Color alone MUST NOT communicate availability.

#### Scenario: Refresh during keyboard use

- **WHEN** data changes while the selected row remains present
- **THEN** focus stays with that row and a screen reader can identify the selection and current connection state

#### Scenario: History access changes during keyboard use

- **WHEN** Access history gains or loses access while focus is on a control that remains, such as the appearance selector
- **THEN** focus stays on that control

#### Scenario: Focused history is removed

- **WHEN** the filter or table has focus and Access history loses access
- **THEN** focus moves to the Access history sidebar page, or to Overview if the product no longer offers history
- **AND** if access returns while focus is still there, focus moves to the filter

#### Scenario: Unsupported capability

- **WHEN** a local service exposes status only
- **THEN** the workspace omits VM controls and offers no unsupported actions

### Requirement: Separate design review

Synthetic demonstrations SHALL run only in a clearly labeled review executable with no live service access. Production MUST exclude sample adapters and data.

#### Scenario: Offline comparison

- **WHEN** the same missing service is encountered in production and a review scenario illustrates a healthy machine
- **THEN** production still reports the missing service and the labeled review executable makes no live connection
