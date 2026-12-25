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
