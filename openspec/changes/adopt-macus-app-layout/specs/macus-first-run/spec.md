# Spec Delta

## MODIFIED Requirements

### Requirement: Decide from files what to show

At launch the Macus app SHALL decide from the files of the default state alone whether to show the first-run flow. It SHALL show a setup that is still going, failed or was interrupted, even when an endpoint is published. Without such a run it SHALL show Welcome when no endpoint is published, and no flow otherwise. This decision and the pages of the flow MUST NOT run a helper or write a file before the owner presses a button. A selection that is not the default state, Linux and design review MUST NOT read these files.

#### Scenario: Fresh Mac

- **WHEN** the owner opens the app on a Mac without Macus state
- **THEN** Welcome is shown, no program was run and no file or folder was created

#### Scenario: Setup is working

- **WHEN** an endpoint is published and the last run ended with success, or there is none
- **THEN** the app opens on Now, without the flow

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

After **Set up this Mac** on Welcome the app SHALL inspect the installation with its bundled helper and, only when nothing or this copy is registered, ask that helper for its start plan. It SHALL show the download, processors, memory, disk, folder and steps from the plan before setup can start, without another press and without a picture taking their place. It MUST NOT change anything before **Set Up**. A copy that is not in an accepted location SHALL get an explanation and no action.

#### Scenario: Review

- **WHEN** the owner presses **Set up this Mac** and nothing is registered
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

### Requirement: Show progress

The app SHALL show an overall bar, an approximate time left, the step that runs with a plain explanation, and five marks that group the steps: Downloaded, Checked, Disk ready, Starting and Gate. **Show all steps** SHALL list every step with its explanation and its state: pending, active with elapsed time, complete with duration, already done or failed. It SHALL show bytes, speed and time left for the download, and the phase during the first boot. The bar MUST NOT move back within a run, and the time left MUST NOT reach zero while a step runs.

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

#### Scenario: Marks follow the steps

- **WHEN** a mark stands for more than one step
- **THEN** it is complete only when all of them are, and it shows a failure when one of them failed

### Requirement: Explain a failure and offer a retry

When setup fails or was interrupted, the app SHALL open the list of all steps, show the failed step and the last error, say that the disk and Incus data were kept, and say whether a finished download was kept or starts from the beginning. It SHALL offer **Try Again** and **Copy Diagnostics**, and also a way to continue when an endpoint is published. It SHALL leave the failure when the app is connected and the gateway reports the runtime ready.

#### Scenario: Download fails

- **WHEN** the connection is lost during the download
- **THEN** the page says that the download starts from the beginning on **Try Again**

#### Scenario: First boot fails

- **WHEN** the first boot fails after the download
- **THEN** its step is open with the error, finished steps are collapsed, and the page says that the download was kept

#### Scenario: Finished in a terminal

- **WHEN** the owner finished setup in a terminal after a failed run in the app, and the app is connected
- **THEN** the app shows Now once the gateway reports the runtime ready
