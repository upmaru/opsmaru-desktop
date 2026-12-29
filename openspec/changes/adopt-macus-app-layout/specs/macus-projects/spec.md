# Spec Delta

## Purpose

Show the instances of one project, and the details of one of them beside the others.

## ADDED Requirements

### Requirement: Project page

Each project SHALL have a page with its name, the number of its instances and all of them, as tiles with pictures or as a list. Both SHALL show the same instances in the same order with name and state, and the list also type and image. Switching SHALL keep the selection, focus and the place in the list. The page MUST NOT show sections for tasks or shared folders and MUST NOT offer a web address while the app has no data for them.

A tile SHALL show that it is selected or under the pointer with a flat platform on the ground under its picture, and MUST NOT have a rectangle behind it. The platform of a selected tile SHALL have an outline, so that the selection does not depend on its color alone. The keyboard focus SHALL have an outline of its own. The whole tile SHALL select its instance, name and state included.

#### Scenario: Switch to the list

- **WHEN** the owner switches from tiles to the list with an instance selected
- **THEN** the same instance is selected and in view

#### Scenario: Focus without a selection

- **WHEN** the owner moves to the tiles with the keyboard and nothing is selected
- **THEN** one tile shows the outline of the focus, and no platform is filled

#### Scenario: Press the name

- **WHEN** the owner presses the name below a picture
- **THEN** that instance is selected and its platform shows it

#### Scenario: Unknown status

- **WHEN** an instance has a status that the app does not know
- **THEN** its tile and row show that word with a neutral icon

#### Scenario: Not current

- **WHEN** the list is not current
- **THEN** the page says why, and every state is marked as last known

#### Scenario: Arrow keys in tiles

- **WHEN** a tile has the focus and the owner presses Down or Right
- **THEN** the selection moves to the tile below or beside it, also after the window changed its width

### Requirement: Details panel

Selecting one instance SHALL open a details panel beside the tiles or the list with its name, state, type, image, first address, CPU, memory and the names of agents found in it. It SHALL offer to open the instance, its terminal, and the actions that `macus-instance-actions` allows. It SHALL say why something is missing or not current. The tiles or list SHALL stay usable beside it at every window size.

#### Scenario: Select a running instance

- **WHEN** the owner selects a running instance
- **THEN** the panel shows the facts of the list at once and says that it waits for the reading, and then shows address, CPU and memory

#### Scenario: Smallest window

- **WHEN** the panel is open at 800 by 540 logical pixels
- **THEN** at least one column of tiles, or the name and state in the list, stays visible beside it

#### Scenario: Close the panel

- **WHEN** the owner presses Escape in the panel
- **THEN** the panel closes, the reading ends, and focus returns to the instance

#### Scenario: Selected instance is deleted

- **WHEN** the selected instance is deleted
- **THEN** the panel says so and offers nothing to do, and no other instance is selected in its place

### Requirement: Instance page

The instance page SHALL keep all facts, agents, processes, process details, hidden values, reasons and the terminal that the instance view has. It SHALL show the state and the actions in Details and in Terminal. A confirmation SHALL appear where the owner chose the action, in the panel or on the page, with unchanged rules.

#### Scenario: Stop from the panel

- **WHEN** the owner presses **Stop…** in the panel
- **THEN** the confirmation appears in the panel with the same text and default as on the instance page, and nothing is sent before it is confirmed

#### Scenario: Confirmation left open

- **WHEN** the owner selects another instance while a confirmation is open in the panel
- **THEN** the confirmation closes, and nothing is sent

### Requirement: Create on the page of the project

The form for a new instance SHALL open in place of the content of the page of `default`, and leaving it SHALL return there. Other projects MUST NOT offer it.

#### Scenario: From Now

- **WHEN** the owner chooses **Create instance** on Now
- **THEN** the page of `default` opens with the form and focus in it, and nothing was sent

#### Scenario: Another project

- **WHEN** the owner looks at the project `shop`
- **THEN** the page has no control to create an instance
