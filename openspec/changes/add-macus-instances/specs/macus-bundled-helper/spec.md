# Spec Delta

## Purpose

Allow the app to request its own enrollment token for the state it observes.

## MODIFIED Requirements

### Requirement: Restrict the helper to the enclosing application

The macOS desktop SHALL execute only its own `Contents/Helpers/macus` for an explicit, supported request. It MUST NOT accept an alternate executable, arbitrary command or shell expression. Every request SHALL target the default state, except that issuing and revoking the app's own enrollment token SHALL target the state the app is observing. Observation, Linux and design review MUST NOT initiate helper operations.

#### Scenario: Another installation is first on PATH

- **WHEN** a valid bundle requests a default-state operation with another copy of Macus on PATH and environment variables selecting a different state
- **THEN** only the enclosing helper receives the fixed arguments and the request targets the default state

#### Scenario: A different state is selected

- **WHEN** setup, removal, recovery or inspection is requested while the app is observing a non-default state
- **THEN** the adapter rejects the request without launching a child or changing the default runtime

#### Scenario: Enrollment token for the observed state

- **WHEN** the owner connects to workloads while the app is observing a non-default state
- **THEN** the token is issued by that state's server, and the default state is neither read nor changed

#### Scenario: A helper cannot be trusted

- **WHEN** the executable is outside the expected layout, missing, non-executable, redirected by a link or replaced during validation
- **THEN** the adapter refuses before foreign code runs, makes no fallback attempt and keeps observation available

#### Scenario: Opening the app

- **WHEN** a window opens or an observation reconnects
- **THEN** no helper runs and no runtime action is inferred
