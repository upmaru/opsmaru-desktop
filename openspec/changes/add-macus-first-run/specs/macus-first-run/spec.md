# Spec Delta

## Purpose

Take the owner from opening the app for the first time to a running Macus, without a terminal and without anything happening that they did not choose.

## ADDED Requirements

### Requirement: Decide from files what to show

At launch the Macus app SHALL decide from the files of the default state alone whether to show the first-run flow. It SHALL show a setup that is still going, failed or was interrupted, even when an endpoint is published. Without such a run it SHALL show Welcome when no endpoint is published, and no flow otherwise. Opening the app MUST NOT run a helper or write a file. A selection that is not the default state, Linux and design review MUST NOT read these files.

#### Scenario: Fresh Mac

- **WHEN** the owner opens the app on a Mac without Macus state
- **THEN** Welcome is shown, no program was run and no file or folder was created

#### Scenario: Setup is working

- **WHEN** an endpoint is published and the last run ended with success, or there is none
- **THEN** the app opens as before, without the flow

#### Scenario: First boot is still running

- **WHEN** the app opens while the endpoint is published and the run is still going
- **THEN** the app shows its progress

#### Scenario: Another state

- **WHEN** the app was opened for a state that is not the default one
- **THEN** no flow is shown

#### Scenario: Unreadable progress file

- **WHEN** the progress file is a link, belongs to another user, has no complete header or has a newer version
- **THEN** it does not count, and the endpoint alone decides

### Requirement: Check before setup

After **Get Started** the app SHALL inspect the installation with its bundled helper and, only when nothing or this copy is registered, ask that helper for its start plan. It SHALL show the download, processors, memory, disk, folder and steps from the plan before setup can start. It MUST NOT change anything before **Set Up**. A copy that is not in an accepted location SHALL get an explanation and no action.

#### Scenario: Review

- **WHEN** the owner presses **Get Started** and nothing is registered
- **THEN** the page shows the figures of the plan and **Set Up**, and nothing was changed

#### Scenario: Another installation

- **WHEN** Homebrew or another copy serves the default state
- **THEN** the app says which one, changes nothing and offers to continue without setup

#### Scenario: Missing copy

- **WHEN** the registered copy no longer exists
- **THEN** the app explains how to recover and offers no setup

#### Scenario: Incompatible helper

- **WHEN** the helper does not know a request or answers in an unknown version
- **THEN** the app says so, offers no setup and tries no other copy

#### Scenario: Setup finished elsewhere

- **WHEN** an endpoint is published while Welcome or the review is shown
- **THEN** the flow ends

### Requirement: Set up only on request

The app SHALL start setup only when the owner presses **Set Up** or **Try Again**, once for each press. Before each start it SHALL repeat the location check, the inspection and the plan. It MUST NOT start or repeat setup by itself, even when the outcome of an earlier run is unknown.

#### Scenario: Double press

- **WHEN** the owner presses **Set Up** twice
- **THEN** one setup starts

#### Scenario: Figures changed

- **WHEN** the plan differs from the one on the page when **Set Up** is pressed
- **THEN** the app shows the new figures and starts nothing until **Set Up** is pressed again

#### Scenario: Outcome unknown

- **WHEN** the app opens after a run that ended without a result
- **THEN** it says that setup was interrupted and starts nothing

### Requirement: Setup outlives the app

The app SHALL run its bundled `macus start` in its own session, with progress in `setup/progress.jsonl` and output in `setup/start.log` of the default state, both private to the user. Closing the window, quitting or a crash of the app MUST NOT stop it. While the flow is shown and on the next launch the app SHALL follow that file, and SHALL treat a run without a result as going only if the process with its ID also has its start time. It MUST NOT open Macus's private sockets.

#### Scenario: Quit during the download

- **WHEN** the owner quits during the download and opens the app again
- **THEN** the download went on, the app shows its current progress and started no program

#### Scenario: Process ID used again

- **WHEN** there is no result and the process with that ID started at another time
- **THEN** the app shows the run as interrupted

#### Scenario: Setup is already running

- **WHEN** a setup from another window or a terminal holds the lock
- **THEN** no second setup runs, and the app follows the run in the progress file if it is going or explains that setup could not start

#### Scenario: Failure before a progress file

- **WHEN** the helper ends before it could write its progress
- **THEN** the app says that setup could not start and gives the helper's message

### Requirement: Show progress

The app SHALL show an overall bar, an approximate time left, and each step with a plain explanation and its state: pending, active with elapsed time, complete with duration, already done or failed. It SHALL show bytes, speed and time left for the download, and the phase during the first boot. The bar MUST NOT move back within a run, and the time left MUST NOT reach zero while a step runs.

#### Scenario: Download

- **WHEN** 180 MB of 412 MB are downloaded
- **THEN** the download step shows a bar of its own, both sizes, the speed and the time left, and the overall bar advances

#### Scenario: Cached download

- **WHEN** the download is complete with the detail `cached`
- **THEN** the step shows "Already done" and counts as finished

#### Scenario: Slow step

- **WHEN** a step takes longer than usual
- **THEN** the time left grows, labelled as approximate

#### Scenario: Screen reader

- **WHEN** a step starts, setup fails or setup ends
- **THEN** it is announced once, and changes of numbers are not announced

### Requirement: Explain a failure and offer a retry

When setup fails or was interrupted, the app SHALL show the step and the last error, say that the disk and Incus data were kept, and say whether a finished download was kept or starts from the beginning. It SHALL offer **Try Again** and **Copy Diagnostics**, and also a way to continue when an endpoint is published. It SHALL leave the failure when the app is connected and the gateway reports the runtime ready.

#### Scenario: Download fails

- **WHEN** the connection is lost during the download
- **THEN** the page says that the download starts from the beginning on **Try Again**

#### Scenario: First boot fails

- **WHEN** the first boot fails after the download
- **THEN** its step is open with the error, finished steps are collapsed, and the page says that the download was kept

#### Scenario: Finished in a terminal

- **WHEN** the owner finished setup in a terminal after a failed run in the app, and the app is connected
- **THEN** the app shows Overview once the gateway reports the runtime ready

### Requirement: Diagnostics without secrets

**Copy Diagnostics** SHALL copy the runtime status and the last 200 lines of the start log, only when pressed. It MUST NOT send anything. It SHALL copy only known fields of the status, replace the home folder and mask values that look like secrets.

#### Scenario: Copy

- **WHEN** the owner presses **Copy Diagnostics**
- **THEN** the clipboard holds the status and the end of the log, and the page says to read it before sharing

#### Scenario: Something secret in the log

- **WHEN** the log holds a value that looks like a token or password
- **THEN** the copied text shows a mask in its place

#### Scenario: Status not available

- **WHEN** the runtime status cannot be read
- **THEN** the copied text says so and still holds the log
