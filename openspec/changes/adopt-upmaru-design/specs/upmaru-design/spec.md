# Spec Delta

## Purpose

Give Macus and Omacus the shared Upmaru appearance, with colors that keep one meaning and text and focus that stay readable.

## ADDED Requirements

### Requirement: Pinned design files

The desktop SHALL embed its themes, fonts, icons and product mark from files committed in this repository. It SHALL record the version of `upmaru/design` and the source of each font. Builds and running apps MUST NOT fetch design files. Production and the offline design review SHALL use the same files.

#### Scenario: Build without access to the design repository

- **WHEN** a contributor without access to `upmaru/design` builds and opens either executable offline
- **THEN** the workspace shows the Upmaru themes, fonts, icons and mark

#### Scenario: Damaged or mismatched design file

- **WHEN** a theme cannot be read, a font weight is not in its expected family, a named icon is not embedded or a view color differs from the theme
- **THEN** the automated checks fail and name the file or value

### Requirement: Upmaru themes

The workspace SHALL use Upmaru Light and Upmaru Dark for its views and controls, following the existing System, Light and Dark choice. Text MUST have at least 4.5:1 contrast against the surface it is drawn on, including the frosted sidebar over light and dark backdrops. When macOS requests increased contrast at launch, dividers and secondary text SHALL use the stronger control and text colors.

#### Scenario: Change appearance

- **WHEN** the owner switches between Light and Dark
- **THEN** views and controls change together, and the page, focus, filter, selection and scroll position stay the same

#### Scenario: Unreadable supplied palette

- **WHEN** a supplied platform palette fails the contrast checks
- **THEN** the workspace uses the Upmaru theme for that appearance in full

#### Scenario: Increased contrast

- **WHEN** the app starts on macOS with Increase Contrast enabled
- **THEN** the sidebar is solid, and dividers and secondary text use the stronger colors

### Requirement: Window layout

Each page SHALL have one header that shows its title, the local workspace and target context, and the appearance selector. The header SHALL share the surface of the content, and the workspace MUST NOT add a separate title strip or status bar. The sidebar SHALL fill the height of the window and keep the local device and its connection status at the bottom. The app MUST leave window corners and window buttons to macOS or the Linux window manager.

#### Scenario: Move the macOS window

- **WHEN** the owner drags or double-clicks an empty part of the header on macOS
- **THEN** the window moves or follows the system's double-click setting, and the controls in the header still work

#### Scenario: Connection changes

- **WHEN** the connection is lost while a page is open
- **THEN** the sidebar shows the new status beside the local device and the header marks a retained target as last known, without changing height

#### Scenario: Compositor draws the corners

- **WHEN** the window opens on Linux with square or rounded corners set by the compositor
- **THEN** the content fills the window to that shape, and the app adds no radius of its own

#### Scenario: Long target in the smallest window

- **WHEN** a long target name is shown at 800 by 540 logical pixels
- **THEN** the title and selector remain visible, the name shortens, and its full value is available in Workspace and to assistive technology

### Requirement: Shared type

The workspace SHALL use Host Grotesk for its interface and JetBrains Mono for record values. Names and headings SHALL use the 600 weight. No text SHALL be smaller than 12 logical pixels. Characters missing from these fonts MUST still display through a platform font.

#### Scenario: Fonts are not installed

- **WHEN** the app opens on a machine with neither font installed
- **THEN** headings appear in Host Grotesk at their intended weight and request records appear in a monospaced font

#### Scenario: Text in another script

- **WHEN** an installation, target or request path contains characters outside the bundled fonts
- **THEN** those characters display without changing the stored, searched or announced value

#### Scenario: Smallest window

- **WHEN** long installation and target names are shown at 800 by 540 logical pixels
- **THEN** no text overlaps or is cut off without a way to read it in full, and the layout requirements of the workspace still hold

### Requirement: One meaning for each status color

The workspace SHALL show connected as healthy, connecting as in progress, a lost connection with retained facts as stale, and offline, denied, incompatible and outdated as failed. Missing setup and an unavailable adapter SHALL be neutral. Every status MUST show text and an icon with its color. The color reserved for approvals MUST NOT appear for any of these states.

#### Scenario: Service unreachable

- **WHEN** the selected service is offline and no facts are retained
- **THEN** the workspace shows Offline as failed, with its icon and explanation

#### Scenario: Connection lost after a verified reading

- **WHEN** a verified installation loses its connection
- **THEN** the workspace shows Connection lost as stale, and keeps the target and health labeled as last known

#### Scenario: Setup required

- **WHEN** no service is configured or the build has no adapter
- **THEN** the workspace shows the specific condition as neutral and does not suggest progress or failure

### Requirement: Product mark

The sidebar SHALL show the flat Upmaru mark beside the product name on both platforms. The mark MUST keep its colors in both appearances. Assistive technology SHALL read the product name once and skip the mark.

#### Scenario: Identify the product

- **WHEN** an owner opens Macus or Omacus in either appearance
- **THEN** the sidebar shows the unaltered mark and the product name, and a screen reader announces only the name

### Requirement: Open page in the sidebar

The sidebar SHALL mark the open page with a neutral fill and a heavier label, without a bar or an accent color. The label MUST have at least 4.5:1 contrast on the solid and the frosted sidebar over light and dark backdrops. Assistive technology SHALL still be told which page is open.

#### Scenario: Open a page

- **WHEN** the owner opens another page in either appearance
- **THEN** its label becomes heavier on a neutral fill, the previous page returns to normal, and only the new page is announced as open

### Requirement: Visible keyboard focus

Every focusable control SHALL show keyboard focus with a solid indicator of at least 3:1 contrast against the colors beside it. The indicator MUST NOT be clipped and MUST stay distinct from selection.

#### Scenario: Focus a sidebar page

- **WHEN** the owner moves focus to a selected or unselected sidebar page by keyboard in either appearance
- **THEN** a complete ring surrounds the page, and the selected page can still be identified without color

### Requirement: Readable request times

Access history SHALL show the complete time of every request in the format the Macus gateway writes, at the default column width. A request that follows lost records SHALL show the loss marker and its time on one line. The marker MUST have an accessible label. Alternate rows SHALL remain distinguishable in both appearances.

#### Scenario: Gateway time

- **WHEN** a request has a UTC time with milliseconds, such as `2026-11-23T10:15:02.412Z`
- **THEN** every character is visible without resizing the column, with and without a loss marker

#### Scenario: Longer time

- **WHEN** a record holds a time longer than the gateway format
- **THEN** the table marks it as shortened on the same line, widening the column reveals it in full, and assistive technology reads the complete value

#### Scenario: Records were lost

- **WHEN** a request in the table declares dropped records or a gap in sequence
- **THEN** the marker and complete time are visible in that row, and assistive technology announces both

#### Scenario: Search around a gap

- **WHEN** the owner filters or selects a request that has a loss marker
- **THEN** matches, order and selection are the same as they were before this change

### Requirement: Verified design inventory

A desktop candidate SHALL list every icon the workspace draws and every embedded font, theme and mark with its digest. Verification MUST reject a candidate with a missing, damaged or unlisted design file before a product stages it. The handoff SHALL identify the font license texts that the product must ship.

#### Scenario: Product expects an older inventory

- **WHEN** a product verifies a new candidate against its earlier list of resources
- **THEN** verification fails, and the product's active desktop stays unchanged

#### Scenario: Missing font

- **WHEN** a candidate lacks a listed font or its bytes differ from the manifest
- **THEN** verification fails and names the resource
