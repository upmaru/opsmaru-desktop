# Spec Delta

## Purpose

Show the owner which instances exist on the selected Macus and whether that list is current.

## ADDED Requirements

### Requirement: Live instance list

When connected, the Instances page SHALL list the containers and virtual machines of every project with name, project, type, status and image. It SHALL take them only from the live `instances` topic and identify each by project and name. It MUST NOT poll.

#### Scenario: Changed elsewhere

- **WHEN** an instance is started, created or deleted with another client while the page is visible
- **THEN** its row changes, appears or disappears without a refresh

#### Scenario: Same name in two projects

- **WHEN** two projects each have an instance with the same name
- **THEN** both are listed, and a change to one leaves the other as it was

#### Scenario: Changes during keyboard use

- **WHEN** rows are added or removed around the selected instance
- **THEN** the selection and focus stay with that instance

### Requirement: Subscribe only while visible

The app SHALL join the `instances` topic only while the Instances page is open in a visible window and an identity exists. It SHALL leave when that ends. Losing this topic MUST NOT interrupt runtime status.

#### Scenario: Page left

- **WHEN** the owner opens another page or hides the window
- **THEN** the app leaves the topic, and the menu alone does not join it

#### Scenario: Topic lost

- **WHEN** only the `instances` topic fails
- **THEN** the list is marked as not current, Overview stays current, and the app joins again after a bounded delay

### Requirement: Honest list states

The page SHALL distinguish not connected, connecting, a failed attempt, access removed, waiting for the first list, no instances, a current list and a list that is not current. A list that is not current SHALL say why and SHALL become current only with a complete new list. Color alone MUST NOT carry a state.

#### Scenario: No instances

- **WHEN** the server sends an empty list
- **THEN** the page says that there are no instances and does not suggest a failure

#### Scenario: First list pending

- **WHEN** the server has no list yet
- **THEN** the page says that it is waiting and does not claim that there are no instances

#### Scenario: Incus closed

- **WHEN** the topic becomes unavailable during an upgrade
- **THEN** the last rows are marked as last known with the reason, and a complete list replaces them when Incus opens, without instances deleted meanwhile

#### Scenario: Unsupported message

- **WHEN** a message has another version or lacks a required field
- **THEN** the page reports an incompatible version and does not present its content as current

### Requirement: Read-only workloads

The Instances page MUST NOT offer to start, stop, create, change or delete an instance. It SHALL say that the `incus` command makes changes.

#### Scenario: Stopped instance

- **WHEN** the owner selects a stopped instance
- **THEN** no control to start it is offered

### Requirement: Macus on macOS only

Only the macOS Macus app SHALL contain the instance subscription, identity and enrollment. Design review SHALL show the page with synthetic data only.

#### Scenario: Linux and review builds

- **WHEN** the Linux app or design review is built
- **THEN** it contains no identity, enrollment or Macus connection code
