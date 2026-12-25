# Spec Delta

## MODIFIED Requirements

### Requirement: Window layout

Each page SHALL have one header with the appearance selector. On every page except Now, the header SHALL also show the page's title and the local workspace and target context. Now SHALL show its heading and host with its content, because they need the full width. The header SHALL share the surface of the content, and the workspace MUST NOT add a separate title strip or status bar. The sidebar SHALL fill the height of the window and keep the local device and its connection status at the bottom. The app MUST leave window corners and window buttons to macOS or the Linux window manager.

#### Scenario: Move the macOS window

- **WHEN** the owner drags or double-clicks an empty part of the header on macOS
- **THEN** the window moves or follows the system's double-click setting, and the controls in the header still work

#### Scenario: Connection changes

- **WHEN** the connection is lost while a page is open
- **THEN** the sidebar shows the new status beside the local device, and the header, or the content on Now, marks a retained target as last known
- **AND** the header keeps its height

#### Scenario: Compositor draws the corners

- **WHEN** the window opens on Linux with square or rounded corners set by the compositor
- **THEN** the content fills the window to that shape, and the app adds no radius of its own

#### Scenario: Long target in the smallest window

- **WHEN** a long target name is shown at 800 by 540 logical pixels
- **THEN** the title and selector remain visible, and the full name is available in Workspace, or on Now itself, and to assistive technology

### Requirement: One meaning for each status color

The workspace SHALL show a lost connection with retained facts as stale, and offline, denied, incompatible and outdated as failed. Connecting SHALL be in progress. Missing setup and an unavailable adapter SHALL be neutral. On Macus, connected SHALL be healthy whatever the service health. On Omacus, one status SHALL combine the connection and the health. A connected service SHALL be healthy when it reports ready, in progress when it reports starting and failed when it reports failed. While the client checks again after it ended the connection itself, the status SHALL be in progress. Every status MUST show text and an icon with its color. The color reserved for approvals MUST NOT appear for any of these states.

#### Scenario: Service unreachable

- **WHEN** the selected service is offline and no facts are retained
- **THEN** the workspace shows Offline as failed, with its icon and explanation

#### Scenario: Connection lost after a verified reading

- **WHEN** a verified installation loses its connection
- **THEN** the workspace shows the lost connection as stale, and keeps the target and health labeled as last known

#### Scenario: Setup required

- **WHEN** no service is configured or the build has no adapter
- **THEN** the workspace shows the specific condition as neutral and does not suggest progress or failure

#### Scenario: Connected service has failed on Omacus

- **WHEN** the connection to Omacus works and the service reports `failed`
- **THEN** the workspace shows one failed status and no healthy one

#### Scenario: Connected service has failed on Macus

- **WHEN** the connection to Macus works and its health is failed
- **THEN** Connected stays healthy and the separate health reading says Failed, as before

### Requirement: Product mark

The sidebar SHALL show the flat Upmaru mark beside the product name on both platforms. When the Omacus sidebar is folded, it SHALL show the mark alone. The mark MUST keep its colors in both appearances. Assistive technology SHALL read the product name once and skip the mark, folded or not.

#### Scenario: Identify the product

- **WHEN** an owner opens Macus or Omacus in either appearance
- **THEN** the sidebar shows the unaltered mark and the product name, and a screen reader announces only the name

#### Scenario: Folded sidebar

- **WHEN** the Omacus sidebar folds in a narrow window
- **THEN** the mark remains and a screen reader still announces the product name once

### Requirement: Open page in the sidebar

The sidebar SHALL mark the open page with a neutral fill and a heavier label, without a bar or an accent color. When the Omacus sidebar is folded and has no labels, a neutral outline with at least 3:1 contrast SHALL mark the open page in addition to the fill, and it MUST stay distinct from the focus ring. A label MUST have at least 4.5:1 contrast on the solid and the frosted sidebar over light and dark backdrops. Assistive technology SHALL still be told which page is open.

#### Scenario: Open a page

- **WHEN** the owner opens another page in either appearance
- **THEN** its label becomes heavier on a neutral fill, the previous page returns to normal, and only the new page is announced as open

#### Scenario: Open page without labels

- **WHEN** the Omacus sidebar is folded
- **THEN** the outline identifies the open page without relying on the fill, and keyboard focus adds its own ring
