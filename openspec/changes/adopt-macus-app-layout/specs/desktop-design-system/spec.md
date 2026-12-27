# Spec Delta

## MODIFIED Requirements

### Requirement: Session appearance

The desktop SHALL offer System, Light and Dark through a keyboard-accessible appearance control. On Macus the control SHALL be in Settings and MUST NOT be on a page. On Omacus it SHALL stay in the header. The choice SHALL apply to every window of the app. Each launch SHALL start in System. Repainting for appearance MUST preserve the current workspace, observation subscriptions, focus, filters, selection and scroll position.

#### Scenario: Follow the desktop

- **WHEN** the operating system changes appearance while System is selected
- **THEN** the open workspace and its controls adopt the new palette together without reconnecting or resetting the view

#### Scenario: Hold an override

- **WHEN** the owner chooses Dark or Light and the system appearance changes
- **THEN** the chosen appearance remains in effect until the owner returns to System or quits
- **AND** returning to System immediately reflects the current system appearance

#### Scenario: No usable platform theme

- **WHEN** the platform cannot supply an appearance or a supplied palette fails contrast checks
- **THEN** the workspace uses the built-in palette for the effective mode, defaulting to light when unknown, and both explicit choices remain usable without a plugin

### Requirement: Accessible shared controls

The workspace SHALL use consistent navigation, grouped facts, typography and state indicators in both appearances. Text MUST have at least 4.5:1 contrast against its actual background. Focus and meaningful non-text indicators MUST have at least 3:1 contrast against adjacent colors. Controls SHALL expose accessible names, roles, states and visible keyboard focus.

The macOS workspace sidebar SHALL use the same frosted material up to the window edge in both appearances. On Macus, the page behind setup and the title area of Settings SHALL use it too. Every other content pane MUST remain opaque. Each of these surfaces MUST fall back to a solid one when the platform lacks native blur or requests reduced transparency or increased contrast at launch.

#### Scenario: Change appearance with the sidebar visible

- **WHEN** the owner switches between Light and Dark on macOS with transparency enabled
- **THEN** the navigation and the area behind the native window controls use the same tint over native blur, with readable labels and visible focus on bright and dark backdrops

#### Scenario: Use solid navigation

- **WHEN** the app starts on Linux or with Reduce Transparency or Increase Contrast enabled on macOS
- **THEN** the sidebar uses the solid sidebar color for the current appearance

#### Scenario: Narrow window with a long target

- **WHEN** an owner navigates at 800 by 540 logical pixels with a long installation or target name
- **THEN** navigation and status remain reachable without overlap, appearance is reachable in the header on Omacus and in Settings on Macus, and the full identity is available by keyboard and to assistive technology

#### Scenario: Distinguish selection from focus

- **WHEN** the selected page or request retains selection while focus moves to another control
- **THEN** the focus indicator follows the control, selection stays identifiable without color, and keyboard activation performs the same action as a click

### Requirement: Authorized history presentation

The Macus workspace SHALL provide a searchable virtualized list of requests with explicit source and loss indicators. The list SHALL show the newest request first. The record itself MUST keep its bounds and order, and the search and the owner checks MUST stay as they are. A note about lost records MUST say that they are earlier in time, because earlier requests are below. An empty result MUST be distinguishable from a pending check, unsafe source or denied access.

#### Scenario: Saved records and live handoff

- **WHEN** the adapter supplies authorized saved records offline and later catches up with the live stream
- **THEN** the table labels each source phase, shows declared gaps and retains the selected request by ID while it remains in the results

#### Scenario: New requests arrive

- **WHEN** new requests arrive while the list is at the top
- **THEN** they appear above the others and the list stays at the top
- **AND** if the owner has scrolled down, the requests in view do not move

#### Scenario: Move through the list

- **WHEN** the owner uses the arrow keys, Home or End
- **THEN** the selection and its spoken position follow the order on the screen, where the newest request is the first

#### Scenario: Repaint during filtering

- **WHEN** the system appearance changes while the owner filters up to 50,000 retained requests
- **THEN** the workspace keeps the query, focus and visible position, renders only the visible range plus a bounded buffer and preserves selection by ID if the request still matches

#### Scenario: Filter without matches

- **WHEN** a completed search of permitted records has no matches
- **THEN** the table displays a no-match message, keeps the search accessible and lets Escape clear it before another Escape returns to Now

#### Scenario: Loss of access during search

- **WHEN** ownership becomes unsafe, access is denied or the observation identity changes during filtering
- **THEN** the affected rows, selection and search state clear immediately, including accessible content
- **AND** a delayed search cannot restore them or obscure the new access state

### Requirement: Offline component gallery

The labeled design review executable SHALL show the shared controls and workspace views with deterministic synthetic inputs in both appearances. It MUST remain isolated from live adapters and credentials. Production MUST exclude the gallery, scenario controls and sample data.

#### Scenario: Compare the same state

- **WHEN** a reviewer switches appearance in the gallery, on a page or in Settings, in any reviewed state
- **THEN** the same example remains visible with its sample label, using the production presentation components

#### Scenario: No installation

- **WHEN** the reviewer opens the gallery without a network or local installation
- **THEN** the controls, failure cases, graph inspector and 50,000-row log exercise remain available without service discovery or product state access

### Requirement: Trustworthy status presentation

Now and Settings on Macus, and Now on Omacus, SHALL distinguish the health of the service from the state of the connection and show whether the status is current, with visible text and accessible state changes. The workspace MUST show only supported actions and identify the selected installation independently of any verified target.

#### Scenario: Interrupted service

- **WHEN** a previously ready service loses its connection
- **THEN** these views mark retained health as last known, explain the interruption and announce the change
- **AND** only a fresh authenticated snapshot restores current status

#### Scenario: No verified response

- **WHEN** setup is missing, the service starts offline, the adapter is unavailable or the protocol is incompatible
- **THEN** the view identifies the specific condition and shows no invented target or healthy reading

#### Scenario: Status-only product

- **WHEN** the product supports only status observation
- **THEN** its status view is available without history shortcuts, VM controls or implied access to other capabilities
