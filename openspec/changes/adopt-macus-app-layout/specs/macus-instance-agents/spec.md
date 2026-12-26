# Spec Delta

## MODIFIED Requirements

### Requirement: Agents only from the reading of the open instance

The app SHALL find agents only in the reading it already receives for the instance whose panel or page is open. It MUST NOT join another topic, run a command or watch another instance to find agents, and lists, tiles, Map, Find and the sidebar MUST NOT show agents that were found in an instance. The details panel SHALL give at most their names and number, and the instance page the full list. The list of agents SHALL be usable by pointer, keyboard and assistive technology in light and dark appearance and at the smallest window size.

#### Scenario: Project page without a selection

- **WHEN** the owner looks at a project page with nothing selected
- **THEN** no instance is watched and no agent, or absence of agents, is shown

#### Scenario: Keyboard and screen reader

- **WHEN** the owner reaches the list of agents with Tab and moves with Up and Down
- **THEN** each row gives the agent's name, folder and place among the agents, and its other values can be read from its cells

#### Scenario: Small window

- **WHEN** the window is 800 × 540 and an agent's folder does not fit
- **THEN** the end of the folder stays visible, assistive technology gets all of it, and the process tree can still be reached and used
