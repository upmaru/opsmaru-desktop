# Macus helper fixtures

These synthetic examples match [Macus at 80dc95b](https://github.com/upmaru/macus/tree/80dc95b2113f00b78c3b89a0683bfb7da6469335/Tests/MacusTests). They use fictional identities and omit optional runtime details. They contain no captured sessions, credentials or executable scripts.

| Example | Macus source and tests |
| --- | --- |
| `capabilities.json` | `HostCapabilities` in `RuntimeState.swift` and `capabilitiesUsesSuppliedOutputStream` in `MacusCLITests.swift` |
| `removed.json` | `servicesRemove` in `MacusCLI.swift` and `ServiceRemovalTests.swift` |
| `inspect-none.json`, `inspect-current.json`, `inspect-homebrew.json`, `inspect-missing.json` | `servicesInspect` in `MacusCLI.swift` and `servicesInspectDistinguishesInstallationsWithoutChangingThem` in `ServiceRemovalTests.swift` at [Macus f717d0d](https://github.com/upmaru/macus/tree/f717d0d0ae73b7bc072500132baedfbe82bba1de), with slashes escaped as `JSONSerialization` writes them |
| `token-issued.json`, `token-revoked.json` | `issueTrustToken` and `revokeTrustToken` in `ServerAdministration.swift` and `clientFingerprintIssuesATokenBoundToThePublishedEndpoint` in `TrustTokenTests.swift` at [Macus 8884857](https://github.com/upmaru/macus/tree/8884857303b601d0abd5e942d62a3a5cd2236f6c). The replies never contain the token |
| `plan-*.json`, `progress-*.jsonl` | Unchanged copies of [`Integration/fixtures/setup`](https://github.com/upmaru/macus/tree/a3700893a4a1/Integration/fixtures/setup), which `SetupProgressTests.swift` compares with the output of Macus |
| `status.json` | `GatewayFixtures.swift` and `PresentationTests.swift` at [Macus a370089](https://github.com/upmaru/macus/tree/a3700893a4a1/Tests/MacusTests), with a failed runtime |
| `agent-added-*.json`, `agents-listed.json`, `agent-removed.json` | `MCPClientCommand` in `MCPClients.swift` and `MCPClientTests.swift` at [Macus 952cd0a](https://github.com/upmaru/macus/tree/952cd0a), written by hand with sorted keys and escaped slashes. `codex` in the list has an earlier token that was not revoked. The replies never contain a token |
| Error envelopes constructed in the protocol tests | `RuntimeError.Code`, `emit` and `emitInterrupted` in Macus, checked against `StartReportTests.swift` |

Keep the command vectors and expected results in `src/protocol/tests.rs` in sync with these fixtures on a pin update. Real product assembly is a separate check.
