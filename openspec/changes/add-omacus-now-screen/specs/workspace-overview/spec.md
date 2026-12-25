# Spec Delta

## MODIFIED Requirements

### Requirement: Local workspace context

The workspace SHALL identify the product and selected page in the sidebar and place local status in its footer. On Macus, the header SHALL show the local workspace, current page and target context. On Omacus, Now SHALL show the verified target with its content. The header MUST preserve access to the appearance selector and platform window controls. The requirements for Overview and its Inspect section SHALL apply to Macus only.

#### Scenario: Navigate a verified installation

- **WHEN** the owner opens Connection from Overview on Macus
- **THEN** the sidebar selection and header page both change to Connection, and the same verified target and connection state remain visible

#### Scenario: Service unavailable

- **WHEN** no verified response exists because setup is missing, the service is offline, the adapter is unavailable or the version is incompatible
- **THEN** the sidebar identifies the specific condition
- **AND** Overview on Macus marks the target unverified and explains the condition, while Now on Omacus explains it and shows no target
- **AND** neither claims a healthy service or granted access
