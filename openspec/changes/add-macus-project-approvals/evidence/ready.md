# Ready · task 5.1 · client checks

The review app supplies invented grants. Production still uses the direct texts. **Open a project…** simulates a result for the selected agent. Without that ability Ready shows terminal instructions. Neither path runs a command.

## Screen comparison

Compared **Ready, first request** (`ReadyFirstRequest`) and **Ready, look only** (`ReadyProjectLookOnly`) with the approved pictures in Light and Dark at 1280 × 820, 960 × 640 and 800 × 540. All twelve frames used the first-run layout.

- The review canvas is flat and marked **SAMPLE DATA**. It omits native window decoration.
- The existing Ready controls, tab names, client versions, access details, removal action and footer stay available. The command uses the bundled helper and an invented token path. The first request names the selected client and emphasizes what to ask, following [the Ready design](../design.md#11-ready).
- The picture scales down at the largest size and disappears at the smaller sizes to keep the instructions in view. The body can scroll at the smallest size. The footer actions stay in view.

## Coverage

The Ready tests inspect the headless accessibility tree for Claude Code, Codex and Other MCP client. They check the original requests and switch wording, the project request and terminal fallback, and the selected agent after a simulated project opens. The Now and map tests compare direct and project access with no projects, one or several. Pending access, a pending withdrawal, a new agreement and no answer from exOS each have their own wording.

On macOS arm64, the offline single-job run passed all 42 Ready tests and six focused map tests. These include an old changes token with a failed and then successful renewal, retry without renewed agreement, uncertain access before and after disconnection, and a current token alongside an earlier one. Before the extra assertions, the wider Ready, Now and map selection passed 140 tests and the review app passed its scene test. Formatting and strict OpenSpec validation passed.

Task 5.1 stays open for full workspace checks and both Linux targets. Live routing, hardware and release checks are separate.
