# Spec Delta

## Purpose

Let the Macus desktop invoke only its own bundled helper and report reliable, bounded results without taking ownership of the runtime.

## ADDED Requirements

### Requirement: Restrict the helper to the enclosing application

The macOS desktop SHALL execute only its own `Contents/Helpers/macus` for an explicit, supported request. It MUST NOT accept an alternate executable, arbitrary command, state override or shell expression. Observation, Linux and design review MUST NOT initiate helper operations.

#### Scenario: Another installation is first on PATH

- **WHEN** a valid bundle requests a default-state operation with another copy of Macus on PATH and environment variables selecting a different state
- **THEN** only the enclosing helper receives the fixed arguments and the request targets the default state

#### Scenario: A different state is selected

- **WHEN** a mutation is requested while the app is observing a non-default state
- **THEN** the adapter rejects the request without launching a child or changing the default runtime

#### Scenario: A helper cannot be trusted

- **WHEN** the executable is outside the expected layout, missing, non-executable, redirected by a link or replaced during validation
- **THEN** the adapter refuses before foreign code runs, makes no fallback attempt and keeps observation available

#### Scenario: Opening the app

- **WHEN** a window opens or an observation reconnects
- **THEN** no helper runs and no runtime action is inferred

### Requirement: Return typed command results

The adapter SHALL use JSON mode and distinguish setup with and without a client, normal removal, stale removal and capability checks. It SHALL require exit status and result shape to agree, separate progress from the terminal result and reject incompatible replies. It MUST NOT publish raw child streams or execute instructions from a reply.

#### Scenario: Setup skips the client

- **WHEN** a successful setup reports a ready runtime and explicitly skipped client setup
- **THEN** the adapter reports readiness without claiming a configured remote or installed client

#### Scenario: No services were registered

- **WHEN** either removal operation succeeds for the selected state with `removed` false
- **THEN** the adapter returns a successful no-op distinct from a removal

#### Scenario: The helper reports a failure after progress

- **WHEN** an operational, usage or interruption response follows progress on stderr
- **THEN** the adapter preserves the distinction between `conflict`, `invalid_configuration`, `not_found`, `unavailable`, `timeout`, `io`, `invalid_request` and `interrupted` without exposing the raw message

#### Scenario: Contradictory output

- **WHEN** a reply is malformed, truncated, duplicated, for another state or operation, contains an unknown error code or disagrees with the exit status
- **THEN** the adapter reports an incompatible response and never infers success or retries automatically

### Requirement: Bound each operation and support cancellation

An operation SHALL leave the UI responsive, bound both streams and its lifetime, and finish at most once. The adapter SHALL reject concurrent mutations, reap its child on completion or cancellation and discard late events. It MUST NOT terminate independent runtime services on cancellation or application exit.

#### Scenario: Output exceeds a limit

- **WHEN** either stream exceeds its byte budget, even without a newline
- **THEN** the adapter reports which limit was exceeded, bounds cleanup and discards partial results

#### Scenario: Cancellation races with success

- **WHEN** an owner cancels or changes context before completion and the child later reports success
- **THEN** no stale success or progress reaches the current view, the child is reaped and no service rollback or repeat request occurs

#### Scenario: The child stalls

- **WHEN** the deadline expires or a descendant keeps a pipe open
- **THEN** cleanup finishes within its bounded grace period and the caller receives a terminal outcome

### Requirement: Check a packaged pair without changing services

The production macOS application SHALL support an explicit, read-only compatibility check that uses the same execution path as other helper requests. It MUST NOT accept arbitrary arguments, start the observation session, provision an appliance or register services during this check.

#### Scenario: A valid or incompatible product pair

- **WHEN** the product requests the check in an assembled application
- **THEN** it receives a machine-readable outcome that distinguishes a valid capability response, an unsupported host and a refused or incompatible helper without exposing credentials
