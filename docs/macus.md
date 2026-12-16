# Observe a local Macus installation

Build on Apple Silicon with the repository toolchain. Launch with an absolute directory to inspect one installation.

```sh
cargo run --locked -p opsmaru-desktop -- --state-dir "$HOME/.tama/incus-mac"
```

Use `--state-dir PATH` or `--state-dir=PATH` once. The selection function accepts a saved Settings path after that override. This build has no Settings editor. With neither, the client checks `MACUS_STATE_DIR`, then `TIM_STATE_DIR`, then the home default shown above. An invalid selection stops discovery. It never chooses a different installation, creates state, runs the CLI or starts the service.

The window and Mac menu share a runtime subscription. Close the window to keep the menu status, choose **Show Macus** to return, or **Quit Macus** to end observation. Launch with `--no-menu` for a window alone. When the runtime is ready during an upgrade, check the phase and instance access separately. A stale snapshot is the previous authenticated reading.

Select **Access history** to observe gateway requests. Type to filter the displayed fields, use Up and Down to select a result and Escape to clear the filter or return to Overview. Saved history comes from the selected owner's files. It can remain available while the gateway is offline. The first read takes at most 5,000 recent records. During connection the reader follows rotation until the file and stream overlap. Live history includes the gateway's recent batch and subsequent pushes, with at most 50,000 rows retained. Loss indicators identify missing records. An unsafe history file or access refusal clears the affected view.

## Contract and test provenance

The reference is [Macus 213290a](https://github.com/upmaru/macus/tree/213290aacb75bfb95a7782d04992ab4069b5f27f), including the following public sources.

- `App/Sources/MacusAppCore/{StateSelection,EndpointDiscovery,GatewaySocket,ChannelClient}.swift` and matching tests define selection, publication, TLS and Phoenix Channels V2 behavior.
- `Sources/Macus/Client/{GatewayClient,GatewayAccessLog}.swift` and `Sources/Macus/Gateway/{GatewayDocument,BearerTokenStore}.swift` define path, permission, rotation and token checks.
- `server/lib/macus_web/{live_socket,runtime_channel,access_channel}.ex` and `server/lib/macus/proxy/access_log.ex` define topic permissions and record shape. Only the owner-local credential is used. The server enforces `runtime.read` and owner-only access independently. The client sends only joins, leaves and heartbeats.
- [live-frames.json](../crates/macus/tests/fixtures/live-frames.json) is the unchanged synthetic exchange from `App/Tests/MacusAppCoreTests/Fixtures`, distributed with the [upstream MIT notice](../crates/macus/tests/fixtures/LICENSE). SHA-256 is `fae11a80a5ac7830bf4d8193bb200b28b8ac548f522092dc76cd8ceb92bc3a39`. The replay skips the reference's unrelated topic probes. Discovery inputs reproduce `StateFixture.swift` in temporary directories. TLS tests generate an ephemeral certificate and use a loopback listener. No installed credentials or gateway records are fixtures.

To verify an update, check out that revision of Macus and run the reference suite before copying any inputs.

```sh
swift test --package-path App --filter 'StateSelectionTests|EndpointDiscoveryTests|ChannelClientTests|GatewaySocketTests'
shasum -a 256 App/Tests/MacusAppCoreTests/Fixtures/live-frames.json
```

The reference run passed 30 tests. Run `cargo test --locked -p macus-observer` and `cargo test --locked -p workspace-ui` in this repository. These are fixture and headless client checks. Installed service compatibility, VoiceOver, menu usability, performance and signed packaging require separate qualification.
