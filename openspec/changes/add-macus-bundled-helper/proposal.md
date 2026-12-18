# Macus bundled helper

## Why

The desktop observes a Macus runtime but cannot yet ask its own installation to set it up or remove its services. A Mac can have multiple installations, so choosing the wrong executable could change another installation's state.

## What Changes

- Add a macOS adapter for a small set of typed requests to the enclosing application's `Contents/Helpers/macus`. The first usable result is a qualified call from a packaged test client to its own helper.
- Decode command-specific JSON, keep progress separate, bound both output streams and support cancellation without blocking the UI.
- Give Macus a repeatable way to test the adapter in an exact desktop and helper pair. Keep observation independent of helper availability.

## Capabilities

### New Capabilities

- `macus-bundled-helper` covers executable selection, request and response handling, process lifetime and packaged compatibility checks.

### Modified Capabilities

None.

## Impact

The [Macus distribution contract](https://github.com/upmaru/macus/blob/80dc95b2113f00b78c3b89a0683bfb7da6469335/openspec/changes/add-app-distribution/tasks.md#4-runtime-actions-in-the-app) defines the product boundary. The production macOS adapter owns the child process. Macus owns the CLI, services, packaging and qualification of the pair. Keep the observer, shared views, offline review and Linux application free of process management.

This change adds no visible actions. Location and installation checks, owner confirmations, progress presentation, command line linking and updates have separate acceptance criteria. The existing read-only client remains usable on its own.
