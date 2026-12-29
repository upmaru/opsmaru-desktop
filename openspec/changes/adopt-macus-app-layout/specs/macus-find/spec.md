# Spec Delta

## Purpose

Reach any page, project, instance, agent or command from the keyboard.

## ADDED Requirements

### Requirement: Find by name

Command-K and the control in the title bar SHALL open Find. It SHALL search the names of pages, projects, instances with their project, agents with access and the commands that can be used now. It SHALL use only what the app already has. It MUST NOT send a request, start a reading or change anything while the owner types. It MUST NOT search requests, processes, folders, environment values or terminal text.

#### Scenario: Find an instance

- **WHEN** the owner types a part of the name of an instance in any letter case and presses Return
- **THEN** the instance opens on its project page

#### Scenario: Same name in two projects

- **WHEN** two instances have the same name
- **THEN** both are listed with their projects

#### Scenario: No match

- **WHEN** nothing matches
- **THEN** Find says so and keeps the text

#### Scenario: Not connected to workloads

- **WHEN** the app has no access to workloads
- **THEN** Find offers pages and commands, and says that instances cannot be searched yet

### Requirement: Bounded results

Find SHALL accept at most 256 characters and show at most 50 results, with the number of the others. Exact names SHALL come first, then beginnings, then other matches. It SHALL follow changes of the list without moving the chosen result to another item.

#### Scenario: Many matches

- **WHEN** 300 instances match
- **THEN** 50 are shown with "250 more", and each letter shows its results without a pause that a person notices

#### Scenario: Chosen instance is deleted

- **WHEN** the chosen result disappears just before the owner presses Return
- **THEN** nothing opens, and Find says that it is gone, also if the owner had moved far down the list

### Requirement: Open and close Find

Find SHALL open in front of the page with focus in its field. Escape, a click outside and choosing a result SHALL close it. Closing without a choice SHALL return focus to where it was. Choosing SHALL follow the same rules as the sidebar, including the question about a used shell. A screen reader SHALL read the chosen result and the number of results.

#### Scenario: Close

- **WHEN** the owner opens Find from a selected process and presses Escape
- **THEN** the same process is selected and has the focus

#### Scenario: Over the small panel on Now

- **WHEN** the owner opens Find while the small panel on Now is open, and presses Escape
- **THEN** the small panel is closed and the page Now has the focus

#### Scenario: During a confirmation

- **WHEN** a confirmation is open in the details of an instance and the owner opens Find
- **THEN** the confirmation stays and is not confirmed, and choosing another place closes it without sending anything

#### Scenario: During a question in a dialog

- **WHEN** a dialog asks the owner something, such as the confirmation on the page of an instance, and the owner presses Command-K
- **THEN** Find does not open, and the dialog stays and is not confirmed
