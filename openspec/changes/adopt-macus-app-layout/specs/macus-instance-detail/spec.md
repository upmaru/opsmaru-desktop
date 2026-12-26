# Spec Delta

## MODIFIED Requirements

### Requirement: Open and leave an instance

A project page SHALL let the owner open any of its instances by pointer, keyboard and assistive technology, and return. Now, Map and Find SHALL lead to the instance on its project page. Opening SHALL move focus into the instance page. Returning SHALL select the same instance on the project page and restore focus to it. The instance page SHALL belong to its project, and the sidebar SHALL keep that project selected.

#### Scenario: Open and return by keyboard

- **WHEN** the owner selects an instance, presses Return and later presses Escape with no process selected
- **THEN** the instance page opens with focus on the control that goes back, and the project page returns with the same instance selected and focused

#### Scenario: Open with a screen reader

- **WHEN** an instance is selected
- **THEN** a button that names the instance and its project opens it

#### Scenario: Instance gone on return

- **WHEN** the owner returns after the list reported the instance removed
- **THEN** no other instance is selected in its place, even one with the same name, and focus is on the list, or on the project in the sidebar if the list is empty

#### Scenario: Returned before the list has reloaded

- **WHEN** the owner returns while the list is still on its way, for example after the window was hidden and shown again, and the list then arrives
- **THEN** the same instance is selected if the list contains it, and otherwise nothing is
- **AND** focus moves from the project in the sidebar to the list, or stays where the owner has moved it since
- **AND** if the list turns out empty or the app has no access to workloads, a later list selects nothing

### Requirement: Observe an instance only while it is shown

The app SHALL join the live topic of one instance only while its details panel or its page is open in a visible window and the server admits the app to workloads. It SHALL leave when both are closed, another instance is selected, the window is hidden or the list reports the instance removed. It SHALL identify the instance by project and name, as the server does. It MUST NOT poll or join more than one instance. Losing this topic MUST NOT interrupt the list or runtime status.

#### Scenario: View closed

- **WHEN** the owner closes the panel, opens another page or hides the window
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
- **THEN** the last reading is marked as last known, the list and the status of Macus stay current, and the app joins again after a bounded delay

#### Scenario: Move through tiles

- **WHEN** the owner holds an arrow key and moves through twenty tiles
- **THEN** the app joins only for the tile on which the selection rests, and the panel never shows the reading of another instance

#### Scenario: From the panel to the page

- **WHEN** the owner opens the page of the instance that the panel shows
- **THEN** its reading stays and the app does not join again

### Requirement: Instance summary

The details panel and the instance page SHALL show the instance's name, project, type, status and image from the live list, and the instance page its start time and both its CPU, memory and addresses from the latest reading. A value that is not known MUST be shown as missing, not as zero. The start time MUST be that of the instance, not of the machine that hosts it.

#### Scenario: First reading

- **WHEN** the first reading has no CPU use yet
- **THEN** CPU use is shown as missing until a later reading has it

#### Scenario: Many addresses

- **WHEN** an instance has more than eight addresses
- **THEN** the instance page shows the first eight with the number of others, and the panel shows the first with the number of others

### Requirement: Honest reading states

The details panel and the instance page SHALL distinguish waiting, live, not running, no longer existing, no shell, agent not answering, Incus closed, too much to read, too many watched instances, interrupted, a name that cannot be watched and an incompatible version. A reading that is not current SHALL be marked as last known with the reason and the time it stopped being current, and only a new reading SHALL make it current. A stopped instance MUST NOT show processes. Color alone MUST NOT carry a state.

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
- **THEN** the view reports an incompatible version, does not present the message as current, and the list and the status of Macus continue

#### Scenario: Access removed

- **WHEN** the owner removes the app's certificate while an instance is open
- **THEN** the reading is cleared and Now opens and explains that access was removed
