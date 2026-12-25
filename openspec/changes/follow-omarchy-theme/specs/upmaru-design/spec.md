# Spec Delta

## MODIFIED Requirements

### Requirement: Upmaru themes

The workspace SHALL use Upmaru Light and Upmaru Dark for its views and controls, following the existing System, Light and Dark choice. On Omarchy, System SHALL use the desktop theme instead when it passes the checks in `omarchy-theme`. Text MUST have at least 4.5:1 contrast against the surface it is drawn on, including the frosted sidebar over light and dark backdrops. When macOS requests increased contrast at launch, dividers and secondary text SHALL use the stronger control and text colors.

#### Scenario: Change appearance

- **WHEN** the owner switches between Light and Dark
- **THEN** views and controls change together, and the page, focus, filter, selection and scroll position stay the same

#### Scenario: Unreadable supplied palette

- **WHEN** a supplied platform palette still fails the contrast checks after any allowed adjustment
- **THEN** the workspace uses the Upmaru theme for that appearance in full

#### Scenario: Increased contrast

- **WHEN** the app starts on macOS with Increase Contrast enabled
- **THEN** the sidebar is solid, and dividers and secondary text use the stronger colors
