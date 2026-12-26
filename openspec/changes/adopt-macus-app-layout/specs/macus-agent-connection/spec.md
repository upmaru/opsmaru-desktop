# Spec Delta

## MODIFIED Requirements

### Requirement: Connect the app before going on

After setup, and for an installation that Homebrew or another copy set up, the first run SHALL show Connect. It SHALL offer the existing enrollment, explain what it allows, and enable **Continue** only when the gateway accepted this app and sent its instances. It MUST NOT enroll the app without a press. The owner SHALL be able to leave without connecting.

#### Scenario: Not connected

- **WHEN** Connect opens and the app is not trusted with workloads
- **THEN** **Connect to workloads** is offered and **Continue** is disabled

#### Scenario: Connected

- **WHEN** the list of instances arrives
- **THEN** **Continue** is enabled and opens Ready

#### Scenario: Already connected

- **WHEN** a Homebrew installation already trusts this app
- **THEN** **Continue** is enabled without another enrollment

#### Scenario: Cannot connect

- **WHEN** the enrollment fails
- **THEN** the page gives the reason, **Continue** stays disabled and **Not Now** opens Now, which offers to connect

### Requirement: Ask Macus only on request

The app SHALL run its helper for agents when the owner opens Ready or presses a control there, as often as the owner does so. The only other run SHALL be one automatic `list` request in each launch, which reads which agents have access. The automatic request SHALL be sent only after Macus reported that it is ready, with the main window visible and no setup shown, and only if Ready was not opened before. It MUST change nothing and MUST NOT be repeated by itself, also after a failure. Requests SHALL run one at a time. An open Ready page MUST NOT run the helper. Leaving Ready MUST NOT stop a request that was sent, and its answer MUST NOT change the clipboard.

#### Scenario: Launch

- **WHEN** the owner opens the app on a Mac that is set up and Macus is ready
- **THEN** the helper runs once to read the access of the agents, and the sidebar shows the agents that have it

#### Scenario: Macus does not answer

- **WHEN** the owner opens the app and Macus never reports ready
- **THEN** no helper runs for agents

#### Scenario: The read fails

- **WHEN** the helper is missing, too old or gives no usable answer
- **THEN** the sidebar shows no agents, Settings says that the access is not known, nothing else changes and the app does not ask again by itself, but opening Ready or **Try Again** there asks again

#### Scenario: The owner opens Ready meanwhile

- **WHEN** the owner opens Ready while the read is under way
- **THEN** Ready uses its answer, and no second request is sent

#### Scenario: Leave while a token is issued

- **WHEN** the owner leaves Ready before Macus answers
- **THEN** the request finishes, the clipboard is not changed, and Ready shows the new access when it is opened again

### Requirement: Open Ready again

The app SHALL offer **Connect an Agent…** in its Help menu, on Now, in Find and in Settings, which opens Ready with the current access. Pressing an agent in the sidebar SHALL open Ready for that agent. Ready SHALL take the place of the page beside the sidebar, and the whole window only in the first run. Leaving it SHALL return to the page that was open, and a shell in an instance SHALL stay open. Nothing typed or pasted on Ready SHALL reach that shell. Quitting SHALL ask about the shell as it does on the instance page. Ready MUST NOT start, repeat or change a setup, and the menu item SHALL be disabled while the setup flow shows.

#### Scenario: From an instance

- **WHEN** the owner opens Ready while a shell is open and then presses **Done**
- **THEN** the instance is shown again with the same shell, the output that arrived meanwhile, and the focus in the terminal

#### Scenario: Keys on Ready

- **WHEN** the owner types, pastes or presses Control-C on Ready
- **THEN** the shell receives nothing

#### Scenario: Another page from Ready

- **WHEN** the owner chooses a page in the sidebar while Ready covers an instance with a used shell
- **THEN** the app asks about the shell first, and **Keep shell** leaves Ready open

#### Scenario: Quit from Ready

- **WHEN** the owner quits from Ready and has used the shell
- **THEN** the app asks about the shell over Ready, and **Keep shell** returns to Ready with the shell open

#### Scenario: The instance goes meanwhile

- **WHEN** the shell ends, the instance is removed or the app loses its access while Ready shows
- **THEN** Ready stays, and **Done** leads to a page that says what happened and has the focus
