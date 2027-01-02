# Spec Delta

## ADDED Requirements

### Requirement: Connecting can need a confirmation

Once the owner has set up the confirmation, Macus has macOS ask before it issues the enrollment token of this app. After **Connect to workloads** the app SHALL wait long enough for the answer of the owner and MUST NOT ask for Touch ID or the password itself. If Macus answers `not_confirmed`, the app SHALL send no enrollment, SHALL say that nothing was changed, except when the owner cancelled the question, and SHALL try again only after a new press. For `not_set_up` it SHALL show the command that sets up the confirmation, for a terminal, and MUST NOT run it.

#### Scenario: Confirmed

- **WHEN** the owner chooses **Connect to workloads** and confirms the question of macOS after a minute
- **THEN** the app gets its token and enrolls once

#### Scenario: Cancelled

- **WHEN** the owner cancels the question of macOS
- **THEN** there is no token and no trust entry, and **Connect to workloads** can be pressed again

#### Scenario: Not set up

- **WHEN** Macus reports `not_set_up`
- **THEN** the page shows the command for a terminal, the app does not run it, and runtime status and access history keep working

#### Scenario: Before the setup

- **WHEN** the owner has never set up the confirmation, and Macus issues the token without a question
- **THEN** the app connects as before
