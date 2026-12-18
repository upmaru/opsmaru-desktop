# Check a Macus desktop and helper pair

Use an assembled Apple Silicon application whose reviewed desktop revision includes this diagnostic. Older applications may ignore the argument and open a window. Verify the product pin, receipt and seal before executing the pair.

```sh
"$app/Contents/MacOS/Macus" --check-macus-helper
```

The desktop handles this option before creating GPUI, the menu or the observer. The check uses only `capabilities --json`. It reads no gateway credentials, provisions nothing and registers no services. A successful reply is one JSON line, `{"status":"compatible"}`, and exit 0. Exit 1 reports `unsupported_host` for a valid negative capability response, `refused` for local selection or identity refusal, or `incompatible` for other failures including timeout, launch or malformed output. Extra arguments give `invalid_request` and exit 2. Compatibility alone grants no permission to change a runtime.

## Internal operations

The macOS desktop is the only consumer of `macus-helper`. There are no setup or removal buttons or CLI forwarding options. A future caller must check installation location, ownership, eligibility and confirmation, pass the selected directory to `Operation::start` and discard the handle on identity change. Mutations require the account default `~/.tama/incus-mac`.

| Request | Fixed arguments | Deadline | Success |
| --- | --- | --- | --- |
| Capabilities | `capabilities --json` | 10 s | Apple VZ host support, including false |
| Setup | `start --json --progress plain` | 1,800 s | Ready, connected to macus, client installation flag |
| SetupWithoutClient | `start --without-client --json --progress plain` | 1,800 s | Ready, skipped client, no remote, setup guidance present |
| Remove | `services remove --json` | 650 s | Removed or no-op |
| Recover | `services remove --stale --json` | 650 s | Removed or no-op |

The running executable must resolve to `<name>.app/Contents/MacOS/Macus`. Open the sibling `Helpers/macus` without following any links. Require a singly linked executable owned by root or the user without set-id or group/other write permissions. Darwin starts it suspended. Its kernel-reported path, mapped device and inode and reopened identity must agree with the pinned file before resume. Failure terminates the suspended child. Product signing and verification remain responsible for the authenticity of files already in the bundle.

The child gets EOF on stdin, the account home from the password database, the owner's PATH for CLI discovery (with a system fallback), `LANG=en_US.UTF-8` and `NO_COLOR=1`. No shell, PATH lookup of the helper, state or loader overrides, fixture switches or credential variables are involved.

## Results and cancellation

Only a matching exit-0 object on stdout can succeed. After optional plain setup progress, a failure must have empty stdout and a terminal error envelope on stderr. Exit 1 accepts `conflict`, `invalid_configuration`, `not_found`, `unavailable`, `timeout`, `io` or `invalid_request`. Exit 2 accepts only `invalid_request` and exit 130 only `interrupted`. Unexpected signals, invalid UTF-8, repeated keys, mixed replies and state mismatches fail the protocol. The adapter returns typed facts. No raw message, path or suggested command is logged, displayed or run.

A worker drains both streams fairly with 1 MiB per stream. Each handle has a single result and a one-slot progress queue with coalesced line counts. Await `finish` off the rendering path. Cancel or drop the handle when its context ends. Overlap returns Busy. Cancellation suppresses queued results and progress. Deadline, cancellation and stream overflow stop the direct child, with up to five seconds before forced termination and reaping. Descendants holding a pipe get at most five seconds of drain time after direct exit. Independent services receive no signals. Reobserve before offering another action. A cancellation cannot undo completed changes.

## Verification

Run `cargo test --locked -p macus-helper` and, after a locked workspace build, `python3 -B scripts/check-isolation.py`. [Protocol fixtures](../crates/macus-helper/tests/fixtures/README.md) use synthetic identities. Native child tests cover image substitution, redirection, all five argument vectors, flooding, stalled readers, cancellation, reaping and inherited pipes. The isolation check verifies dependency and binary boundaries and runs the production diagnostic with a recording test double on Apple Silicon. The observer and shared views have no dependency on the adapter.

A real pair also requires independent [candidate verification](candidates.md) and Macus assembly checks. Keep service activation, installed hardware, signing for distribution and notarization separate.
