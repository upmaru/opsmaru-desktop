# Client tests

With fixtures and sample data only. Nothing here was run against Macus or on hardware for this record.

| Task | Date | Checked | Not checked |
| --- | --- | --- | --- |
| 2.1 | 30 December 2026 | On Apple Silicon macOS: the words of each kind and reason, and the layout, in `crates/workspace-ui/src/request/tests.rs`. Every state was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
| 5.1 | 31 December 2026 | [Ready](#ready), the agent panels on Now and the map, and twelve offscreen frames. Native checks passed on Apple Silicon macOS and Linux x86-64 and ARM64. | VoiceOver, Orca and a window on a screen |

## Ready

The review app supplies invented grants. Production still uses the direct texts. **Open a project…** simulates a result for the selected agent. Without that ability Ready shows terminal instructions. Neither path runs a command.

### Screen comparison

Compared **Ready, first request** (`ReadyFirstRequest`) and **Ready, look only** (`ReadyProjectLookOnly`) with the approved pictures in Light and Dark at 1280 × 820, 960 × 640 and 800 × 540. All twelve frames used the first-run layout. The rebuilt frames matched the reviewed images byte for byte.

- The review canvas is flat and marked **SAMPLE DATA**. It omits native window decoration.
- The existing Ready controls, tab names, client versions, access details, removal action and footer stay available. The command uses the bundled helper and an invented token path. The first request names the selected client and emphasizes what to ask, following [the Ready design](../design.md#11-ready).
- The picture scales down at the largest size and disappears at the smaller sizes to keep the instructions in view. The body can scroll at the smallest size. The footer actions stay in view.

### Coverage

The Ready tests inspect the headless accessibility tree for Claude Code, Codex and Other MCP client. They check the original requests and switch wording, the project request and terminal fallback, and the selected agent after a simulated project opens. The Now and map tests compare direct and project access with no projects, one or several. Pending access, a pending withdrawal, a new agreement and no answer from exOS each have their own wording.

On macOS arm64, all 42 Ready tests and six focused map tests passed offline. These include an old changes token with a failed and then successful renewal, retry without renewed agreement, uncertain access before and after disconnection, and a current token alongside an earlier one.

At `ba6be11`, the full offline workspace run on macOS arm64 passed 1,181 tests with four ignored. Two helper state tests failed on the first attempt and both passed in the full rerun. All 18 strict OpenSpec checks passed.

The [native checks at the same commit](https://github.com/upmaru/opsmaru-desktop/actions/runs/52810767821) passed on `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`. They covered formatting, a clean build, isolation, workspace tests, Clippy and candidate verification. Live routing, hardware and release checks are separate.
