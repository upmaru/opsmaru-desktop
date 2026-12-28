# Spec Delta

## MODIFIED Requirements

### Requirement: Live instance list

When connected, the app SHALL list the containers and virtual machines of every project with name, project, type, status and image. Now SHALL list all of them, and each project page those of its project. It SHALL take them only from the live `instances` topic and identify each by project and name. It MUST NOT poll.

#### Scenario: Changed elsewhere

- **WHEN** an instance is started, created or deleted with another client while the window is visible
- **THEN** its row, tile, card and picture change, appear or disappear without a refresh, on whichever page shows them

#### Scenario: Same name in two projects

- **WHEN** two projects each have an instance with the same name
- **THEN** Now lists both with their projects, each project page lists its own, and a change to one leaves the other as it was

#### Scenario: Changes during keyboard use

- **WHEN** rows are added or removed around the selected instance
- **THEN** the selection and focus stay with that instance

### Requirement: Subscribe only while visible

The app SHALL join the `instances` topic only while its main window is visible and an identity exists, on every page, because the sidebar shows the projects. It SHALL leave when that ends. Losing this topic MUST NOT interrupt runtime status.

#### Scenario: Window hidden

- **WHEN** the owner hides the main window
- **THEN** the app leaves the topic, and the menu alone does not join it

#### Scenario: Another page

- **WHEN** the owner moves between Now, Map, History, a project and an instance
- **THEN** the app keeps its one subscription and does not ask for the list again

#### Scenario: Topic lost

- **WHEN** only the `instances` topic fails
- **THEN** every place that shows instances marks them as not current, the status of Macus stays current, and the app joins again after a bounded delay

### Requirement: Honest list states

Now SHALL distinguish not connected, connecting, a failed attempt, access removed, waiting for the first list, no instances, a current list and a list that is not current. A project page and Map SHALL say when the list is not current. A list that is not current SHALL say why and SHALL become current only with a complete new list. Color alone MUST NOT carry a state.

#### Scenario: No instances

- **WHEN** the server sends an empty list
- **THEN** Now says that there are no instances and does not suggest a failure

#### Scenario: First list pending

- **WHEN** the server has no list yet
- **THEN** Now says that it is waiting and does not claim that there are no instances

#### Scenario: Incus closed

- **WHEN** the topic becomes unavailable during an upgrade
- **THEN** the last rows are marked as last known with the reason, and a complete list replaces them when Incus opens, without instances deleted meanwhile

#### Scenario: Unsupported message

- **WHEN** a message has another version or lacks a required field
- **THEN** Now reports an incompatible version and does not present its content as current

### Requirement: Read-only workloads

A list, a tile, the map, the picture on Now and Find MUST NOT offer to start, stop, restart, change or delete an instance. A project page SHALL say that an instance can be selected to start, stop or restart it, and that the `incus` command makes other changes. Now, Find and the page of the project `default` MAY offer to create an instance as `macus-instance-creation` defines it, and MUST NOT create one in any other way.

#### Scenario: Stopped instance

- **WHEN** the owner selects a stopped instance on a project page
- **THEN** its tile or row offers no control to start it, and the details panel that opens offers **Start**

#### Scenario: Create from the page

- **WHEN** the owner chooses **Create instance**
- **THEN** a form opens and nothing is sent that changes Macus
