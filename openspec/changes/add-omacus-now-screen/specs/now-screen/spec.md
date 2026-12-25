# Spec Delta

## Purpose

Tell an Omacus owner at a glance whether Omacus works on this computer, using only what the service has reported.

## ADDED Requirements

### Requirement: One statement of the situation

On Omacus, Now SHALL be the first page and SHALL take the place of Overview and Connection. Its heading SHALL state the current situation, and one sentence SHALL say what that means or what the owner can do. Every combination of connection, reason and health SHALL have its own defined text. The text MUST NOT claim more than the service or the client has established.

#### Scenario: Service is ready

- **WHEN** a verified service reports `ready`
- **THEN** Now says that Omacus is ready and can reach ExOS
- **AND** it makes no statement about agents, waiting requests or running work

#### Scenario: Service is starting

- **WHEN** a verified service reports `starting`
- **THEN** Now says that Omacus is starting and does not call it ready or failed

#### Scenario: Service cannot serve requests

- **WHEN** a verified service reports `failed`
- **THEN** Now says that Omacus can't reach ExOS and that the service itself is running
- **AND** no part of the window shows a healthy state

#### Scenario: Not set up or not running

- **WHEN** no service is set up, or the service is set up but not running
- **THEN** Now tells the two apart and shows no host

#### Scenario: Another account owns the service

- **WHEN** the service refuses this account
- **THEN** Now says that this account is not the owner and shows no host, status or version

#### Scenario: Another program answers

- **WHEN** the program at the other end cannot be verified as the service
- **THEN** Now says that Omacus can't be verified and does not say that Omacus refused access

#### Scenario: Versions do not match

- **WHEN** the service uses an unsupported version or sends an unreadable reply
- **THEN** Now names which of the two happened and shows no host or status

#### Scenario: Build without an adapter

- **WHEN** the build cannot connect to a service
- **THEN** Now says so and that nothing on this computer has been checked

### Requirement: Only reported facts

Now SHALL show the verified ExOS host and nothing the service has not reported. It MUST NOT show placeholders, sample activity, counts, illustrations of instances or agents, or empty sections for later features. Without a verified response it SHALL show no facts.

#### Scenario: Verified host

- **WHEN** a verified status arrives
- **THEN** Now shows the full host ID once

#### Scenario: Nothing verified

- **WHEN** no response has been verified, or access was denied after one was
- **THEN** the host, the status and the time of loss are absent from the page and from assistive technology

#### Scenario: Host changes

- **WHEN** the service moves to another host
- **THEN** everything about the old host disappears before anything about the new one appears

### Requirement: Last known status

When a verified connection is lost, Now SHALL say that Omacus isn't answering and give the time of loss. It SHALL keep the host and the last status, marked as last known. Only a new verified response SHALL make the status current. When the client itself ended the connection, Now SHALL say that it is checking again instead.

#### Scenario: Connection lost

- **WHEN** the service closes the connection or stays silent beyond the contract's limit
- **THEN** the heading, the facts and the sidebar all stop showing the status as current
- **AND** failed retries keep the original time of loss

#### Scenario: Window shown again

- **WHEN** the window returns after being hidden and the first new attempt has not ended
- **THEN** Now shows the last known status and says that it is checking again
- **AND** it says that Omacus isn't answering only if that attempt fails

#### Scenario: Service answers again

- **WHEN** a new connection passes every check and reports a status
- **THEN** Now shows that status as current and the time of loss disappears

### Requirement: Places with data

The Omacus sidebar SHALL list Now first. It SHALL list Map, History, Projects or Agents only when the verified service supports that data, this build reads it and the page exists. It MUST NOT show an entry as disabled or upcoming. The Projects and Agents headings SHALL appear only with at least one entry. A number beside Now SHALL count only requests that wait for the owner.

#### Scenario: Status-only service

- **WHEN** the service supports only status
- **THEN** the sidebar lists Now alone, with no other entry, heading or number

#### Scenario: Connection lost with a supported place

- **WHEN** the connection is lost after the service reported support for a listed place
- **THEN** the entry stays, and its page marks its data as last known

#### Scenario: Focused place is removed

- **WHEN** access is denied or support ends while a listed place has focus
- **THEN** its data is cleared, the entry disappears, focus moves to Now and the change is explained

### Requirement: Machine in the sidebar

The Omacus sidebar SHALL show this computer at the bottom with one state that combines the connection and the health. The state SHALL have a word, an icon and a color, and SHALL agree with the heading. It MUST NOT look like a control while there is no other machine to choose.

#### Scenario: Healthy

- **WHEN** a verified service reports `ready`
- **THEN** the machine shows Ready in the healthy color

#### Scenario: Connected but failed

- **WHEN** the connection works and the service reports `failed`
- **THEN** the machine shows Failed, not a healthy connection

### Requirement: Keyboard and assistive technology

Every control SHALL work from the keyboard, show a visible focus ring and expose its name, role and state. The situation SHALL be the only level 1 heading. Each change of situation SHALL be announced once, except a recheck that returns to the same status within one second. Color MUST NOT be the only sign of a state. Now MUST NOT animate.

#### Scenario: Situation changes

- **WHEN** a ready service reports `failed` while the owner uses the appearance selector
- **THEN** the new heading and sentence are announced once and focus stays on the selector

#### Scenario: Status repeats

- **WHEN** the same status arrives again, a retry fails or the appearance changes
- **THEN** nothing is announced and focus stays where it is

#### Scenario: One place in the sidebar

- **WHEN** Now is the only entry and the owner presses Up or Down
- **THEN** Now stays open and keeps focus

### Requirement: Narrow windows

Now SHALL remain usable from 480 by 320 logical pixels. Below 640 pixels the sidebar SHALL fold to icons that keep their accessible names and states. The heading, sentence and host MUST wrap without being cut off.

#### Scenario: Window is tiled narrow

- **WHEN** a window manager makes the window 480 pixels wide while Now has focus
- **THEN** the sidebar folds, focus stays on Now, and the heading, host and appearance selector remain reachable without overlap or horizontal scrolling

#### Scenario: Long host in a small window

- **WHEN** a 128 character host ID is shown at 480 by 320
- **THEN** the whole ID can be read by scrolling with the keyboard

### Requirement: Macus unchanged

This change MUST NOT alter the pages, navigation, wording, layout or requests of Macus.

#### Scenario: Open Macus

- **WHEN** the owner opens Macus after this change
- **THEN** Overview, Instances, Connection and Access history appear and behave as before, and Now does not appear

### Requirement: Review every situation offline

The labeled design review executable SHALL show Now in every situation with invented data and the production view. It MUST NOT read a live service. Production MUST exclude the scenarios.

#### Scenario: Review without Omacus

- **WHEN** a reviewer opens the Omacus scenarios on a computer without Omacus
- **THEN** every situation can be reached and carries the sample label
