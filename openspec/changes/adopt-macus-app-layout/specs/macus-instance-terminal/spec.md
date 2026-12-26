# Spec Delta

## MODIFIED Requirements

### Requirement: A shell ends with its page

A shell SHALL end when the owner leaves the instance, selects another installation, quits the app or loses access to workloads. Changing between the tabs of the page or hiding the window MUST NOT end it. While the window is hidden, the menu SHALL say that a shell is open. If the owner has typed or pasted into an open shell, the app SHALL ask before an action of theirs inside the app ends it, whether in the page, sidebar, title bar, Find, a menu or Settings, and keeping the shell SHALL be the default.

#### Scenario: Leave after typing

- **WHEN** the owner has typed into an open shell and goes back to the project page
- **THEN** the app asks, and the shell and the page stay unless the owner chooses **End shell**

#### Scenario: Leave an unused shell

- **WHEN** the owner opened a shell, typed nothing and opens another page
- **THEN** the shell ends without a question

#### Scenario: Leave through Find

- **WHEN** the owner has typed into an open shell and chooses another instance in Find
- **THEN** Find closes, the app asks, and **Keep shell** leaves the page, the shell and its focus as they were

#### Scenario: Open terminal from the panel

- **WHEN** the owner presses **Open terminal** in the details panel
- **THEN** the terminal of the instance page opens with focus on **Open shell**, and no shell starts before that is pressed

#### Scenario: Window hidden

- **WHEN** the owner closes the window while Macus stays in the menu bar and a program runs in the shell
- **THEN** the program continues, the menu says that a shell is open, and the shell is there when the window is shown again

#### Scenario: Access removed

- **WHEN** the owner removes the app's certificate while a shell is open
- **THEN** the shell ends within 5 seconds, its text is dropped and Now explains that access was removed
