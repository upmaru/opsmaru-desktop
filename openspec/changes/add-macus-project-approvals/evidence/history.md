# History client checks

On 31 December 2026, the review app used invented data for task 4.1 on Apple Silicon macOS. The [History tests](../../../../crates/workspace-ui/src/history/actions/tests.rs) cover owner and settings denials, refusals with and without both readings, expiry, approval, failure, reopening and a request without a project. A refusal offers no answer and adds nothing to the waiting list.

The tests cover a change of day and separate filters and selections. **Read again** keeps the latest 50,000 actions. When a search hides a gap, the page still warns that earlier actions are missing. A late search cannot replace a newer one. Closing or hiding History, changing installation or losing access cancels searches and drops the details. Gateway requests alone have no switch.

## Comparison with *History, refused*

All five [sample scenes](../../../../crates/design-review/src/history.rs) opened by name. We compared the offscreen renders in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540 with the approved screen.

- The list shows only project and container requests, as agreed in [choice 6](../proposal.md#owners-choices). The subtitle and the note below the list describe that scope. The note stays visible while scrolling.
- The existing sidebar, Find button, agent icon and status labels keep the shared workspace appearance. In the smallest window, the time sits above the status to make room for the action. Long lines shorten with an ellipsis. The panel keeps the details.
- The operator sees wanted and remaining memory together only when both were supplied. The sample has no overall allowance or memory settings destination, so it shows neither a calculated total nor a settings button.

The 41 History tests and 33 design review tests passed, along with the workspace build, binary isolation, formatting, Clippy and OpenSpec checks. Linux, VoiceOver, product integration, hardware qualification and release are outside this record.
