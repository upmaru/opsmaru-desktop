# Spec Delta

## Purpose

Allow one owner-requested enrollment in an otherwise read-only workspace.

## MODIFIED Requirements

### Requirement: Independent local workspace

The client SHALL open under its product identity without contacting central Opsmaru or requiring an account. It SHALL show the selected installation, target when verified, health and freshness. It MUST NOT start, stop or configure the host. It MUST NOT enroll with it, except that the macOS Macus app may enroll its own certificate when the owner asks to connect to workloads.

#### Scenario: Local use without a network account

- **WHEN** an owner opens the client against a supported local service with central access disabled
- **THEN** the overview shows the verified target and service state without requesting sign-in or registering the machine

#### Scenario: No service installed

- **WHEN** the selected local service has never been configured
- **THEN** the workspace reports the missing setup without creating state, choosing another installation or inventing a running target

#### Scenario: Quit during work

- **WHEN** the owner quits while an independently submitted operation runs
- **THEN** the client releases observations and the service, operation and CLI remain available
