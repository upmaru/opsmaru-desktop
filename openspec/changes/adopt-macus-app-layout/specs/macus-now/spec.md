# Spec Delta

## Purpose

Say on one page what is true on this Mac, and lead to everything else.

## ADDED Requirements

### Requirement: One true heading

Now SHALL say in one heading and one sentence whether Macus works and what the owner can do. It SHALL have at most one main button. It MUST NOT say that nothing needs the owner, that nobody is working or that an agent is doing something, because the app does not know that.

#### Scenario: Ready with instances

- **WHEN** Macus is ready and four of five instances are running
- **THEN** the heading is "Macus is ready", and the sentence gives both numbers

#### Scenario: Ready without instances

- **WHEN** a current list is empty
- **THEN** the heading is "Nothing here yet", and the page offers **Create instance** and **Connect an agent**

#### Scenario: Not connected to workloads

- **WHEN** Macus is ready and the app has no access to workloads
- **THEN** the page offers **Connect to workloads** and says what that allows and how to undo it, before it is pressed

#### Scenario: Attempt failed

- **WHEN** an attempt to connect to workloads fails
- **THEN** the page gives the reason that the app gives today for that failure

#### Scenario: Not ready

- **WHEN** Macus is starting, stopped, failed, denied, incompatible, outdated or not set up
- **THEN** the heading names that state, and no instance is shown as current

### Requirement: Macus does not answer

After a lost connection, Now SHALL keep the last known instances, mark every state as last known with the time the connection was lost, and grey the picture and lists. It SHALL say that work may still be going on. **Try Again** SHALL try the connection at once and MUST NOT start, stop or change anything.

#### Scenario: Connection lost

- **WHEN** the connection is lost at 10:48
- **THEN** the heading is "Macus isn't answering", a running instance reads "Running at 10:48" with an icon, and **Try Again** is offered

#### Scenario: Try again

- **WHEN** the owner presses **Try Again** ten times quickly
- **THEN** one attempt runs at a time, and a verified answer makes the page current

#### Scenario: Never answered

- **WHEN** Macus has not answered since the app was opened
- **THEN** the page shows the reason without instances and without a time

### Requirement: Ring picture

Now SHALL show this Mac's Linux system as a ring with its instances inside and the agents that have access outside. It SHALL show up to five instances and up to three agents. When Now opens, running instances SHALL get the first places, then the order of the list SHALL decide. An instance SHALL keep its place while Now is open. With more, a label SHALL give the number of the others and lead to the list. The picture MUST show only instances of the list and agents with access. It MUST NOT draw a line that suggests use or traffic.

#### Scenario: Seventeen instances

- **WHEN** Now opens with seventeen instances, three of them running
- **THEN** the three running ones and two others are in the ring, and a label says "12 more"

#### Scenario: Agent access is not known

- **WHEN** the app could not read the access of the agents
- **THEN** no agent is drawn, and nothing claims that there is none

#### Scenario: Instance starts elsewhere

- **WHEN** a stopped instance in the ring is started with another client
- **THEN** its picture and state change in place, and the other instances stay where they are

#### Scenario: Small window

- **WHEN** the main window is 800 by 540 logical pixels
- **THEN** the picture has no name labels, the orb is at least 96 pixels wide, and the lists below name everything

### Requirement: Lists on Now

Below the picture, Now SHALL list every instance with its project and state, and every agent with its access. Each row SHALL open a small panel with the facts of the list and a way to go on. The lists SHALL work with the keyboard and assistive technology. The picture SHALL be one image with a summary for a screen reader and SHALL NOT take a Tab stop. The small panel MUST NOT start a reading of the instance.

#### Scenario: Keyboard

- **WHEN** the owner reaches a row with Tab and the arrow keys and presses Return
- **THEN** the small panel opens with focus inside, Escape closes it, and focus returns to the row

#### Scenario: Pointer in the picture

- **WHEN** the owner clicks an instance in the picture
- **THEN** the same small panel opens beside it and stays inside the window

#### Scenario: Instance deleted with its panel open

- **WHEN** the instance of the open small panel is deleted
- **THEN** the panel closes, and focus moves to the list

### Requirement: Notices on Now

Now SHALL show a refused location, an upgrade with its restrictions, why the owner was brought back to Now, and the progress and result of an action or a creation, each as one line with a way to go on where there is one. A notice MUST NOT cover the heading or a list.

#### Scenario: Creation goes on

- **WHEN** the owner opens Now while an image is downloaded for a new instance
- **THEN** one line shows the name and progress and leads to the page of `default`
