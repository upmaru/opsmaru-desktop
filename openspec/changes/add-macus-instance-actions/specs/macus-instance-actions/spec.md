# Spec Delta

## Purpose

Let the owner start, stop and restart one instance on purpose, and always know which one and what happened.

## ADDED Requirements

### Requirement: Offer only actions that fit

The instance page SHALL offer **Start** for a stopped instance, and **Stop** and **Restart** for one that is running or ready, for containers and virtual machines. For any other status, and for a list that is not current, it SHALL offer no usable action and SHALL give the reason. It MUST NOT offer an action for an instance in the project `macus-docker` or `macus-containers`, and SHALL say that Docker manages it.

#### Scenario: Status changes

- **WHEN** a running instance is stopped by another client while its page is open
- **THEN** the page offers **Start** in place of **Stop** and **Restart**, and focus moves only if it was on a button that went away

#### Scenario: Frozen, failed or changing

- **WHEN** the status is Frozen, Error, one that is changing, empty or unknown
- **THEN** no action is offered and the page says why

#### Scenario: Docker engine

- **WHEN** the owner opens the instance that runs the Docker engine
- **THEN** no action is offered and the page points to the `docker` command

#### Scenario: List interrupted

- **WHEN** the live list is last known only
- **THEN** the actions are disabled with that reason until the list is current again

### Requirement: Never delete by stopping

The app SHALL check whether an instance is temporary before it asks for confirmation. It MUST NOT stop or restart a temporary instance, and SHALL say that Incus deletes it when it stops. It SHALL NOT discard saved memory when it starts an instance.

#### Scenario: Temporary instance

- **WHEN** the owner chooses **Stop** or **Restart** for a temporary instance
- **THEN** nothing is sent and the dialog explains that the instance would be deleted

#### Scenario: Start a temporary instance

- **WHEN** the owner chooses **Start** for a stopped temporary instance
- **THEN** the confirmation says that it will be deleted when it stops

#### Scenario: Saved memory

- **WHEN** the owner starts an instance that was stopped with its memory saved
- **THEN** the confirmation says that it continues from that memory, and the request asks Incus to restore it

### Requirement: Confirm each action

Every start, stop, restart and forced action SHALL need its own confirmation. The confirmation SHALL name the action, instance, project, type and creation date, and say what is interrupted. **Confirm** SHALL be unavailable until the app has read the instance. Focus SHALL start on **Cancel**, and Enter MUST NOT confirm unless the confirm button has focus. No action SHALL have a keyboard shortcut.

#### Scenario: Stop a running instance

- **WHEN** the owner chooses **Stop** for `web` with 12 processes in a live reading
- **THEN** the dialog names `web`, its project and type, and says that everything in it stops, that it has 12 processes, that its disk is kept and that it has 60 seconds to shut down

#### Scenario: Enter or Escape at once

- **WHEN** the dialog has opened and the owner presses Enter or Escape
- **THEN** it closes and nothing is sent

#### Scenario: Screen reader

- **WHEN** the dialog opens with VoiceOver on
- **THEN** its title and text are read, and each button names its action

### Requirement: Act on the confirmed instance only

A confirmation SHALL belong to one instance, known by its creation time and Incus UUID as well as its name. If that instance is removed, renamed, replaced or changes to a status that does not fit, or if the list, access or installation is lost, the confirmation SHALL become unavailable for good and say why. The app SHALL read the instance again just before it sends the request, and MUST NOT send it if anything differs or the read fails.

#### Scenario: Replaced while the dialog is open

- **WHEN** another client deletes the instance and creates one with the same name before the owner confirms
- **THEN** nothing is sent and the dialog says that the instance is no longer the same

#### Scenario: Replaced without a report

- **WHEN** the live list did not report the replacement
- **THEN** the read before sending finds another creation time or UUID, and nothing is sent

#### Scenario: Window hidden

- **WHEN** the window is hidden while the dialog is open
- **THEN** the dialog closes and nothing is sent

### Requirement: One bounded request

The app SHALL send each confirmed action once, to the native Incus API of the selected installation, with its own certificate over a pinned connection, always with a project and an explicit time limit. It MUST NOT include the owner-local credential. A clean stop or restart SHALL allow 60 seconds, and MUST NOT be sent in a form that Incus treats as force. Once any part of a request has been written, the app MUST NOT send it again without a new confirmation.

#### Scenario: Answer lost

- **WHEN** the connection ends, 15 seconds pass or the gateway answers 5xx after the request was written
- **THEN** the app sends nothing again, says that Macus may have received the request, and shows the status from the live list

#### Scenario: Request not sent

- **WHEN** the connection fails before any part of the request is written
- **THEN** the page says that nothing was sent, and the owner may try again

#### Scenario: Refused

- **WHEN** Macus or Incus answers with a 4xx status
- **THEN** the page says that the request was refused and nothing changed

### Requirement: Follow the action to its end

The app SHALL follow an accepted operation until it ends, for at most 10 minutes, with held requests and not a repeating timer. The result SHALL come from the operation and the status from the live list. The page SHALL tell apart under way, done, failed and unknown, in text and one announcement each. Only one action SHALL run at a time. Following SHALL continue when the owner leaves the page or hides the window. Messages from Incus MUST NOT be logged or announced.

#### Scenario: Owner leaves the page

- **WHEN** the owner goes back to the list while an instance is stopping
- **THEN** the list page shows the action and later its result, with the name and project

#### Scenario: Connection lost while waiting

- **WHEN** the connection is lost after the operation was accepted and returns before it ends
- **THEN** the app asks for its state again, sends no second request and shows the real result

#### Scenario: Operation already forgotten

- **WHEN** Incus no longer knows the operation
- **THEN** the page says that the result is unknown and does not claim success or failure

#### Scenario: App quits

- **WHEN** the owner quits while an instance is stopping
- **THEN** the operation continues in Macus, and nothing is sent again at the next launch

#### Scenario: Other installation

- **WHEN** the owner chooses another installation while an action is followed
- **THEN** the app stops following it, says that the result is unknown and sends nothing about it to the other installation

#### Scenario: Same name in the other installation

- **WHEN** the owner opens an instance there with the name of the one that was changed
- **THEN** its page shows nothing of the earlier action, and the list page says that the result was in the installation selected before

#### Scenario: Changed just before confirming

- **WHEN** something changes just before the owner confirms, and the owner leaves the page at once
- **THEN** nothing is sent, and the app still says so and why

### Requirement: Force only after a clean attempt

The app SHALL offer to force a stop or restart only after the same clean action ran out of time and a new read shows the same instance still running. It SHALL take a clean stop or restart as out of time only when Incus reports that the shutdown did, and MUST NOT conclude it from the elapsed time alone. A failed start MUST NOT lead to force. It SHALL say that unsaved data may be lost, and MUST NOT force by itself. After a clean action ran out of time it SHALL say that the instance may still stop later, and after a restart also that it may not start again.

#### Scenario: Clean stop runs out of time

- **WHEN** the instance has not shut down after 60 seconds
- **THEN** the page says so and offers **Force stop**, which opens its own confirmation

#### Scenario: Late failure for another reason

- **WHEN** a start, stop or restart fails after more than 60 seconds and Incus does not report that the shutdown ran out of time
- **THEN** the page shows an ordinary failure with the message from Incus and offers no force

#### Scenario: Stopped after all

- **WHEN** the instance stops before the owner chooses force
- **THEN** the offer goes away and the page offers **Start**

### Requirement: Actions on macOS Macus only

Only the macOS Macus app SHALL contain these requests. Design review SHALL show the buttons, dialogs and results with invented data only and send nothing.

#### Scenario: Linux and review builds

- **WHEN** the Linux app or design review is built
- **THEN** it contains no code that changes the state of an instance
