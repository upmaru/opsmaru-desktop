# Spec Delta

## MODIFIED Requirements

### Requirement: Return typed command results

The adapter SHALL use JSON mode and distinguish the start plan, installation inspection, runtime status, normal removal, stale removal and capability checks. It SHALL require exit status and result shape to agree, separate progress from the terminal result and reject incompatible replies. It MUST NOT publish raw child streams or execute instructions from a reply. When the start plan says that setup cannot work on this Mac, the adapter SHALL return the helper's reason as one short line of display text without control characters.

#### Scenario: Start plan

- **WHEN** the helper reports the plan for the default state
- **THEN** the adapter returns the download, resources, folder and stages, and no file or service was changed

#### Scenario: Another plan version

- **WHEN** the helper does not know the plan or answers with another version number
- **THEN** the adapter reports an incompatible helper before any change is possible

#### Scenario: Setup cannot work

- **WHEN** the plan fails because the Mac or the state is not usable
- **THEN** the adapter returns the helper's reason for display, and nothing was changed

#### Scenario: No services were registered

- **WHEN** either removal operation succeeds for the selected state with `removed` false
- **THEN** the adapter returns a successful no-op distinct from a removal

#### Scenario: The helper reports a failure after progress

- **WHEN** an operational, usage or interruption response follows progress on stderr
- **THEN** for every request except the plan, the adapter preserves the distinction between `conflict`, `invalid_configuration`, `not_found`, `unavailable`, `timeout`, `io`, `invalid_request` and `interrupted` without exposing the raw message

#### Scenario: Contradictory output

- **WHEN** a reply is malformed, truncated, duplicated, for another state or operation, contains an unknown error code or disagrees with the exit status
- **THEN** the adapter reports an incompatible response and never infers success or retries automatically

### Requirement: Bound each operation and support cancellation

An operation SHALL leave the UI responsive, bound both streams and its lifetime, and finish at most once. The adapter SHALL reject concurrent mutations, reap its child on completion or cancellation and discard late events. It MUST NOT terminate independent runtime services on cancellation or application exit. Setup is the one exception to the limited lifetime: it SHALL run detached as `macus-first-run` defines, and the adapter MUST NOT signal it.

#### Scenario: Output exceeds a limit

- **WHEN** either stream exceeds its byte budget, even without a newline
- **THEN** the adapter reports which limit was exceeded, bounds cleanup and discards partial results

#### Scenario: Cancellation races with success

- **WHEN** an owner cancels or changes context before completion and the child later reports success
- **THEN** no stale success or progress reaches the current view, the child is reaped and no service rollback or repeat request occurs

#### Scenario: The child stalls

- **WHEN** the deadline expires or a descendant keeps a pipe open
- **THEN** cleanup finishes within its bounded grace period and the caller receives a terminal outcome

#### Scenario: The window closes during setup

- **WHEN** the window closes or the app quits while setup runs
- **THEN** setup receives no signal and continues
