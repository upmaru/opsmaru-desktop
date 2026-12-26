# Spec Delta

## MODIFIED Requirements

### Requirement: Enrollment only on request

The app SHALL enroll its certificate only after the owner chooses **Connect to workloads**, and only with the selected installation. Opening the app, opening a page, reconnecting and losing trust MUST NOT create an identity, run the helper for enrollment or send an enrollment request. The automatic read of agent access in `macus-agent-connection` is a separate request and enrolls nothing.

#### Scenario: Before the click

- **WHEN** the owner opens the app for the first time after setup
- **THEN** Now offers **Connect to workloads**, and no identity, token or trust entry exists

#### Scenario: Already trusted

- **WHEN** the owner connects while the installation already trusts this certificate
- **THEN** the app becomes connected and trust still holds one entry for it

### Requirement: Removed access

The app SHALL let the server decide whether it is trusted. When its certificate is removed it SHALL clear instance data, say that it is no longer trusted and wait for the owner. Observation that the owner-local credential allows SHALL continue.

#### Scenario: Removed while open

- **WHEN** the owner removes the app's certificate while the window is visible
- **THEN** instances and projects disappear from every page, the app shows Now, which offers **Connect to workloads**, and the app does not enroll by itself
- **AND** the status of Macus becomes current again

#### Scenario: Both credentials removed

- **WHEN** the reconnect after a removal is refused
- **THEN** the app reports that access was denied and stops until its input changes
