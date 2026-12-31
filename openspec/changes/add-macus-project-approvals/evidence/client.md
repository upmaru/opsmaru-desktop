# Client tests

With fixtures and sample data only. Nothing here was run against Macus or on hardware for this record.

| Task | Date | Checked | Not checked |
| --- | --- | --- | --- |
| 2.1 | 30 December 2026 | On Apple Silicon macOS: the words of each kind and reason, and the layout, in `crates/workspace-ui/src/request/tests.rs`. Every state was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
| 2.2 | 31 December 2026 | On Apple Silicon macOS, 50 request tests passed at `e646c9a`. Compared [the second step](#22-the-second-step) in Light and Dark offscreen. The [Desktop run for `c98585d`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52889721489) passed on macOS 26 arm64 and Ubuntu 24.04 x86-64 and arm64. | VoiceOver, a window on a screen, product integration, hardware qualification and release |
| 2.3 | 31 December 2026 | On Apple Silicon macOS, all 97 request tests passed at `0f160ba`. Compared [request outcomes](#23-request-outcomes) in Light and Dark offscreen at the revisions below. The earlier [Desktop run for `dce1981`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52928446417) passed on macOS 26 arm64 and Ubuntu 24.04 x86-64 and arm64. [OpenSpec validation](https://github.com/upmaru/opsmaru-desktop/actions/runs/52928454987) passed at the same commit. | Hosted checks for this revision, VoiceOver, a window on a screen, product integration, hardware qualification and release |
| 4.1 | 31 December 2026 | On Apple Silicon macOS at `e216d4d`, 47 History tests passed. Checked [Actions in History](#41-actions-in-history) in 30 offscreen renders. | Hosted checks at this revision, VoiceOver, a window on a screen, product integration, hardware qualification and release |
| 5.1 | 31 December 2026 | [Ready](#ready), the agent panels on Now and the map, and offscreen frames. Native checks passed at `ba6be11` on Apple Silicon macOS and Linux x86-64 and ARM64. | Hosted checks for the latest revisions, VoiceOver, Orca and a window on a screen |
| 6.1 | 31 December 2026 | [Waiting requests on Now](#61-waiting-requests-on-now) on Apple Silicon macOS. Six scenes drawn offscreen in Light and Dark at three sizes. Hosted checks passed for `8214b8e` on Apple Silicon macOS and both Linux targets. | Hosted checks for the latest review fixes, VoiceOver, a window on a screen |

## 2.2 The second step

The [request tests](../../../../crates/workspace-ui/src/request/tests.rs) cover a first and a later normal. Each field rejects empty text, letters and numbers outside its range. **Back** keeps edits, expiry prevents an answer and only the last button sends. The tests also reject an overflowing sum or entry.

For [#127](https://github.com/upmaru/opsmaru-desktop/issues/127), a mismatched or incomplete suggestion leaves **Deny** and **Approve once**. Adding image B keeps image A. Two images of the same release and day show distinct fingerprints. The tests compare every displayed image, the exact per-container limits and the edited totals with the captured answer.

Compared *Second step* at 1280 × 820, 960 × 640 and 800 × 540. All 64 synthetic frames across eight scenes, including increased contrast at 1280, matched the earlier client samples byte for byte. The card is solid because GPUI cannot blur its own window. The review app uses its sample workspace and standard focus ring. In short windows the middle scrolls so the choices stay in view and a field error appears beside the totals. The drawing shows one image. Additional image rows, **New** and fingerprint prefixes identify exactly what changes.

## 2.3 Request outcomes

The [request tests](../../../../crates/workspace-ui/src/request/tests.rs) hold the answer or **Check again** while access ends or a terminal denies the request. For [#126](https://github.com/upmaru/opsmaru-desktop/issues/126), a confirmed result takes precedence. Otherwise the first end stays visible and announced, with focus on **Close**. No second answer goes out. Late replies, edits to hidden fields and events for other requests cannot replace the result.

The tests also cover double presses, Return, held Return, Escape, the one-second wait after a change and previews that cannot be read. A canceled or unsent answer after the deadline leaves only **Close**, even without an end notice.

All eight orders of progress, reply and optional approval notice keep matching project progress. After an uncertain denial, **Check again** can find a matching approval elsewhere without sending another answer. A known denial, expiry or loss of access still ends the request.

Reopening after the deadline requires a matching approval given in time. An older reply cannot undo a later step. After **Try again**, a repeated stop cannot offer a second retry. A new failure on the same step or a later step still shows. Closing leaves the opening under way. **Cancel** stops it.

On Apple Silicon macOS, 78 request tests passed at `c954de8`, 82 at `a81e635` and 86 at `7eb97df`.

At `0f160ba`, the tests clicked twice in the same place at 800 × 540, with a refused normal or an unsent answer between clicks. Neither **Approve once** nor **Deny** could take the second click. A fresh click or key worked after one second. Tests also covered an earlier approval elsewhere, **Show projects** after expiry, an invalid suggestion in the menu bar and three ways an unreadable request ends. All 40 frames across five scenes, including the refusal and unsent answer, matched `ed3c6c7` byte for byte. The four samples below were unchanged.

At `30b3204`, 92 request tests passed. **Check again** confirmed a container approval after a denial, expiry or loss of access during the check. The card reported approval for both choices without claiming creation. Mismatched saved progress opened no card and left focus alone. A click where **Cancel** had been could not press **Try again** when it appeared. A fresh click worked one second later. All 64 frames across eight scenes matched `ed3c6c7` byte for byte. The four samples below were unchanged.

At `b3168f5`, 89 request tests passed. A checked project approval kept progress in either order. Tests reopened a card and clicked where **Try again** had been before **Cancel** moved there. Neither action canceled the project. All 64 frames across eight scenes matched `ed3c6c7` byte for byte, and the four samples below were unchanged.

Tests at `a81e635` press **Close** or **Check again** across a change to project progress. A delayed click or immediate Return cannot cancel the project or retry a step. A fresh press after one second works with the keyboard and pointer. Escape still dismisses the card.

Tests at `7eb97df` press Return twice on approval and retry, and when focus returns to **Deny**. The second press cannot cancel the project or send a denial. A matching answer read by **Check again** leaves its origin unstated, both on screen and in the announcement. All 56 frames across seven scenes for progress, unknown answers and denials matched `ed3c6c7` byte for byte.

All 136 frames at `ed3c6c7` matched `92ca06f` byte for byte. At `08a2009`, 40 frames across five scenes, including the stopped step in the window and panel, matched the previous run. The four samples below also matched byte for byte. At `a81e635`, all 48 frames across six scenes for project progress, unknown results and answers elsewhere matched `ed3c6c7`.

Compared *Card, further states* and *Card, ended* at 1280 × 820, 960 × 640 and 800 × 540. The 17 scenes also include increased contrast at 1280. The solid card uses the review workspace and standard keyboard focus ring. The middle scrolls in short windows to keep the choices visible. The unreadable warning uses an empty place because the preview cannot establish what the agent asked for. The loss during confirmation happened at 10:48 in the sample below. The separate loss after sending keeps 10:49 from the drawing.

| Sample at 800 × 540 | Light | Dark |
| --- | --- | --- |
| Unreadable request | [Light](request-outcomes/RequestUnreadable-800-light.png) | [Dark](request-outcomes/RequestUnreadable-800-dark.png) |
| Access ended during confirmation | [Light](request-outcomes/RequestLateNoAccess-800-light.png) | [Dark](request-outcomes/RequestLateNoAccess-800-dark.png) |

## 4.1 Actions in History

The [action tests](../../../../crates/workspace-ui/src/history/actions/tests.rs) cover owner and settings denials, refusals with and without both readings, expiry, approval, failure, reopening and a request without a project. A refusal offers no answer and adds nothing to the waiting list.

The tests cover a change of day and separate filters and selections. **Read again** keeps the latest 50,000 actions. When a search hides a gap, the page still warns that earlier actions are missing. A late search cannot replace a newer one. Closing or hiding History, changing installation or losing access cancels searches and drops the details. Gateway requests alone have no switch.

**Read again** and time zone changes keep the first visible action and its position within the row or day heading, even when the selected action is elsewhere. The tests cover visible and offscreen selections, a new entry on the same day, a new day, an entry hidden by the filter and the oldest entry leaving a full list. A new search starts at the top and reveals a surviving selection.

The accessibility tree reports the count after typing pauses, including an empty result and any gap hidden by the search. Moving the selection announces its position. Each step has a label with the event and local time. A request that crosses local midnight shows both dates.

### Comparison with *History, refused*

All five [sample scenes](../../../../crates/design-review/src/history.rs) opened by name. We compared the offscreen renders in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540 with the approved screen.

- The list shows only project and container requests, as agreed in [choice 6](../proposal.md#owners-choices). The subtitle and the note below the list describe that scope. The note stays visible while scrolling.
- The existing sidebar, Find button, agent icon and status labels keep the shared workspace appearance. In the smallest window, the time sits above the status to make room for the action. Long lines shorten with an ellipsis. The panel keeps the details.
- The operator sees wanted and remaining memory together only when both were supplied. The sample has no overall allowance or memory settings destination, so it shows neither a calculated total nor a settings button.
- The completed line ends with **You approved.** and fits at 960 px with details open. In **ActionsMissing**, the two dates sit below their steps so they fit at 800 px. Same-day steps keep the time beside the text.

### Checks by revision

- At `4d2efa7` the full local macOS workspace run included 41 History tests and 33 design review tests. The build, binary isolation, formatting, Clippy and OpenSpec checks passed. The [Desktop run for `4d2efa7`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52804157473) passed on macOS arm64 and Linux x86-64 and arm64.
- At `b09dcf6`, 42 History tests and two design review tests passed. All six offscreen renders matched the earlier local images byte for byte. Formatting, Clippy for the two affected crates and strict OpenSpec validation passed. In the [Desktop run for `b09dcf6`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52813284817), the **Test without product services** step passed on Linux x86-64 and arm64.
- Five additional regression tests failed on `fb95b3b` and passed at `e216d4d`. The 47 History tests include both lists and the same request observed in two time zones. All 33 design review tests, formatting, workspace Clippy and strict OpenSpec validation passed.

## Ready

The review app supplies invented grants. Production still uses the direct texts. **Open a project…** simulates a result for the selected agent. Without that ability Ready shows terminal instructions. Neither path runs a command.

### Screen comparison

Compared **Ready, first request** (`ReadyFirstRequest`) and **Ready, look only** (`ReadyProjectLookOnly`) with the approved pictures in Light and Dark at 1280 × 820, 960 × 640 and 800 × 540. All twelve frames used the first-run layout. The initial rebuilt frames matched the reviewed images byte for byte.

- The review canvas is flat and marked **SAMPLE DATA**. It omits native window decoration.
- The existing Ready controls, tab names, client versions, access details, removal action and footer stay available. The command uses the bundled helper and an invented token path. The first request names the selected client and emphasizes what to ask, following [the Ready design](../design.md#11-ready).
- The picture scales down at the largest size and disappears at the smaller sizes to keep the instructions in view. The body can scroll at the smallest size. The footer actions stay in view.

### Coverage

The Ready tests inspect the headless accessibility tree for Claude Code, Codex and Other MCP client. They check the original requests and switch wording, the project request and terminal fallback, and the selected agent after a simulated project opens. The Now and map tests compare direct and project access with no projects, one or several. Pending access, a pending withdrawal, a new agreement and no answer from exOS each have their own wording.

In the initial run on macOS arm64, all 42 Ready tests and six focused map tests passed offline. These include an old changes token with a failed and then successful renewal, retry without renewed agreement, uncertain access before and after disconnection, and a current token alongside an earlier one.

At `ba6be11`, the full offline workspace run on macOS arm64 passed 1,181 tests with four ignored. Two helper state tests failed on the first attempt and both passed in the full rerun. All 18 strict OpenSpec checks passed.

The [native checks at the same commit](https://github.com/upmaru/opsmaru-desktop/actions/runs/52810767821) passed on `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`. They covered formatting, a clean build, isolation, workspace tests, Clippy and candidate verification. Live routing, hardware and release checks are separate.

### Ready follow-up after `3d2a674`

- On the project route, Ready now says **Current token ends** on screen and in the live region. The date belongs to the token. Only a project report can confirm when exOS ends access. The direct route keeps **Until**.
- The token list covers all three agents, even after a failed change and a failed read. Tests cover **Try Again**, reopening Ready, an unchanged token, an earlier token outside the agent’s file and a change on another tab. On a confirmed downgrade or loss of the current token, earlier projects wait for confirmation from exOS.
- Changing the installation, product or known owner or target clears the old access. An open Ready page can show **Access not known** and offer **Try Again**. Connecting for the first time or reconnecting to the same identity does not itself clear access.
- After **Remove Access**, an agent that needs a new agreement has no token. Ready does not claim it can look. **Copy** defaults to look-only access. The agent can ask for projects only after the owner turns on **Allow changes** and the helper issues a working token. The review app remembers removal and reissue within one project scene and starts afresh on the next visit to the scene.

The updated first-run samples show the current token wording in [First request, Light](ready/ReadyFirstRequest-1280-light.png), [First request, Dark](ready/ReadyFirstRequest-1280-dark.png), [Look only, Light](ready/ReadyProjectLookOnly-1280-light.png) and [Look only, Dark](ready/ReadyProjectLookOnly-1280-dark.png).

The local comparison used Light and Dark at 1280 × 820, 960 × 640 and 800 × 540. All 12 first-run and 48 Connect an agent images kept their initial appearance after the sample adapter began remembering changes. Six more images show **ReadyAgreeAgain** after removal.

The offline run on Apple Silicon macOS passed all 667 workspace UI library tests, including 62 Ready tests, and all 34 design review tests. Formatting, workspace Clippy for all targets with warnings denied and all 18 strict OpenSpec checks passed. Hosted checks for these revisions remain separate.

## 6.1 Waiting requests on Now

The six [review scenes](../../../../crates/design-review/src/waiting.rs) show a project, a container, two and nine requests, a last known list and a full ring.

The [Now tests](../../../../crates/workspace-ui/src/now/waiting_tests.rs) cover the following behavior.

- The earliest deadline comes first. Equal deadlines use the request ID to keep the order stable. The sentence, row and announcement distinguish tomorrow from today. Fixed UTC and UTC+07 clocks cover a two-minute wait across local midnight and New Year.
- Each new ID contributes one announcement, even when two requests have identical words. Repeating a list or changing an unrelated notice does not repeat the announcement. A request first seen as last known gets its first announcement when it becomes current.
- Arrival leaves focus alone. **Review request** and the rows identify the intended request by pointer or keyboard. Reordering keeps the selected ID. An earlier arrival keeps focus on **Review request**. A press held across a redraw cannot open a replacement row or a request on another host that reused the ID.
- The review callback can immediately replace the list. The page checks the host and deadline again before calling it. Expired rows leave both current and last known lists without another read.
- A full ring keeps all its places. An agent at the gate does not acquire access. With all three agents connected, other MCP clients use [one shared access](../../../../crates/observation/src/pairing.rs) and one place on the ring. Once the last request ends, the ordinary page returns.
- Last known requests stay gray and have no action. Changing the host or losing access clears them. Omacus shows none.

### Comparison with *Now, a project* and *Now, a container*

We compared offscreen renders in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540. The project comparison uses the visible page behind the approved card and the [written design](../design.md#matching-the-approved-design).

- The project leaves a place empty. A container gets a dashed outline only at a known free place. The [ring test](../../../../crates/workspace-ui/src/scene/view.rs) checks that the outline fits below the neighboring label at three scales.
- The sentence and list use the request kind, agent, known project and local deadline. They omit repository details, text from the agent and the sealed container name. With the clock fixed at 10:46 UTC, the project ends at 10:46 tomorrow and the container at 10:51 today. No sample container request waits more than five minutes.
- Now uses the same exOS project access as [Ready](#ready) and the map. Only Codex can look at `shop`. Claude Code and Other MCP client have no projects. A pending request gives neither of them access.
- At narrower widths the heading sits above the ring. Scroll to see **In progress**. At 800 × 540 the ring omits its labels. The heading and the list still name the agent.
- The button and rows report the selected ID. The card over the page, the number beside Now and the **+** beside Projects belong to task 6.2.

| Sample at 1280 × 820 | Light | Dark |
| --- | --- | --- |
| Project request | [Light](now/WaitingProject-1280-light.png) | [Dark](now/WaitingProject-1280-dark.png) |
| Container request | [Light](now/WaitingContainer-1280-light.png) | [Dark](now/WaitingContainer-1280-dark.png) |

### Verification scope

For `8214b8e`, [Desktop](https://github.com/upmaru/opsmaru-desktop/actions/runs/52816439995) passed on Apple Silicon macOS and Ubuntu 24.04 on arm64 and x86_64. Each job built from a clean checkout, ran the tests without product services, verified its native candidate and retained it for review. [OpenSpec](https://github.com/upmaru/opsmaru-desktop/actions/runs/52816500868) passed on the same revision.

The initial offline workspace build, formatting, all-target Clippy with warnings denied, all 18 strict OpenSpec checks and all 17 Python fixture tests passed. The binary isolation check found all six scene names in the review app and none in the desktop product. All six opened by name.

The initial run passed in both UTC and Asia/Bangkok. Its 13 tests comprised 12 in `waiting_tests.rs` and the ring outline test in `scene/view.rs`. The sample test checked all nine request lifetimes and verified that no requester uses the existing grant.

The initial workspace test command passed, including the separate native checks for focus, fonts, layout and drawing. The Rust test harness reported 1,186 passes, including 72 Now and ring tests and 34 design review tests. Four tests are marked ignored. Two run through parent tests. The disk image check and ten-minute load test did not run.

After `8214b8e`, two tests covered returning to Now. The review fixes after `3084552` added seven more. All 21 tests in `waiting_tests.rs` passed locally in both UTC and Asia/Bangkok. The local runs passed all 659 workspace UI library tests and 34 design review tests. All 36 offscreen renders matched the earlier images byte for byte.

After `20845a7`, all 23 waiting tests passed in UTC and Asia/Bangkok. A partial instance list leaves the dashed outline out until a complete list confirms room. The picture description uses the same words as the heading for another MCP client. Focus returns to Now when the selected row leaves. The timer uses the earlier of local midnight and the first deadline. Tests advanced the wall clock without advancing the timer, then checked redraw, window activation and a queued press. All 661 workspace UI library tests and all 34 design review tests passed. All 36 offscreen renders matched those of `20845a7` byte for byte. Actual sleep and wake remain untested.

At `29902d1`, jumping the wall clock ahead without advancing the timer could leave focus on a missing control. The follow-up checks deadlines before the frame decides where focus belongs. Three regressions cover a selected row with another request remaining, the last row and the last **Review request** button. Focus returns to Now. Releasing a held Enter key does not open another request. All 26 waiting tests passed locally in UTC and Asia/Bangkok, along with 664 workspace UI library tests and 34 design review tests.

The follow-up to `1d7f305` checks the live region at local midnight and after an existing request changes. When the day, time zone or a row changes, the app drops the earlier details. The request stays in the list with its current deadline. Only new IDs get an arrival announcement. All 28 waiting tests passed locally in UTC and Asia/Bangkok. The workspace UI library passed 666 tests and design review passed 34.

At `74cd3ba`, all 30 waiting tests passed in UTC and Asia/Bangkok. New arrivals leave an unchanged notice out of the announcement. An idle page checks the clock at least once a minute while requests wait. The 257 focused workspace tests covered Now, the map, Ready, requests and the ring. All 35 design review tests passed, including the access and deadline checks for all nine sample requests.

All 36 frames were compared again at `74cd3ba`. The 12 at 800 × 540 were unchanged. At the two larger sizes the only changes were to the Codex label and, where visible, the current token expiry line.

The visual comparisons and local test counts cover macOS. Linux coverage comes from the hosted checks. VoiceOver, live product integration, hardware qualification and release remain separate.
