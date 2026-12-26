# Spec Delta

## ADDED Requirements

### Requirement: Match the approved design

Every visible change to the Macus app SHALL be compared with the approved design before it is accepted, in Light and Dark at 1280 by 820 logical pixels first, and also at 960 by 640 and 800 by 540. The content of setup SHALL be compared with its approved page of 880 by 640, and Settings in its own window at 720 by 640 and 600 by 480. Its pull request SHALL list each difference with the reason. A screen or part that the design does not cover MUST have its look agreed with the owner before it is built.

#### Scenario: Page differs from its screen

- **WHEN** a pull request changes a page and the page differs from its approved screen
- **THEN** the pull request names the screen in words, shows the pictures and gives a reason for each difference

#### Scenario: Part without a design

- **WHEN** a new feature needs a part that no approved screen shows
- **THEN** the owner sees and agrees its look before code for it is merged

### Requirement: Pictures and orb

Large illustrations SHALL ship as ready-made pictures, one for each appearance. The app SHALL draw the orb only at 96 logical pixels or more and only once in a window. A picture MUST NOT carry a fact that text does not give, and MUST NOT show the logo of another company or suggest what software an instance runs. Pictures and the orb MUST NOT move by themselves. Together the files SHALL stay below 4 MB.

#### Scenario: Change appearance

- **WHEN** the owner switches between Light and Dark with a picture in view
- **THEN** the picture for that appearance replaces the other in the same place and size

#### Scenario: Picture cannot be read

- **WHEN** a picture fails to decode
- **THEN** the page keeps its text, lists and controls, and works without the picture

#### Scenario: Idle window

- **WHEN** nothing changes for a minute while Now is visible
- **THEN** the app draws no new frame for a picture or the orb

## MODIFIED Requirements

### Requirement: Window layout

On Omacus, each page SHALL have one header with the appearance selector. On every page except Now, that header SHALL also show the page's title and the local workspace and target context, and Now SHALL show its heading and host with its content. On Macus, each page SHALL have one title bar as `macus-app-frame` defines it, without an appearance selector, and Settings SHALL show the target. The header or title bar SHALL share the surface of the content, and the workspace MUST NOT add a separate title strip or status bar. The sidebar SHALL fill the height of the window and keep the local device and its status at the bottom. The app MUST leave window corners and window buttons to macOS or the Linux window manager.

#### Scenario: Move the macOS window

- **WHEN** the owner drags or double-clicks an empty part of the title bar on macOS
- **THEN** the window moves or follows the system's double-click setting, and the controls in the title bar still work

#### Scenario: Connection changes

- **WHEN** the connection is lost while a page is open
- **THEN** the sidebar shows the new status beside the local device, and Settings on Macus, or the header or Now on Omacus, marks a retained target as last known
- **AND** the title bar or header keeps its height

#### Scenario: Compositor draws the corners

- **WHEN** the window opens on Linux with square or rounded corners set by the compositor
- **THEN** the content fills the window to that shape, and the app adds no radius of its own

#### Scenario: Long target in the smallest window

- **WHEN** a long target name is shown on Omacus at 800 by 540 logical pixels
- **THEN** the title and selector remain visible, and the full name is available in Workspace, or on Now itself, and to assistive technology

### Requirement: Product mark

On Omacus, the sidebar SHALL show the flat Upmaru mark beside the product name, and the mark alone when the sidebar is folded. The mark MUST keep its colors in both appearances. Assistive technology SHALL read the product name once and skip the mark, folded or not. On Macus, the sidebar SHALL show neither the mark nor the product name, and assistive technology SHALL read the product name as the name of the window.

#### Scenario: Identify Omacus

- **WHEN** an owner opens Omacus in either appearance
- **THEN** the sidebar shows the unaltered mark and the product name, and a screen reader announces only the name

#### Scenario: Folded sidebar

- **WHEN** the Omacus sidebar folds in a narrow window
- **THEN** the mark remains and a screen reader still announces the product name once

#### Scenario: Identify Macus

- **WHEN** an owner opens Macus
- **THEN** the sidebar starts with Now, and a screen reader announces the window as Macus

### Requirement: One meaning for each status color

The workspace SHALL show a lost connection with retained facts as stale, and offline, denied, incompatible and outdated as failed. Connecting SHALL be in progress. Missing setup and an unavailable adapter SHALL be neutral. On both products, one status SHALL combine the connection and the health. A connected service SHALL be healthy when it reports ready, in progress when it reports starting, neutral when it reports stopped on Macus and failed when it reports failed. While the client checks again after it ended the connection itself, the status SHALL be in progress. Every status MUST show text and an icon with its color. The color reserved for approvals MUST NOT appear for any of these states.

#### Scenario: Service unreachable

- **WHEN** the selected service is offline and no facts are retained
- **THEN** the workspace says that the service cannot be reached and shows this as failed, with an icon and explanation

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
- **THEN** the sidebar and Now show one failed status and no healthy one, and Settings shows the connection and the health as separate facts

### Requirement: Pinned design files

The desktop SHALL embed its themes, fonts, icons, product mark, pictures and orb from files committed in this repository. It SHALL record the version of `upmaru/design` and the source of each font. Builds and running apps MUST NOT fetch design files. Production and the offline design review SHALL use the same files.

#### Scenario: Build without access to the design repository

- **WHEN** a contributor without access to `upmaru/design` builds and opens either executable offline
- **THEN** the workspace shows the Upmaru themes, fonts, icons, mark, pictures and orb

#### Scenario: Damaged or mismatched design file

- **WHEN** a theme cannot be read, a font weight is not in its expected family, a named icon or picture is not embedded, a picture has another size or a view color differs from the theme
- **THEN** the automated checks fail and name the file or value

### Requirement: Verified design inventory

A desktop candidate SHALL list every icon the workspace draws and every embedded font, theme, mark, picture and orb with its digest. Verification MUST reject a candidate with a missing, damaged or unlisted design file before a product stages it. The handoff SHALL identify the font license texts that the product must ship.

#### Scenario: Product expects an older inventory

- **WHEN** a product verifies a new candidate against its earlier list of resources
- **THEN** verification fails, and the product's active desktop stays unchanged

#### Scenario: Missing font or picture

- **WHEN** a candidate lacks a listed font or picture, or its bytes differ from the manifest
- **THEN** verification fails and names the resource
