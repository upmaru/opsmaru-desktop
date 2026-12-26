# Spec Delta

## MODIFIED Requirements

### Requirement: Read-only workloads

The instance list MUST NOT offer to start, stop, restart, change or delete an instance. It SHALL say that an instance can be opened to start, stop or restart it, and that the `incus` command makes other changes. The Instances page MAY offer to create an instance as `macus-instance-creation` defines it, and MUST NOT create one in any other way.

#### Scenario: Stopped instance

- **WHEN** the owner selects a stopped instance in the list
- **THEN** the list offers to open it and offers no control to start it

#### Scenario: Create from the page

- **WHEN** the owner chooses **Create instance**
- **THEN** a form opens and nothing is sent that changes Macus
