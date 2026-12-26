# Spec Delta

## MODIFIED Requirements

### Requirement: Local workspace context

The workspace SHALL identify the selected page in the sidebar and place local status in its footer. On Omacus the sidebar SHALL also name the product, Now SHALL show the verified target with its content, and the header SHALL preserve access to the appearance selector and platform window controls. On Macus the title bar SHALL name the page, and Settings SHALL show the target.

#### Scenario: Open Settings from the sidebar

- **WHEN** the owner presses This Mac in the sidebar on Macus
- **THEN** Settings opens on This Mac with the same state and the verified target, and the page in the main window stays

#### Scenario: Service unavailable

- **WHEN** no verified response exists because setup is missing, the service is offline, the adapter is unavailable or the version is incompatible
- **THEN** the sidebar identifies the specific condition
- **AND** Now explains it, and Settings on Macus marks the target unverified
- **AND** no view claims a healthy service or granted access

## REMOVED Requirements

### Requirement: Overview hierarchy

**Reason**: The approved Macus design has no Overview, and Omacus has none already.

**Migration**: `macus-now` has the state and its explanation. `macus-settings` has health, connection, freshness, installation, target and scope, and the rules for upgrades, lost connections and revoked access.

### Requirement: Inspect destinations

**Reason**: The approved Macus design has no Overview, and Omacus has none already.

**Migration**: History is in the sidebar, and This Mac in the sidebar opens the status in Settings. Showing either still reads no history.

### Requirement: Responsive and accessible presentation

**Reason**: The approved Macus design has no Overview, and Omacus has none already.

**Migration**: `macus-app-frame` covers both window sizes, long names, focus and the sidebar material on Macus. `now-screen` covers Omacus.
