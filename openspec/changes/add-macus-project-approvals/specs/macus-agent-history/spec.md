# Spec Delta

## Purpose

Show what agents asked for and how it ended.

## ADDED Requirements

### Requirement: Actions in History

If Macus reports what agents asked for, History SHALL offer **Actions** beside **Gateway requests**. Each line SHALL have the time, the agent, what it asked for, how it ended and one state with a word and an icon. Without that report History SHALL be as before, without a switch. An end that is not known SHALL be called that. An approval SHALL be called the owner's only if the owner gave it. The page SHALL say that it holds requests of agents and not everything that happens on the Mac.

#### Scenario: Denied and refused

- **WHEN** the owner denied one container and another one found no room
- **THEN** the first is **Denied**, the second is **Refused**, and only the first says that the owner answered

#### Scenario: New entry while the list is open

- **WHEN** a request ends while **Actions** is open
- **THEN** the page says that there is more and offers **Read again**

#### Scenario: Switch keeps the filter

- **WHEN** the owner switches between the two lists with a filter
- **THEN** each list keeps its own filter and selection

#### Scenario: Gap

- **WHEN** Macus reports that earlier entries are missing
- **THEN** the list says where, and does not look complete

### Requirement: Refused without a question

A request that was refused for lack of room SHALL have a line that says so and that nobody was asked. It MUST NOT be counted as waiting, open a card or be announced as a request. Its details SHALL say what helps. They SHALL show what was wanted and what was left only if Macus reports both, and the app MUST NOT work these amounts out.

#### Scenario: With amounts

- **WHEN** Macus reports that Claude Code wanted 4 GiB of memory and 2 GiB were left
- **THEN** the line has both amounts and "Nobody was asked", and the details lead to the memory settings only if the app has them

#### Scenario: Without amounts

- **WHEN** Macus reports only that there was no room
- **THEN** the line says that, without a number
