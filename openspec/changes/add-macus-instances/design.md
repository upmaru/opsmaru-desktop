# Design

## Context

The app holds one `/live` connection, admitted by the owner-local credential. The [`instances` topic](https://github.com/upmaru/macus/blob/cfde3dd11a15e0306c7e35386d15a57697e9c69b/server/lib/macus_web/instances_channel.ex) refuses that credential. It needs a client certificate that Macus trusts with the `incus` scope.

Macus already decided how the app gets one. This design covers how the Rust client does it, and settles one open question: the Swift app linked the `Macus` library to issue the token, and Rust cannot.

## Goals / Non-Goals

Let the owner connect the app once and then watch their instances. Add no gateway route, credential type or workload control. Do not enroll, renew or repair anything without a click.

## Decisions

### 1. The bundled helper issues the token

| Option | Result |
| --- | --- |
| Write the token file ourselves | **Not possible.** Macus moved tokens from `trust-tokens.json` into the server's store. It imports the old file once and then [refuses to start](https://github.com/upmaru/macus/blob/cfde3dd11a15e0306c7e35386d15a57697e9c69b/server/lib/macus/store/import.ex) if one appears again, so writing it could stop the owner's server. |
| Call the server's control socket from the app | Works, but the same socket issues bearer tokens. The desktop would depend on a private interface that this repository's rules keep out. |
| **Ask the bundled `macus`** | **Recommended.** Macus keeps the checks and the store. The desktop already runs this helper with fixed arguments, limits and typed results. It needs a small Macus change. |

Add two typed requests to `crates/macus-helper`.

| Request | Arguments after `--state-dir STATE` | Limit |
| --- | --- | --- |
| Issue | `server trust token issue --name Macus.app --client-fingerprint SHA256 --expires-in 5m --output FILE --json` | 15 s |
| Revoke | `server trust token revoke ID --json` | 15 s |

The caller supplies only a state directory, a fingerprint, a token ID and an output file, each checked before launch. The state is the one the observer selected, passed as an argument and never through the environment. Unlike setup and removal, these requests do not touch launchd, so they work for a non-default state and do not need the app to be in Applications. That also lets an isolated Macus be tested.

The helper keeps its rule of never printing a token. It writes a new 0600 file inside the app's 0700 identity directory. The app reads the file and deletes it at once. The reply must name the `incus` scope, the requested fingerprint, state and output file, or it is refused.

`crates/macus` never depends on the helper. The macOS desktop passes it two functions, issue and revoke. An app started outside a bundle has no helper, so it says that connecting needs the packaged app and everything else keeps working.

#### Macus task

To be done in the `macus` repository before task 3.1:

- Add `--client-fingerprint SHA256` to `macus server trust token issue`. It calls the existing `TrustTokenStore.issueBound` with the `incus` scope. The address and server certificate come from the published endpoint, as `macus client setup` does, so `--address` and `--server-certificate` are not given with it.
- Add `state_directory` and `client_fingerprint` to its JSON reply, and `state_directory` to the reply of `revoke`.
- List enrollment among the bundled helper's actions in `add-app-distribution` decision 4. `add-native-app` otherwise says the app never runs `macus`.

### 2. One identity, created on the first click

Use a P-256 key and a self-signed client certificate named `Macus.app`, valid for ten years. Store them as `client.key` and `client.crt`, both 0600, in `~/Library/Application Support/Macus/app-identity/`, which is 0700. All state directories share it, as Macus decided.

Write both files into a private temporary directory beside the final one, then rename it into place without replacing anything. A crash cannot leave half an identity, and two running copies end up using the same one. Reuse it on every launch. Open it with the same descriptor checks as the state directory. If the owner, mode, type or key pair is wrong, or the certificate has expired, say so and stop using it. Never repair or replace it.

### 3. One click, one attempt

1. Load or create the identity.
2. Ask the helper for a token, valid for five minutes.
3. Send one `POST /1.0/certificates` with the token. Use a new TLS 1.3 connection with the published pin and the app's certificate, and without the bearer credential.
4. On success, reconnect `/live` with the certificate and join `instances`.

| Answer | What the app does |
| --- | --- |
| 2xx | Macus trusts the certificate. Reconnect and join. |
| 409 | Macus already holds this certificate, for workloads or for Docker only. The answer is the same for both, and the token may be unused. Revoke the token, reconnect once with the certificate and let the join decide. If it is refused, the certificate is trusted for Docker only. Explain how to remove it. Do not try again. |
| Other status | Revoke the token and report the failure. |
| Connection lost after sending | The server may have accepted it. Do not send again. Revoke the token, reconnect once with the certificate and let the join decide. |

Whenever the token was not redeemed and its ID is known, revoke it. An ID in a reply that was refused is not trusted. In that case, or if the app quits during the attempt, the token expires within five minutes and only this app's key could have used it. Before sending, check that the token names the published server certificate. A planned reconnect is not shown or announced as a lost connection unless it fails. Changing the selection cancels the attempt and drops late replies. A helper already at work finishes, so that its token can be revoked and its file deleted. A second click during an attempt does nothing.

### 4. The server decides whether the app is trusted

Keep no local "enrolled" record, which could be wrong after a removal or for another state directory. If an identity exists, present it on the `/live` connection next to the bearer credential. When the Instances page opens, ask to join. `unauthorized` means **Not connected**. Without an identity, do not ask at all. A refused join makes no Incus request.

Removing the certificate closes the socket with an ordinary close. Today the app reads that as lost authorization and stops. Macus documents that the close does not say which credential was removed and that the reconnect does. So when a certificate was presented, reconnect once:

- A 403 means the bearer credential is gone too. Show **Access denied**, as today.
- If the connection is admitted but `instances` is refused, clear the list and say that Macus no longer trusts this app. Overview and Access history continue. Wait for a click.

### 5. Join only while the page is visible

Replace the `history` flag in the client's interest with the open page. Join `instances` when the Instances page is open in a visible window. Leave when the owner changes page, hides or closes the window. The menu never joins it.

Losing only this topic must not disturb Overview. Mark the list as not current and rejoin on the same connection, waiting 1 to 30 seconds as for reconnects.

Apply the topic as Macus documents it. The join reply, or an `upsert` with `complete`, replaces the list. Other `upsert` and `remove` messages change single rows, identified by project and name. After `pending` or `unavailable`, only a complete list makes the page current again. A message with a missing field or another version is a contract the app does not support. Show unknown types and statuses as received. Keep at most 10,000 rows and say when there are more. Drop control and invisible characters from displayed text.

### 6. The Instances page

Put **Instances** after **Overview** in the Macus sidebar. `crates/observation` holds the product-neutral list and state. `crates/workspace-ui` draws them with the table Access history uses, following `docs/upmaru-design.md`. Omacus does not get the page.

| State | Shows |
| --- | --- |
| Not connected | What connecting does, how to undo it, and **Connect to workloads** |
| Connecting | Progress, with the button disabled |
| Could not connect | The reason, a next step and the button |
| No longer trusted | That access was removed, and the button |
| Waiting | That the first list has not arrived |
| Empty | That there are no instances, and that the `incus` command creates them |
| Current | The table |
| Not current | The last rows if any, marked as last known, with the reason, such as Incus closed during an upgrade |

If the gateway itself is unavailable, show the existing connection message and no button. Rows sort by project, then name. The selected row and focus follow the instance, not its position. Announce changes of state once and do not announce each row. State that the page is read-only.

Overview does not get a second button in this change.

## What fixtures prove

| Fixtures and tests here | An isolated Macus, with the owner's OK |
| --- | --- |
| Identity files, modes, reuse and refusals | The packaged app and helper work as a pair |
| Exact helper arguments, replies, limits and cancellation | A real server accepts the certificate over its TLS |
| The enrollment request and every answer in decision 3, against a local TLS server | The trust list gains one `Macus.app` entry with the `incus` scope |
| Nothing is created or sent before the click | `incus config trust remove` returns the app to Not connected within 5 seconds |
| Joining, leaving, every message and every state on the page | Real containers, VMs and several projects appear and change live |
| Linux and design review contain none of it | The list during a real upgrade and a server restart |

Fixtures follow the server source at one pinned Macus revision. They do not prove that an installed Macus behaves the same way. The isolated Macus must be a build that has both `/live` and the token store.

## Risks / Trade-offs

- **The certificate gives full Incus access.** Macus trust has no read-only Incus scope, so anyone who can read the key file can control instances. The file is readable by the owner only, and the page says how to remove access.
- **The app and server can be different versions.** An older bundled helper refuses the new option, which the page reports as needing an update.
- **Real identity on a test Mac.** A development run with an isolated state still uses the owner's identity directory. Acceptance runs use a temporary `HOME`.

## Migration Plan

Merge the page and live list first, then enrollment after the Macus change. Until then the page can show only Not connected, so keep it out of the sidebar of the production app. Macus then pins a new desktop build with a matching helper. Archive `add-shared-desktop` and `add-macus-bundled-helper` before this change, because it modifies requirements they add.

Going back to the previous pin leaves an unused identity directory and a trust entry that the owner can remove.
