# Spec Delta

## Purpose

Show the owner what runs inside one instance, whether that reading is current, and nothing about it anywhere else.

## ADDED Requirements

### Requirement: Open and leave an instance

The Instances page SHALL let the owner open any listed instance by pointer, keyboard and assistive technology, and return to the list. Opening SHALL move focus into the view. Returning SHALL select the same instance and restore focus to the list. The view SHALL remain part of the Instances page.

#### Scenario: Open and return by keyboard

- **WHEN** the owner selects an instance, presses Enter and later presses Escape with no process selected
- **THEN** the view opens with focus on **Back to Instances**, and the list returns with the same instance selected and focus in the table

#### Scenario: Open with a screen reader

- **WHEN** an instance is selected
- **THEN** a button that names the instance and its project opens it

#### Scenario: Instance gone on return

- **WHEN** the owner returns after the list reported the instance removed
- **THEN** no other instance is selected in its place, even one with the same name, and focus is on the table, or on Instances in the sidebar if the list is empty

### Requirement: Observe an instance only while it is shown

The app SHALL join the live topic of one instance only while its view is open in a visible window and the server admits the app to workloads. It SHALL leave when the view closes, the window is hidden or the list reports the instance removed. It SHALL identify the instance by project and name, as the server does. It MUST NOT poll or join more than one instance. Losing this topic MUST NOT interrupt the list or runtime status.

#### Scenario: View closed

- **WHEN** the owner goes back, opens another page or hides the window
- **THEN** the app leaves the topic and drops the reading, and the menu alone does not join it

#### Scenario: Window shown again

- **WHEN** the window is shown again with an instance open
- **THEN** the app joins again and presents nothing as current until a new reading arrives

#### Scenario: Instance deleted

- **WHEN** the list reports that the open instance was removed
- **THEN** the app leaves the topic, clears the reading and says that the instance no longer exists
- **AND** it does not join for a new instance with the same name until the owner opens that one from the list

#### Scenario: Replaced without a reported removal

- **WHEN** the open instance is replaced by one with the same project and name, and the list never reports a removal because the connection was down, the window was hidden or the server did not notice
- **THEN** the view continues with the instance that has the name now, and its first reading replaces the earlier one completely
- **AND** after a lost connection or a hidden window, no earlier reading is shown as current

#### Scenario: Topic lost

- **WHEN** only this topic fails
- **THEN** the last reading is marked as last known, the list and Overview stay current, and the app joins again after a bounded delay

### Requirement: Instance summary

The view SHALL show the instance's name, project, type, status and image from the live list, and its start time, CPU, memory and addresses from the latest reading. A value that is not known MUST be shown as missing, not as zero. The start time MUST be that of the instance, not of the machine that hosts it.

#### Scenario: First reading

- **WHEN** the first reading has no CPU use yet
- **THEN** CPU use is shown as missing until a later reading has it

#### Scenario: Many addresses

- **WHEN** an instance has more than eight addresses
- **THEN** the first eight are shown with the number of others

### Requirement: Live process tree

The view SHALL show the processes of the latest reading as a tree with name, PID, CPU time, memory and start time. Selection and focus SHALL follow a process by PID and start time. Updates MUST NOT scroll the table or be announced. The view SHALL say when it lists only some of the processes.

#### Scenario: Processes change

- **WHEN** other processes start or exit around the selected one
- **THEN** the tree changes without a refresh, and the selection, focus and scroll position stay with what the owner was reading

#### Scenario: PID used again

- **WHEN** the selected process exits and another starts with the same PID
- **THEN** the selection ends and does not move to the new process

#### Scenario: Parent not listed

- **WHEN** a process names a parent that is not in the reading, or parents form a loop
- **THEN** every listed process is still shown exactly once

#### Scenario: More processes than the limit

- **WHEN** the instance has 5,210 processes and the reading lists 4,096
- **THEN** the view shows both numbers and says that the others are not listed

### Requirement: Honest reading states

The view SHALL distinguish waiting, live, not running, no longer existing, no shell, agent not answering, Incus closed, too much to read, too many watched instances, interrupted, a name that cannot be watched and an incompatible version. A reading that is not current SHALL be marked as last known with the reason and the time it stopped being current, and only a new reading SHALL make it current. A stopped instance MUST NOT show processes. Color alone MUST NOT carry a state.

#### Scenario: Stopped and started

- **WHEN** the open instance is stopped and later started with another client
- **THEN** its processes are cleared and its status is shown, and after the start the view waits and then becomes live without the owner acting

#### Scenario: Incus closed for an upgrade

- **WHEN** Incus closes to clients while a reading is shown
- **THEN** the reading is marked as last known with that reason until a new one arrives

#### Scenario: Unchanged instance

- **WHEN** the server sends nothing for several minutes while the topic and connection are healthy
- **THEN** the reading stays live

#### Scenario: Image without a shell

- **WHEN** the instance's image has no `sh`
- **THEN** the view says that Macus cannot read its processes and does not suggest that there are none

#### Scenario: Unsupported message

- **WHEN** a message has another version or lacks a required field
- **THEN** the view reports an incompatible version, does not present the message as current, and the list and Overview continue

#### Scenario: Access removed

- **WHEN** the owner removes the app's certificate while an instance is open
- **THEN** the reading is cleared and the Instances page explains that access was removed

### Requirement: Private process details

Command lines and working directories SHALL be shown only for the process the owner selected. They MUST NOT appear in the table, in announcements, in logs, errors or diagnostic output, or in any file the app writes. The app SHALL keep only the latest reading and drop it when the view closes. Fixtures, review data and recorded evidence MUST NOT contain process data from a real instance, except from processes a test started itself.

#### Scenario: Secret in an argument

- **WHEN** a process was started with a password in its arguments and is not selected
- **THEN** neither the view nor its accessible text contains the password

#### Scenario: Failure while reading

- **WHEN** a message that contains arguments is malformed or the connection fails
- **THEN** the reported error contains no argument, working directory or part of the message

#### Scenario: Command line cut by the server

- **WHEN** the selected command line reaches the length that Macus sends at most
- **THEN** the view says that it may be cut

### Requirement: Read-only instance view

The view MUST NOT offer to start, stop, change or delete the instance, signal a process, open a terminal or run a command. It SHALL say that Macus runs a small script inside the instance while the view is open.

#### Scenario: Select a process

- **WHEN** the owner selects a process
- **THEN** its details are shown and no control to end it is offered

### Requirement: Instance view on macOS Macus only

Only the macOS Macus app SHALL contain the instance subscription. Design review SHALL show the view with invented data only.

#### Scenario: Linux and review builds

- **WHEN** the Linux app or design review is built
- **THEN** it contains no code that joins an instance topic
