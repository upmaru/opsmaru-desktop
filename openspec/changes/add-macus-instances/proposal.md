# Show Macus instances

## Why

The Macus app shows whether the runtime is healthy but not what runs in it. The server already pushes a live instance list. It gives that list only to a client certificate the owner has trusted, and the app has none.

## What Changes

- Give the app its own key and certificate, created when the owner first chooses **Connect to workloads** and kept in owner-private files.
- Register that certificate with the selected Macus only after that click, using a single-use token that no other certificate can redeem.
- Add a read-only **Instances** page with name, project, type, status and image for every project. It updates live and subscribes only while it is on screen.
- Add two bundled helper requests, one to issue the token and one to revoke it. The desktop never opens Macus's private sockets.
- When the owner removes the certificate, return to **Connect to workloads** and wait for a new click.

Processes, terminal, start, stop, create, delete, Set Up, updates and Linux are left for later changes.

## Capabilities

### New Capabilities

- `macus-enrollment` covers the app's identity, the owner's click, the token and what happens after removal.
- `macus-instances` covers the live list, when it is subscribed and what each state shows.

### Modified Capabilities

- `desktop-workspace` allows this one owner-requested enrollment. Everything else stays read-only.
- `macus-bundled-helper` allows the two token requests for the state the app is observing, not only the default one.

## Impact

Behavior follows Macus [`add-native-app`](https://github.com/upmaru/macus/blob/cfde3dd11a15e0306c7e35386d15a57697e9c69b/openspec/changes/add-native-app/design.md) decisions 4, 6 and 8 and its tasks 4.4, 4.5 and 5.2.

**Macus must change first for enrollment to work.** `macus server trust token issue` needs an option that binds the token to one certificate. The [design](design.md#macus-task) gives the details. The list, the page and the identity do not wait for it.

The change touches `crates/macus`, `crates/macus-helper`, `crates/observation`, `crates/workspace-ui`, `crates/design-review` and the macOS part of `crates/desktop`. Linux gets none of the Macus access. [PR 41](https://github.com/upmaru/opsmaru-desktop/pull/41) edits some of the same files and may merge first.
