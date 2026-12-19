# Macus helper fixtures

These synthetic examples match [Macus at 80dc95b](https://github.com/upmaru/macus/tree/80dc95b2113f00b78c3b89a0683bfb7da6469335/Tests/MacusTests). They use fictional identities and omit optional runtime details. They contain no captured sessions, credentials or executable scripts.

| Example | Macus source and tests |
| --- | --- |
| `capabilities.json` | `HostCapabilities` in `RuntimeState.swift` and `capabilitiesUsesSuppliedOutputStream` in `MacusCLITests.swift` |
| `setup.json`, `skipped.json` | `resultObject` in `MacusStart.swift` and `StartReportTests.swift` |
| `removed.json` | `servicesRemove` in `MacusCLI.swift` and `ServiceRemovalTests.swift` |
| Error envelopes constructed in the protocol tests | `RuntimeError.Code`, `emit` and `emitInterrupted` in Macus, checked against `StartReportTests.swift` |

Keep the command vectors and expected results in `src/protocol/tests.rs` in sync with these fixtures on a pin update. Real product assembly is a separate check.
