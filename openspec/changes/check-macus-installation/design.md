# Design

## Context

The gateway can be offline before setup. A successful connection also says nothing about who registered the services. The production macOS adapter already binds a helper to the enclosing app and checks the selected state against the account home.

## Goals / Non-Goals

Explain location and registration independently, including while disconnected. Keep the first check passive and the second explicit. No lifecycle request, private socket, new gateway route or automatic recovery is involved.

## Decisions

### Check the running copy locally

Use the running executable to identify the physical enclosing app. Check path components under the system or actual account Applications directory. Reject redirected roots, lookalike prefixes and temporary mounts. Query macOS for translocation and volume status, including nested mounts. Do not rely on a path substring, a writable file or an environment variable. If a probe cannot establish eligibility, explain the uncertainty. For refused locations tell the owner to move the app to Applications and reopen it.

### Ask the bundled helper about registration

Only an explicit **Check installation** in the default Macus context can issue `services inspect --json`. Use the existing bounded, cancellable adapter off the UI thread. The observer supplies its selected state. Never derive a second selection from the display name. No check runs on launch, reconnect or a non-default selection. Location refusal blocks mutations but can still allow a read-only check.

The Swift helper owns the interpretation of both launchd jobs and saved plists. Reading only the plist in Rust would miss active jobs. Require an exact state match and a single success result with exit zero and empty stderr. Decode the following values of `installation` alongside `state_directory`.

| Value | Executable field | Owner guidance |
| --- | --- | --- |
| `none` | absent | No registered services |
| `current` | this bundled helper | This copy registered services |
| `homebrew` | formula helper | Manage services through Homebrew's Macus |
| `other` | another executable | Identify the copy and direct removal there |
| `missing_bundle` | absent app's helper path | Explain the missing copy and leave recovery for later |

Check the executable identity against the enclosing helper for self and foreign claims. Treat a reported path as untrusted display data. Bound it, reject unsafe control and direction characters, and keep it out of logs, commands and links. Reject contradictions, malformed envelopes and unexpected fields. A failed or old helper yields an unavailable result with a retry option.

### Present both facts without granting permission

Keep native checks in the macOS adapter. Give GPUI a product-supplied view model and an explicit asynchronous request. Present location guidance and registration in the main window, including when no runtime is available. The control must be keyboard reachable, have a visible focus indicator and work in both themes. Keep the Linux app and fixture viewer independent of native operations.

Clear a prior result on retry or context change, cancel in-flight work on disposal and ignore late replies. Track location, selection and registration separately. Only a stable default-state copy with no registration or its own registration can be considered for ordinary runtime actions. Even then this change offers no mutation. Later actions must check again before confirmation and execution.

## Risks / Trade-offs

- An unavailable platform probe can suppress future actions. Keep observation working and show a reason.
- Registration can change after inspection. A result describes a snapshot and cannot bypass the helper's existing ownership checks.
- A new desktop can meet an older helper. Preserve the existing capability diagnostic and fail closed on unsupported inspection.

## Migration Plan

Verify both native builds and synthetic scenarios, then qualify a reviewed desktop artifact with the matching Macus helper. Keep the previous pair for rollback. No state migration is required.
