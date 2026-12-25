# Spec Delta

## Purpose

Let Omacus match the Omarchy desktop while its text stays readable and its status colors keep their meaning.

## ADDED Requirements

### Requirement: Colors from the desktop theme

On Omarchy, while the appearance is System, the workspace SHALL take its background, text and accent from the current desktop theme and derive its other surfaces from them. Status colors SHALL come from the built-in theme of the same mode. Light and Dark SHALL use the built-in themes. The product mark, fonts and sizes MUST NOT change with the theme.

#### Scenario: Open on Omarchy

- **WHEN** the app starts in System on Omarchy with a readable theme
- **THEN** views and controls use the theme's background, text and accent, in the theme's light or dark mode

#### Scenario: Theme with unusual status colors

- **WHEN** the desktop theme defines its red as green, or all of its colors as gray
- **THEN** ready, stale and failed keep the colors they have in the built-in theme

#### Scenario: Owner prefers the built-in theme

- **WHEN** the owner chooses Light or Dark
- **THEN** the built-in theme appears and stays while the desktop theme changes
- **AND** choosing System applies the current desktop theme at once

### Requirement: Checked before use

Before it is shown, a desktop theme SHALL have at least 7:1 contrast between text and background. Every text pair the workspace draws SHALL then reach 4.5:1, and every focus ring, control border and status icon 3:1. The workspace MAY move a color other than the background or text toward the text color to reach this. If any pair still fails, it SHALL use the built-in theme for all colors.

#### Scenario: Faint secondary text

- **WHEN** only the derived secondary text is too faint
- **THEN** it moves toward the text color until it passes, and the rest of the theme is used

#### Scenario: Theme is too faint

- **WHEN** the theme's text has less than 7:1 contrast on its background
- **THEN** the whole workspace uses the built-in theme of the same mode, with no color from the rejected theme

### Requirement: Follow a theme change

While System is chosen, the workspace SHALL adopt a new desktop theme within one second of the change being complete. Views and controls SHALL change together, without a fade. The page, focus, scroll position and connection MUST stay the same, and the change MUST NOT be announced. The workspace MUST NOT poll for changes.

#### Scenario: Switch during use

- **WHEN** the owner changes the Omarchy theme from dark to light while a control has focus
- **THEN** the window changes once to the new theme and focus stays on the control
- **AND** no mix of the two themes or their modes is shown

#### Scenario: Theme is briefly missing

- **WHEN** the theme file disappears during a change and returns within two seconds
- **THEN** the present colors stay until the new file is read

### Requirement: Safe fallback

The workspace SHALL use the built-in theme when Omarchy is absent or its theme is missing, incomplete, too large or unreadable. It SHALL remain fully usable then. It MUST only read the theme file. It MUST NOT change Omarchy, run its commands or require a plugin. It MUST NOT show or log the file's path or content.

#### Scenario: Another Linux desktop

- **WHEN** the app starts where Omarchy is not installed
- **THEN** it uses the built-in theme in the system's appearance and reports no error to the owner

#### Scenario: Damaged theme file

- **WHEN** a color is missing or is not a color
- **THEN** the built-in theme is used as a whole, and a later valid theme is adopted without a restart

#### Scenario: Review and macOS builds

- **WHEN** the design review or the macOS app runs
- **THEN** it does not read the Omarchy theme, and the review shows desktop themes only from invented palettes
