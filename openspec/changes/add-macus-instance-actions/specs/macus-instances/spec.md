# Spec Delta

## MODIFIED Requirements

### Requirement: Read-only workloads

The instance list MUST NOT offer to start, stop, restart, create, change or delete an instance. It SHALL say that an instance can be opened to start, stop or restart it, and that the `incus` command makes other changes.

#### Scenario: Stopped instance

- **WHEN** the owner selects a stopped instance in the list
- **THEN** the list offers to open it and offers no control to start it
