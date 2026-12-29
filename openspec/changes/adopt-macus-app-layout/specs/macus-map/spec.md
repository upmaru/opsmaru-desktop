# Spec Delta

## Purpose

Show how agents, this Mac, projects and instances belong together.

## ADDED Requirements

### Requirement: Map of what belongs together

Map SHALL show the agents with access, this Mac, the projects and the instances of the list. A line SHALL mean only that an agent has access to Macus, or that an item is inside another, and a legend SHALL say so. Map MUST NOT show or suggest traffic, networks, the internet or what an agent does. It MUST NOT offer a view for which there is no data.

#### Scenario: Agent with access

- **WHEN** Claude Code has access and two projects have instances
- **THEN** a line leads from Claude Code to this Mac, from this Mac to each project and from each project to its instances, and none from Claude Code to an instance

#### Scenario: Not connected to workloads

- **WHEN** the app has no access to workloads
- **THEN** Map shows this Mac and the agents, and says how to see the instances

#### Scenario: Macus does not answer

- **WHEN** the connection is lost
- **THEN** the cards stay, greyed and marked as last known with a word and an icon

### Requirement: Move and zoom

The map SHALL drag, scroll and zoom between 60% and 250% on a grid of dots. It SHALL open at the size that fits, but not below 85%. The controls SHALL be solid and SHALL show the size as a percentage, and pressing that SHALL fit the map again. A change of the list MUST NOT move what the owner looks at.

#### Scenario: Small window

- **WHEN** the map opens at 800 by 540 logical pixels and does not fit at 85%
- **THEN** it shows this Mac at 85%, and the rest can be reached by dragging, scrolling or the keyboard

#### Scenario: Large project

- **WHEN** a project has 340 instances
- **THEN** the map shows the first 100 and one card "240 more" that opens the project page

#### Scenario: Smooth movement

- **WHEN** the owner drags a map with 500 cards on a supported Mac
- **THEN** it follows the pointer at 60 frames per second

### Requirement: Map without a pointer

The map SHALL take one Tab stop. The arrow keys SHALL move between connected and neighboring cards and bring the card into view. Return SHALL open its panel, and plus, minus and zero SHALL zoom. A screen reader SHALL read each card with its name, kind, state and what it belongs to, in a fixed order. The panel SHALL offer to open the item.

#### Scenario: Keyboard

- **WHEN** the owner moves from this Mac to an instance with the arrow keys and presses Return
- **THEN** the panel of that instance opens, and its button opens the instance on its project page

#### Scenario: Card disappears

- **WHEN** the instance of the focused card is deleted
- **THEN** focus moves to the card of its project, which comes into view
