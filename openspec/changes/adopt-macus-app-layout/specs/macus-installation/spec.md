# Spec Delta

## MODIFIED Requirements

### Requirement: Explain location eligibility

The Macus desktop SHALL consider only a verified application in `/Applications` or the account's `~/Applications` on a writable volume eligible for runtime actions. It MUST exclude translocated copies and disk images. A refused or unverifiable location SHALL explain the refusal and how to move or reopen the app. Now SHALL show a refused location, and Settings SHALL show every result. Observation SHALL remain available.

#### Scenario: Installed copy

- **WHEN** the owner opens a verified application in either supported folder on a writable volume
- **THEN** the location check passes without inferring registration or offering a mutation

#### Scenario: Temporary or uncertain location

- **WHEN** the owner opens the app from Downloads, a disk image, a translocated path or a read-only volume, or location checks fail
- **THEN** the window explains the location problem and offers no runtime action, even before a gateway connects

### Requirement: Check registration on demand

The Macus desktop SHALL inspect only the default state using its own bundled helper after the owner explicitly requests a check in Settings. Opening Settings MUST NOT request one. It MUST NOT start the helper for this check during launch, observation or reconnection. The automatic read of agent access in `macus-agent-connection` is a separate request and inspects no registration. It SHALL leave service management to Macus and MUST NOT change state or call another installation. It SHALL show no runtime action for another installation, a missing bundle or an unknown result.

#### Scenario: Default state

- **WHEN** the check finds no registration or finds this copy registered
- **THEN** it distinguishes these outcomes without claiming that a runtime is running or that changes are authorized

#### Scenario: Other installation

- **WHEN** Homebrew or another existing copy owns the registration
- **THEN** the window identifies the owning installation, directs the owner there to remove its services and stays in client-only mode

#### Scenario: Moved application

- **WHEN** a verified registration names a missing application helper
- **THEN** the window distinguishes the missing copy from a live owner without attempting recovery

#### Scenario: Cannot establish ownership

- **WHEN** the selection is non-default, a check fails or the helper gives inconsistent, unsafe or incompatible output
- **THEN** the window shows that ownership cannot be established and retains no prior eligibility

#### Scenario: Context changed

- **WHEN** an old check finishes after cancellation or a change of target
- **THEN** its result cannot change the new view or enable actions

#### Scenario: Settings closed during a check

- **WHEN** the owner closes Settings while a check runs and opens it again
- **THEN** it shows the check or its result, and starts no second one

#### Scenario: Other builds

- **WHEN** the Linux client or offline design review opens
- **THEN** no Macus installation probe or service inspection runs
