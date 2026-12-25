# Spec Delta

## MODIFIED Requirements

### Requirement: Trustworthy status presentation

Overview and Connection on Macus, and Now on Omacus, SHALL distinguish the health of the service from the state of the connection and show whether the status is current, with visible text and accessible state changes. The workspace MUST show only supported actions and identify the selected installation independently of any verified target.

#### Scenario: Interrupted service

- **WHEN** a previously ready service loses its connection
- **THEN** these views mark retained health as last known, explain the interruption and announce the change
- **AND** only a fresh authenticated snapshot restores current status

#### Scenario: No verified response

- **WHEN** setup is missing, the service starts offline, the adapter is unavailable or the protocol is incompatible
- **THEN** the view identifies the specific condition and shows no invented target or healthy reading

#### Scenario: Status-only product

- **WHEN** the product supports only status observation
- **THEN** its status view is available without history shortcuts, VM controls or implied access to other capabilities
