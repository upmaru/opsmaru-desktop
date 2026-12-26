# Spec Delta

## MODIFIED Requirements

### Requirement: Restrict the helper to the enclosing application

The macOS desktop SHALL execute only its own `Contents/Helpers/macus` for an explicit, supported request. It MUST NOT accept an alternate executable, arbitrary command or shell expression. Every request SHALL target the default state, except that issuing and revoking the app's own enrollment token and adding, listing and removing the access of an agent SHALL target the state the app is observing. Observation, Linux and design review MUST NOT initiate helper operations.

#### Scenario: Another installation is first on PATH

- **WHEN** a valid bundle requests a default-state operation with another copy of Macus on PATH and environment variables selecting a different state
- **THEN** only the enclosing helper receives the fixed arguments and the request targets the default state

#### Scenario: A different state is selected

- **WHEN** setup, removal, recovery or inspection is requested while the app is observing a non-default state
- **THEN** the adapter rejects the request without launching a child or changing the default runtime

#### Scenario: Enrollment token for the observed state

- **WHEN** the owner connects to workloads while the app is observing a non-default state
- **THEN** the token is issued by that state's server, and the default state is neither read nor changed

#### Scenario: Agent access for the observed state

- **WHEN** the owner gives an agent access while the app is observing a non-default state
- **THEN** that state's server issues the token into that state's folder, and the default state is neither read nor changed

#### Scenario: A helper cannot be trusted

- **WHEN** the executable is outside the expected layout, missing, non-executable, redirected by a link or replaced during validation
- **THEN** the adapter refuses before foreign code runs, makes no fallback attempt and keeps observation available

#### Scenario: Opening the app

- **WHEN** a window opens or an observation reconnects
- **THEN** no helper runs and no runtime action is inferred

## ADDED Requirements

### Requirement: Request only the agreed access for an agent

The adapter SHALL add, list and remove the access of Claude Code, Codex and one entry for other MCP clients, each under a fixed name. A caller SHALL choose only the agent and one of two accesses: look only, with `runtime.read` and `incus.read`, or changes allowed, with `incus.write` and `incus.exec` as well. The adapter MUST NOT accept a scope, name, expiry or path as text, and MUST refuse a reply whose agent, token file, bridge command or scopes are not the ones expected. It MUST NOT return, log or show a token, its ID or a text of the reply.

#### Scenario: Look only

- **WHEN** the owner gives Claude Code access without allowing changes
- **THEN** the helper is asked to add `claude` without `--allow-changes`, and the reply counts only if its scopes are exactly `runtime.read` and `incus.read`

#### Scenario: More than was asked for

- **WHEN** a reply names another scope, such as `runtime.write` or `incus.delete`
- **THEN** the adapter reports an incompatible helper and no access is shown

#### Scenario: Clients from the command line

- **WHEN** the list has clients that the owner added with other names
- **THEN** they are ignored, and the three agents are reported as usual

#### Scenario: Older Macus

- **WHEN** the helper or the running server does not know agent clients
- **THEN** the adapter says which of the two it is, and nothing was changed

#### Scenario: Slow server

- **WHEN** the server takes as long as the helper allows
- **THEN** the adapter waits for the helper's own answer, so that no token is left behind by stopping it halfway
