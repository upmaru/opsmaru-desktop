# Spec Delta

## Purpose

Show the owner which known coding agents run in an instance and in which folder, without claiming more than a process list can prove.

## ADDED Requirements

### Requirement: Recognize known coding agents

The app SHALL recognize a coding agent by the program or script that a process runs, from a fixed list of agents and their rules. For an interpreter it SHALL use the script or module that the interpreter runs. It MUST NOT recognize an agent because its name appears in any other argument, in the working directory or only in the short process name. A process that has ended but is still listed MUST NOT be recognized. A script that only starts the agent and the agent it started SHALL count as one agent. A background server, supervisor or other subcommand that is known not to be a coding session MUST NOT be recognized. Recognizing an agent MUST NOT expose any part of its command line.

#### Scenario: Native program

- **WHEN** a process has the command line `claude --continue` or `/usr/local/bin/codex exec example`
- **THEN** it is recognized as Claude Code or Codex

#### Scenario: Script run by an interpreter

- **WHEN** a process has the command line `node --max-old-space-size=4096 /usr/local/bin/gemini`
- **THEN** it is recognized as Gemini CLI

#### Scenario: Name in another place

- **WHEN** a process has the command line `vim claude`, `grep codex notes.txt`, `node server.js claude`, or runs in a directory named `claude`
- **THEN** it is not recognized as an agent

#### Scenario: Launcher and agent

- **WHEN** a launcher for Codex runs in `node` and has started the native `codex` program
- **THEN** one agent is shown, with the figures of the native program

#### Scenario: Background server

- **WHEN** a process has the command line `claude daemon run` or `codex app-server --listen example`
- **THEN** it stays in the process tree and is not shown as an agent

#### Scenario: Another program with the same name

- **WHEN** a process has the command line `goose postgres example up`, which is a database migration tool
- **THEN** it is not recognized as an agent

#### Scenario: Agent started by an agent

- **WHEN** Claude Code runs a shell that runs Codex
- **THEN** both are shown as separate agents

#### Scenario: Unknown agent

- **WHEN** an agent runs that is not in the list, or runs under another name
- **THEN** it stays in the process tree, is not shown as an agent, and the app does not guess

### Requirement: Show the agents of the open instance

The view of an instance SHALL list its recognized agents above the process tree, each with its name, folder, age, CPU time, memory and number of processes started below it. Every process, including agents and their children, SHALL stay at its place in the tree. The folder SHALL be the working directory of the agent's process, with values that look like secrets hidden. A missing value SHALL be shown as missing.

#### Scenario: Several agents

- **WHEN** Claude Code runs in `/srv/one`, Claude Code runs in `/srv/two` and Codex runs in `/srv/one`
- **THEN** three agents are listed, each with its own folder and figures

#### Scenario: Folder with a secret

- **WHEN** an agent runs in `/srv/token=example-one`
- **THEN** its folder is shown and read by assistive technology with the value hidden

#### Scenario: Folder not known

- **WHEN** the reading has no working directory for an agent
- **THEN** the agent is listed and its folder is shown as missing

#### Scenario: Clocks differ

- **WHEN** the start time of an agent is more than a minute in the future
- **THEN** its age is shown as missing

### Requirement: Claim only that an agent's process exists

The view SHALL say that agents are found by program name and that a listed agent's process exists. It MUST NOT say or suggest that an agent is working, idle, waiting for the owner or finished.

#### Scenario: Agent waiting for an answer

- **WHEN** an agent's process exists and uses no CPU
- **THEN** it is listed like any other agent, without a word, icon or color for its activity

### Requirement: Follow agents while the view is open

The list of agents SHALL change with each new reading without a refresh or an announcement. The agents and the process tree SHALL share one selection, which follows a process by PID and start time and ends with it. An update MUST NOT move focus while the control that has it exists, scroll the process tree away from what the owner reads, or select another process.

#### Scenario: Select an agent

- **WHEN** the owner selects an agent
- **THEN** its process is selected and brought into view in the tree with its children below it, its details are shown, and focus stays in the list of agents

#### Scenario: Continue in the tree

- **WHEN** the owner presses Enter on an agent or double-clicks it
- **THEN** focus moves to its row in the process tree

#### Scenario: Select in the tree

- **WHEN** the owner selects a process in the tree
- **THEN** it is also selected among the agents if it is one, and otherwise no agent is selected

#### Scenario: Another agent starts or ends

- **WHEN** an agent starts or ends while another one is selected
- **THEN** the list changes, and the selected agent, focus and the rows in view in the tree stay the same

#### Scenario: Selected agent ends

- **WHEN** the selected agent ends
- **THEN** the selection ends and no other process is selected
- **AND** focus stays in the list of agents, or moves to the process tree if no agent is left

#### Scenario: Program replaced

- **WHEN** a process that was recognized as an agent runs another program while keeping its PID and start time
- **THEN** it leaves the list of agents, and its selection in the tree remains

### Requirement: Say what is not known about agents

The view SHALL distinguish no known agents in a current reading, agents in a last known reading, and no reading. It SHALL name the agents it looks for. It MUST NOT say that there are no agents, or none known, when it has no reading. When not all processes are listed, it SHALL say that others may be missing. Ages SHALL stop at the time a reading stopped being current.

#### Scenario: No known agent

- **WHEN** a current reading has no recognized agent
- **THEN** the view says that it found no known agents and which ones it looks for

#### Scenario: Reading lost

- **WHEN** the topic or the connection is lost while agents are shown
- **THEN** they are marked as last known and their ages no longer grow

#### Scenario: Instance stopped

- **WHEN** the instance stops
- **THEN** the agents are cleared with the processes, and the view does not say that there are no agents

#### Scenario: Processes not read

- **WHEN** the image has no `sh`, or a virtual machine's agent does not answer before the first reading
- **THEN** the view gives that reason and says nothing about coding agents

#### Scenario: More processes than the limit

- **WHEN** the instance has 5,210 processes and the reading lists 4,096
- **THEN** the view says that it looked only at those listed

### Requirement: Agents only from the reading of the open instance

The app SHALL find agents only in the reading it already receives for the open instance. It MUST NOT join another topic, run a command or watch another instance to find agents, and the Instances list MUST NOT show agents. The list of agents SHALL be usable by pointer, keyboard and assistive technology in light and dark appearance and at the smallest window size.

#### Scenario: Instances list

- **WHEN** the owner looks at the Instances list
- **THEN** no instance is watched and no agent, or absence of agents, is shown

#### Scenario: Keyboard and screen reader

- **WHEN** the owner reaches the list of agents with Tab and moves with Up and Down
- **THEN** each row gives the agent's name, folder and place among the agents, and its other values can be read from its cells

#### Scenario: Small window

- **WHEN** the window is 800 × 540 and an agent's folder does not fit
- **THEN** the end of the folder stays visible, assistive technology gets all of it, and the process tree can still be reached and used
