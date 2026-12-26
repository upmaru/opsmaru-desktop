# Spec Delta

## MODIFIED Requirements

### Requirement: Follow the action to its end

The app SHALL follow an accepted operation until it ends, for at most 10 minutes, with held requests and not a repeating timer. The result SHALL come from the operation and the status from the live list. The app SHALL tell apart under way, done, failed and unknown, in text and one announcement each, on the instance page, in its details panel, on its project page and as one line on Now. Only one action SHALL run at a time. Following SHALL continue when the owner leaves the page or hides the window. Messages from Incus MUST NOT be logged or announced.

#### Scenario: Owner leaves the page

- **WHEN** the owner goes back to the project page or to Now while an instance is stopping
- **THEN** that page shows the action and later its result, with the name and project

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
- **THEN** its page shows nothing of the earlier action, and Now says that the result was in the installation selected before

#### Scenario: Changed just before confirming

- **WHEN** something changes just before the owner confirms, and the owner leaves the page at once
- **THEN** nothing is sent, and the app still says so and why
