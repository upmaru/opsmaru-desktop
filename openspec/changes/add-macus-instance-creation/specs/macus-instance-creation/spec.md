# Spec Delta

## Purpose

Let the owner create one instance on purpose, know where its image comes from, and always know what happened.

## ADDED Requirements

### Requirement: Create from a short form

The Instances page SHALL offer **Create instance**, also when there are no instances. The form SHALL ask only for a name, container or virtual machine, and one of the images in the app. It SHALL start with a free name, a container and one image already chosen. It SHALL accept only names that Incus accepts, and say what is wrong with another.

#### Scenario: First instance

- **WHEN** the list is current and empty, and the owner chooses **Create instance** and then **Create and start**
- **THEN** one container with the suggested name is requested from the first image

#### Scenario: Name not allowed

- **WHEN** the owner types a name that has a capital letter, starts with a digit, ends with a hyphen or is taken in the project `default`
- **THEN** the form says why and cannot be sent

#### Scenario: No nested virtualization

- **WHEN** Incus does not report that it can run virtual machines
- **THEN** that choice is disabled with the reason, and containers can be created

### Requirement: Show everything before the click

Before the owner can send the form, it SHALL show the name, type, image, the server it comes from, that Macus may download it, the disk size, the CPU and memory limits that will apply, the project, and the name of any other device or setting that the default profile adds besides its disk and network. A CPU or memory limit in the default profile SHALL apply to both types, and the app MUST NOT override it. Only **Create and start** SHALL send it. That button SHALL have no shortcut, and Enter in another field MUST NOT send the form.

#### Scenario: Enter in the name

- **WHEN** the owner presses Enter in the name field
- **THEN** nothing is sent

#### Scenario: Profile with a shared folder

- **WHEN** the default profile adds a disk called `projects`
- **THEN** the form names it before the owner can send

#### Scenario: Limit in the profile

- **WHEN** the default profile sets `limits.memory` to 2GiB
- **THEN** the form shows 2GiB for a container and for a virtual machine, and the request leaves that limit to the profile

#### Scenario: Cancelled

- **WHEN** the owner chooses **Cancel** or leaves the form
- **THEN** nothing is sent and the form is forgotten

### Requirement: Fixed image source

The app SHALL offer images from one HTTPS server that is built into it. It MUST NOT take a server, image or protocol from the owner's typing, a reply or a setting. Each click SHALL approve the source for that one instance only. The app MUST NOT approve a source for agents or other clients, and MUST NOT connect to the image server itself.

#### Scenario: Agent after the first creation

- **WHEN** the owner has created an instance from the form
- **THEN** the image sources approved for agents in Macus are as they were before

#### Scenario: Image gone from the server

- **WHEN** the server no longer has the chosen image
- **THEN** the page says that the instance was not created and shows the message from Incus, and no other image or server is tried

### Requirement: Check before sending

The app SHALL read the default profile, the free space and whether the name is free just before it sends the request. It MUST NOT send it if a read fails, the name is taken, the free space is smaller than the new disk, or the profile is not the one that the form was filled from. It MUST NOT send it while the list is not current, access is missing or another creation runs.

The comparison SHALL cover the whole profile, including values that the form does not show. If the app cannot tell whether the profile is the same, it SHALL treat it as not read. The app MUST NOT show, log or save such a value, or anything that a guess of it could be checked with.

#### Scenario: Not enough space

- **WHEN** 3 GiB are free and the new container needs 5 GiB
- **THEN** the form says both numbers and cannot be sent

#### Scenario: Name taken meanwhile

- **WHEN** another client creates an instance with that name while the form is open and the list did not report it
- **THEN** the read finds it, nothing is sent, and the form asks for another name

#### Scenario: Profile changed meanwhile

- **WHEN** the default profile gets another device, setting or limit after the form was opened
- **THEN** nothing is sent, and the form shows what is new and waits for another click

#### Scenario: Change that the form does not show

- **WHEN** the source of a disk, the pool of the root disk or the only network of the default profile changes after the form was opened, and all names stay the same
- **THEN** nothing is sent, the form says that the default profile has changed without giving the value, and only another click sends one request, for the profile as it is now

#### Scenario: Profile without a revision

- **WHEN** the reply with the profile does not carry one strong ETag
- **THEN** the profile counts as not read and nothing is sent

### Requirement: One request with a mark

The app SHALL send one creation request for each click, to the native Incus API of the selected installation, in the project `default`, with its own certificate over a pinned connection. The request SHALL ask Incus to download, create and start in one operation, and SHALL carry a new random mark that is stored on the instance. It MUST NOT include the owner-local credential. Once any part of it has been written, the app MUST NOT send it again without a new click.

#### Scenario: Double click

- **WHEN** the owner clicks **Create and start** twice quickly
- **THEN** one request is sent

#### Scenario: Not sent

- **WHEN** the connection fails before any part of the request is written
- **THEN** the form says that nothing was sent and keeps its entries

#### Scenario: Refused

- **WHEN** Macus or Incus answers with a 4xx status
- **THEN** the form says that nothing was created and shows the reason

### Requirement: Follow a long download

The app SHALL follow an accepted creation as long as Macus reports that it runs. It SHALL show the progress of the download when Incus gives one, and otherwise that it is under way without a number. The rest of the app SHALL stay usable. Following SHALL continue when the owner leaves the page or hides the window. Until it ends, the app SHALL offer no action or shell for the new instance. It MUST NOT keep anything from the operations of other clients. It SHALL announce each step once and no percentages.

#### Scenario: Slow connection

- **WHEN** the download takes 40 minutes
- **THEN** the page shows its progress until the end and does not call it failed

#### Scenario: Download stands still

- **WHEN** the percentage has not changed for 2 minutes
- **THEN** the page says so and goes on following

#### Scenario: Other work meanwhile

- **WHEN** an image is being downloaded
- **THEN** the owner can stop another instance, and cannot start a second creation

#### Scenario: Progress lost

- **WHEN** the event stream ends or its text cannot be read
- **THEN** the page shows no number, and the result is still found

#### Scenario: App quits

- **WHEN** the owner quits during the download
- **THEN** Macus goes on, and the next launch sends nothing and shows the instance once it is in the list

#### Scenario: Another installation

- **WHEN** the owner chooses another installation during the download
- **THEN** the result is shown as unknown for the installation selected before, and nothing is sent to the other one

### Requirement: Say what became of it

At the end the page SHALL tell apart created and started, created but not started, not created, and unknown. It SHALL claim an instance as its own only if a successful operation or the mark shows it. After success it SHALL offer to open the instance and MUST NOT open it by itself. After a failure it SHALL offer the form with the same entries. Messages from Incus SHALL be shown on screen only and MUST NOT be logged or announced.

#### Scenario: Success

- **WHEN** the operation succeeds
- **THEN** the page says that the instance was created and started, and offers to open it

#### Scenario: Start failed

- **WHEN** the operation fails and the instance exists with this request's mark
- **THEN** the page says that it was created but did not start, and its page offers **Start**

#### Scenario: Download failed

- **WHEN** the operation fails and there is no such instance
- **THEN** the page says that it was not created, shows the message, and offers the form again

### Requirement: Unknown is found out by reading

If the answer or the end of the operation is lost, the app MUST NOT send the request again. It SHALL read the running operations and then the instance, and use the mark to decide whether this request made the instance. If that does not settle it, the page SHALL say that the result is not known.

#### Scenario: Answer lost, instance made

- **WHEN** the connection ends after the request was written, and Incus later shows the instance with this request's mark
- **THEN** the page says that the instance exists and that the app did not see the end, and one request was sent

#### Scenario: Answer lost, still running

- **WHEN** the answer was lost and an operation that creates an instance with that name is running
- **THEN** the app follows that operation, and the mark decides at its end

#### Scenario: Made by someone else

- **WHEN** Incus shows an instance with that name and without this request's mark
- **THEN** the page says that this request created nothing and does not offer that instance as its result

#### Scenario: Nothing found

- **WHEN** Incus shows neither an instance with that name nor an operation that creates one, also 15 seconds later
- **THEN** the page says so, says that nothing was sent again, and offers the form with the same name

### Requirement: Creation on macOS Macus only

Only the macOS Macus app SHALL contain the creation request. Design review SHALL show the form, progress and results with invented data only and send nothing.

#### Scenario: Linux and review builds

- **WHEN** the Linux app or design review is built
- **THEN** it contains no code that creates an instance
