# Check the Macus installation

## Why

A desktop launched from a disk image can disappear when it is ejected. A second copy of Macus can also observe a runtime registered by Homebrew or another app. Owners need to know which installation serves the default state before changing it.

## What Changes

- Show a reason and the next safe step when the running copy is outside an Applications folder, translocated or on a read-only volume.
- Offer an explicit, read-only **Check installation** in the Macus window. Use the bundled helper to identify the registered executable without interrupting observation.
- Distinguish no registration, this copy, another installation and a missing bundle. Keep uncertain results and other installations in client-only mode.

## Capabilities

### New Capabilities

- `macus-installation` covers stable location, default-state registration and the explanation a Macus owner sees.

### Modified Capabilities

None.

## Impact

The macOS adapter needs the bundled helper's `services inspect --json` command. Macus owns launchd interpretation and qualification of the packaged pair under [distribution tasks 4.2 and 4.3](https://github.com/upmaru/macus/blob/d4bd25a946a256621a499d36cf832aaec694ef76/openspec/changes/add-app-distribution/tasks.md#4-runtime-actions-in-the-app). Shared views receive presentation data only. Setup, updates, command line linking, removal and recovery remain separate changes.
