# Spec Delta

## Purpose

Give owners a consistent place to identify the selected installation, assess service health and reach supported local diagnostics.

## ADDED Requirements

### Requirement: Local workspace context

The workspace SHALL identify the product and selected page in the sidebar, place local connection status in its footer and show the local workspace, current page and target context in the header. The header MUST preserve access to the appearance selector and platform window controls.

#### Scenario: Navigate a verified installation

- **WHEN** the owner opens Connection from Overview
- **THEN** the sidebar selection and header page both change to Connection, and the same verified target and connection state remain visible

#### Scenario: Service unavailable

- **WHEN** no verified response exists because setup is missing, the service is offline, the adapter is unavailable or the version is incompatible
- **THEN** the sidebar identifies the specific condition and the header marks the target unverified
- **AND** Overview retains the selected installation, explains the condition and makes no claim about a healthy service or granted access

### Requirement: Overview hierarchy

Overview SHALL present a heading, an explanatory line and a connection badge above three readings for service health, connection and freshness. A Workspace section SHALL follow with installation, target and last verified scope. An Inspect section SHALL follow those facts.

#### Scenario: Current observation

- **WHEN** a verified reading arrives during an upgrade
- **THEN** Overview shows the reading alongside the upgrade phase and any reported restriction on instance access, even when health is Ready

#### Scenario: Interrupted observation

- **WHEN** connection to a verified installation is lost
- **THEN** the header identifies any retained target as last known, the sidebar and badge report the interruption, and Overview marks retained health as last known and freshness as stale
- **AND** the workspace announces the change once and restores current status only after a fresh authenticated reading

#### Scenario: Revocation or context switch

- **WHEN** runtime observation is denied or the selected identity changes
- **THEN** protected values from the old observation disappear from all visible and accessible surfaces before the next presentation
- **AND** a delayed reply from the old connection cannot restore those values

### Requirement: Inspect destinations

Inspect SHALL always provide a View connection link. It SHALL offer View history only when the product supports the history destination. Links MUST follow the same navigation, focus and authorization rules as their sidebar destinations. Simply showing a link MUST NOT initiate a history read or imply access to records.

#### Scenario: Open the supported history destination

- **WHEN** the owner activates View history by keyboard or pointer on Macus
- **THEN** Access history becomes selected and checks ownership before displaying requests, including when the gateway is offline
- **AND** pending, unsafe or denied access reveals no records

#### Scenario: Status-only product

- **WHEN** the product supports only status observation
- **THEN** Inspect offers View connection alone and activation opens Connection
- **AND** if a previously focused history link disappears, focus moves to a supported destination and the change is explained

### Requirement: Responsive and accessible presentation

The workspace SHALL preserve reading order and keyboard access in both appearances. The macOS sidebar material SHALL continue behind native window controls with the existing solid fallback. The content pane MUST remain opaque.

#### Scenario: Standard workspace

- **WHEN** both destinations are supported at 960 × 640 logical pixels
- **THEN** the readings share one row and the two Inspect cards appear side by side in Light and Dark

#### Scenario: Compact workspace with long names

- **WHEN** the window is resized to 800 × 540 logical pixels with long installation and target names
- **THEN** the Inspect cards stack vertically, all controls are reachable without horizontal scrolling or overlap and full names remain available by keyboard and to assistive technology
- **AND** switching appearance preserves focus and the selected destination
