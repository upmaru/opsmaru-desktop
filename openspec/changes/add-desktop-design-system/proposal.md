# Proposal

## Why

Macus and Omacus share a workspace, but each view currently chooses its own light colors and builds controls by hand. Owners need to recognize the same machine, connection state and selected request when the desktop switches appearance.

## What Changes

- First deliver the existing Overview and Connection views in both appearances. Follow the system by default and let the owner choose Light or Dark for the session.
- Keep the compact sidebar, grouped facts and spacing of the [Macus SwiftUI prototype](https://github.com/upmaru/macus/pull/92). Use GPUI Kit controls with shared colors, typography and focus styles.
- Present authorized Macus history in a searchable, virtualized table. Preserve saved history, loss indicators, selection and permission checks.
- Extend the offline design review executable with a component gallery and paired workspace scenarios using the same views as production.

## Capabilities

### New Capabilities

- `desktop-design-system` defines appearance, shared controls, accessible presentation of observation states and the offline gallery.

### Modified Capabilities

None. The `add-shared-desktop` change owns observation, isolation and distribution requirements. This change builds on its shared workspace and Macus observation work.

## Impact

Enable the component and asset features of the pinned GPUI Kit release. Update shared views, the internal history row representation, both launch paths and test coverage. The Linux workspace can exercise the design without a live Omacus adapter. No product protocol changes are required.

App artwork, additional product pages, service controls, installation and release remain separate work.
