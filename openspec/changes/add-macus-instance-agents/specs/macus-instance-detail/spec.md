# Spec Delta

## Purpose

Allow the working directory of a recognized coding agent to be shown without selecting its process.

## MODIFIED Requirements

### Requirement: Private process details

Command lines SHALL be shown only for the process the owner selected. Working directories SHALL be shown only for that process and, with values that look like secrets hidden, for each process shown as a coding agent. They MUST NOT appear in the process tree, in announcements, in logs, errors or diagnostic output, or in any file the app writes. The app SHALL keep only the latest reading and drop it when the view closes. Fixtures, review data and recorded evidence MUST NOT contain process data from a real instance, except from processes a test started itself.

#### Scenario: Secret in an argument

- **WHEN** a process was started with a password in its arguments and is not selected
- **THEN** neither the view nor its accessible text contains the password

#### Scenario: Folder of a process that is not an agent

- **WHEN** a process is neither selected nor shown as a coding agent
- **THEN** neither the view nor its accessible text contains its working directory

#### Scenario: Failure while reading

- **WHEN** a message that contains arguments is malformed or the connection fails
- **THEN** the reported error contains no argument, working directory or part of the message

#### Scenario: Command line cut by the server

- **WHEN** the selected command line reaches the length that Macus sends at most
- **THEN** the view says that it may be cut
