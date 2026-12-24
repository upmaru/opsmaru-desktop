# Spec Delta

## Purpose

Let the desktop observe each product through its authorized client interfaces while keeping workload execution and service control with the host.

## ADDED Requirements

### Requirement: Macus gateway observation

The Macus client SHALL validate the selected state and endpoint ownership, pin the published certificate and use the existing read-only live contract. It SHALL subscribe only to authorized topics with active observers and MUST NOT poll for updates, open private sockets or invoke executables.

#### Scenario: Endpoint appears

- **WHEN** a safe selected directory gains a valid endpoint and the credential permits runtime reads
- **THEN** the client connects on publication and shows the authenticated runtime snapshot without a periodic data request

#### Scenario: Unsafe selection or invalid pin

- **WHEN** state ownership is unsafe or the gateway presents a different certificate
- **THEN** the client stops, identifies the failure without revealing credentials and waits for corrected input

#### Scenario: Upgrade in progress

- **WHEN** the runtime reports ready while an upgrade has closed instance access
- **THEN** the workspace shows the upgrade phase and marks affected resource figures as unavailable or stale

#### Scenario: Last observer leaves

- **WHEN** the overview closes while the Mac menu still observes runtime status
- **THEN** the shared subscription stays active until the menu closes and then leaves the topic

#### Scenario: Recoverable outage

- **WHEN** a transient disconnect interrupts an authorized topic
- **THEN** the client uses bounded reconnect delays, rejoins only still-visible authorized topics and ignores obsolete replies

#### Scenario: Service without live observation

- **WHEN** the trusted gateway answers that it has no live channel
- **THEN** the client says that the service needs an update, keeps saved history available and connects again only after the service publishes its endpoint anew

#### Scenario: No observation yet

- **WHEN** the workspace opens before the first observation arrives
- **THEN** it shows that it is connecting and does not report a missing adapter

### Requirement: Bounded Macus access history

Only the authorized local owner SHALL see access history. The client SHALL validate file access, load at most 5,000 recent records initially and keep at most 50,000 rows. It SHALL preserve record identity, order and loss indicators across file rotation and live reconnection.

#### Scenario: Burst spans the live join

- **WHEN** new records exceed the join history window before the live subscription starts
- **THEN** the file reader follows until coverage overlaps, keeps boot and sequence order, shows each identified record once and reports declared drops

#### Scenario: Service stopped

- **WHEN** the gateway is offline and safe local history exists for the same owner
- **THEN** the client labels the results as saved history and supports filtering without presenting records as live

#### Scenario: Unsafe history

- **WHEN** history ownership validation fails
- **THEN** the client shows a diagnostic without displaying protected rows or redirecting to another directory

### Requirement: Omacus owner status

The Linux client SHALL verify the configured owner socket, peer and compatible protocol before accepting target identity and service health. It MUST NOT use agent credentials, the private router, the Incus administration socket or a privileged installer.

#### Scenario: Minimal supported workstation

- **WHEN** the owner runs Omacus on native Wayland without XWayland or a shell plugin and the owner service is compatible
- **THEN** the client displays the selected target and health with the built-in theme available

#### Scenario: Endpoint fails validation

- **WHEN** the socket is missing, its peer is wrong or the protocol is incompatible
- **THEN** the client distinguishes these conditions and accepts no observations or alternate connection
