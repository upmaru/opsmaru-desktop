# Spec Delta

## Purpose

Show the owner which agent works in which project, within which limits, and let the owner change that.

## ADDED Requirements

### Requirement: Page of a project of an agent

For a project that Macus opened for agents, the page SHALL show each agent that has it, what it can do there and its normal. While no instance is selected, the details beside the instances SHALL show the state of the project, its repository as what an agent or the owner said, its containers, the memory and disk that they may use, and how approval works. All of this SHALL come from Macus. This SHALL hold for every project that Macus reports as one for agents, whoever opened it. The page MUST NOT show it for any other project, such as `default`, those of Docker and those made with the native client.

#### Scenario: Nothing selected

- **WHEN** the owner opens `shop` and selects nothing
- **THEN** the details show its repository and that Claude Code says so, two containers, and what they may use beside the total of the normal

#### Scenario: Changed while the page is open

- **WHEN** Macus reports that the project changed while its page is open
- **THEN** the agents are current, the limits are marked as possibly old with **Read again**, and the app runs nothing until the owner presses it

#### Scenario: Closed while the page is open

- **WHEN** Macus reports the project as closed, or a later whole list does not have it
- **THEN** the page says that it was closed, and offers no change of it

#### Scenario: Select an instance

- **WHEN** the owner selects an instance and then presses Escape
- **THEN** its details take the place of the project's, and then the project's return

#### Scenario: No normal

- **WHEN** no agent has a normal in the project
- **THEN** memory and disk show what the containers may use, without a bar or a total

#### Scenario: Container without a limit

- **WHEN** a container in the project has no limit
- **THEN** the memory of the project is shown as not known, and never as a number that leaves it out

#### Scenario: Project that the owner made

- **WHEN** the owner made a restricted project and gave it to an agent
- **THEN** its page shows the agent and its limits, says that Macus did not make it, and offers neither to change a repository nor to close it

#### Scenario: Gone from Incus

- **WHEN** the details of a project say that it is not in Incus any more
- **THEN** the page says so, does not show it as empty, and has the command that makes it again
- **AND** opening its repository with the + leads to this page and does not say that the project is ready

#### Scenario: Empty project

- **WHEN** a project was opened and has no container yet
- **THEN** it is in the sidebar, and its page says that it is empty and which agents have it

### Requirement: The project that the owner saw

The app SHALL tell projects apart by the ID of the installation and the number of the project, and never by the name. It SHALL show details only if both are those that the live topic has for the open page. If only the revision of the details is older, it SHALL mark them as old and offer **Read again**.

Adding or removing an agent, changing the repository, closing, and cancelling an opening SHALL name the selected installation, by its state directory, and the number and revision that the owner saw. If the topic has another number or revision before the app sends, it SHALL send nothing and show the present project. If Macus answers that the project changed, the app SHALL do the same and wait for a new press. The revision of a project and that of a request MUST NOT be compared with each other.

#### Scenario: Details arrive after a replacement

- **WHEN** the owner opens the page of `shop`, and `shop` is closed and named again before its details arrive
- **THEN** the details are dropped, and the page does not show them for the new `shop`

#### Scenario: Closed and opened again

- **WHEN** the card to close `shop` is open, and `shop` is closed and opened again in a terminal, so it has the same number and a higher revision
- **THEN** a press on **Close project** closes nothing, and the card shows the present project

#### Scenario: Another project with the name

- **WHEN** a card is open for `shop`, and `shop` now has another number
- **THEN** the card says that another project has the name, and offers only **Close**

#### Scenario: Another store

- **WHEN** the topic reports another ID of the installation for the same state directory
- **THEN** the app drops all projects, details and cards of the earlier one, also if the numbers are the same

### Requirement: Changes that need a confirmation

For opening a project, adding an agent and changing the repository Macus has macOS ask, and “The owner confirms to Macus” of `macus-requests` SHALL hold, with "changed" in place of "approved". Removing an agent, closing a project and cancelling an opening SHALL need no confirmation and SHALL have no fingerprint on their button.

#### Scenario: Not set up

- **WHEN** the owner adds Codex to `shop`, and Macus reports `not_set_up`
- **THEN** Codex is not added, the card shows the command for a terminal, and the app does not run it

#### Scenario: Close without a key

- **WHEN** the confirmation is not set up and the owner closes `shop`
- **THEN** it is closed without a question of macOS

### Requirement: Open a project by hand

The heading **Projects** in the sidebar SHALL have a + with the name "Open a project" if Macus can open one. It SHALL open a card with one field for the repository and the agents that have access. The app SHALL refuse a link and anything that could contain a password, without repeating it. Macus SHALL decide about the address and the name.

#### Scenario: Open for an agent that can only look

- **WHEN** the owner opens a project for an agent that can only look
- **THEN** the card says that it can only look there, the project opens after the yes, and its page shows this agent and the details of the project before there is a container

#### Scenario: Link pasted

- **WHEN** the owner pastes a link with a token in it
- **THEN** the field says that only an address such as `acme/shop` works, nothing is sent, and the message does not have the link

#### Scenario: Repository that has a project

- **WHEN** Macus answers that the repository already has a project
- **THEN** the card names that project and leads to it, and nothing changed

#### Scenario: No agent has access

- **WHEN** no agent has access
- **THEN** the card says so and leads to **Connect an agent**

#### Scenario: Keyboard

- **WHEN** the owner moves through the sidebar with the arrow keys
- **THEN** the + is reached after the last page and before the first project

### Requirement: Add and remove an agent

The page SHALL offer to add each agent that has access to Macus and not to this project, and SHALL say first what it could then see. It SHALL offer to remove an agent, and say that its requests there end, its normal goes and the containers stay. Each SHALL need one confirmation for exactly this agent and project. The page SHALL show the new state only when Macus reports it.

#### Scenario: Add an agent

- **WHEN** the owner adds Codex to `shop`
- **THEN** the card names the containers that Codex could then see, and the open page lists Codex as waiting until Macus reports its access as confirmed, without a further press

#### Scenario: Remove an agent with a waiting request

- **WHEN** the owner removes Claude Code while its request waits
- **THEN** the card says that the request ends, and after the confirmation the request is gone everywhere

#### Scenario: Project of a folder

- **WHEN** Claude Code has the project of its folder `notes`, and the owner adds Codex to it
- **THEN** Codex gets this project, while a request of Codex for a folder `notes` of its own asks for another one

#### Scenario: Every agent has it

- **WHEN** every agent with access has the project
- **THEN** the page does not offer to add one

### Requirement: Change the repository

The owner SHALL be able to give a project another repository. The card SHALL say that the name, the containers and the agents stay.

#### Scenario: Renamed repository

- **WHEN** the owner changes `acme/shop` to `acme/webshop`
- **THEN** the project is still called `shop`, and the page shows the new repository after Macus reported it

### Requirement: Close a project

Closing SHALL need a confirmation that names the project and says that its containers stay and may go on using memory and disk, that agents can neither see nor delete them, that waiting requests end, and that the name stays with the repository. **Cancel** SHALL have the focus. The app MUST NOT delete anything.

#### Scenario: Close with containers

- **WHEN** the owner closes `shop`, which has two containers
- **THEN** both containers stay in the list of instances, and no agent has the project any more

#### Scenario: Closing is not confirmed

- **WHEN** Macus does not confirm the closing
- **THEN** the page says that it is not known, reads the project again and never shows it as closed before Macus does

### Requirement: Projects without a source

If Macus does not report projects of agents, the page of every project SHALL be as before, without the +, agents, limits or buttons for them. If it stops answering, the name, state and agents SHALL stay, marked as last known, the repository, limits, normals and use SHALL be dropped, and nothing can be changed.

#### Scenario: Macus stops answering

- **WHEN** the connection is lost while the page of `shop` is open
- **THEN** its agents are marked as last known, its limits and repository are gone, and every button that changes something is off
