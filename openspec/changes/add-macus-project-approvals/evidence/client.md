# Client tests

With fixtures and sample data only. Nothing here was run against Macus or on hardware for this record.

| Task | Date | Checked | Not checked |
| --- | --- | --- | --- |
| 2.1 | 30 December 2026 | On Apple Silicon macOS: the words of each kind and reason, and the layout, in `crates/workspace-ui/src/request/tests.rs`. Every state was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
| 2.2 | 31 December 2026 | On Apple Silicon macOS, 50 request tests passed at `e646c9a`. Compared [the second step](#22-the-second-step) in Light and Dark offscreen. The [Desktop run for `c98585d`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52889721489) passed on macOS 26 arm64 and Ubuntu 24.04 x86-64 and arm64. | VoiceOver, a window on a screen, product integration, hardware qualification and release |
| 2.3 | 31 December 2026 | On Apple Silicon macOS, all 97 request tests passed at `0f160ba`. Compared [request outcomes](#23-request-outcomes) in Light and Dark offscreen at the revisions below. The earlier [Desktop run for `dce1981`](https://github.com/upmaru/opsmaru-desktop/actions/runs/52928446417) passed on macOS 26 arm64 and Ubuntu 24.04 x86-64 and arm64. [OpenSpec validation](https://github.com/upmaru/opsmaru-desktop/actions/runs/52928454987) passed at the same commit. | Hosted checks for this revision, VoiceOver, a window on a screen, product integration, hardware qualification and release |
| 2.4 | 31 December 2026 | [The card for the menu bar](#24-the-card-for-the-menu-bar) on Apple Silicon macOS at `c004b00`. Eleven scenes drawn offscreen in Light and Dark at three sizes. | Hosted checks, Linux, VoiceOver, a window on a screen, a panel in the menu bar, product integration, hardware qualification and release |
| 2.5 | 31 December 2026 | [Keyboard and assistive technology](#25-keyboard-and-assistive-technology) on Apple Silicon macOS at `c004b00`, with the accessibility tree of the app. | Hosted checks, Linux, VoiceOver, a window on a screen, a panel in the menu bar, product integration, hardware qualification and release |
| 3.1 | 31 December 2026 | [Agents and facts of a project](#31-agents-and-facts-of-a-project) on Apple Silicon macOS. Includes delayed reads, 26 scenes drawn offscreen in Light and Dark at three sizes, and a [List layout check](#list-beside-project-details). | Linux, VoiceOver and a window on a screen |
| 4.1 | 31 December 2026 | On Apple Silicon macOS at `e216d4d`, 47 History tests passed. Checked [Actions in History](#41-actions-in-history) in 30 offscreen renders. | Hosted checks at this revision, VoiceOver, a window on a screen, product integration, hardware qualification and release |
| 5.1 | 31 December 2026 | [Ready](#ready), the agent panels on Now and the map, and offscreen frames. Native checks passed at `ba6be11` on Apple Silicon macOS and Linux x86-64 and ARM64. | Hosted checks for the latest revisions, VoiceOver, Orca and a window on a screen |
| 6.1 | 31 December 2026 | [Waiting requests on Now](#61-waiting-requests-on-now) on Apple Silicon macOS. Six scenes drawn offscreen in Light and Dark at three sizes. Hosted checks passed for `8214b8e` on Apple Silicon macOS and both Linux targets. | Hosted checks for the latest review fixes, VoiceOver, a window on a screen |
| 6.2 | 31 December 2026 | [Request cards and the sidebar](#62-request-cards-and-the-sidebar) and the [cards of projects](#cards-of-projects-in-the-window) on Apple Silicon macOS. Synthetic keyboard, pointer and access checks. Light and Dark at three sizes offscreen. | Hosted checks, Linux, VoiceOver, Orca, a window on a screen and product integration |
| 6.3 | 31 December 2026 | The guides for [Now](../../../../docs/workspace/now.md#requests-that-wait) and the [workspace](../../../../docs/workspace/README.md#cards-over-a-page) describe requests and cards, with the differences from the pictures *Now, a project*, *Now, a container* and *Sidebar, +* | Nothing |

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

## 2.4 The card for the menu bar

The [request tests](../../../../crates/workspace-ui/src/request/tests.rs) draw the card 420 wide with names of 63 characters in four kinds of request. Nothing is wider than its room. Two images whose names differ only at their end are both shown in full, on several lines. Before, both ended with the same ellipsis. Only the question can end with an ellipsis.

The third choice sends nothing and leads to a card in the window with the second step. The same way is tested in the review app.

Compared *Panel* for opening a project, joining, going beyond the normal and the first container, side by side in Light and Dark at 1280 × 820. The line breaks of the questions, the lines below them and the amounts now match. The [guide](../../../../docs/workspace/requests.md#differences-from-the-approved-pictures) lists what still differs. Every scene of the narrow card was also looked at in Light at 800 × 540 and in Dark at 960 × 640, and two with increased contrast. The choices stay in view.

All 52 scenes were drawn before and after this change. The 328 frames of the card in the window are the same byte for byte. The 88 frames of the narrow card changed.

| Sample | Light | Dark |
| --- | --- | --- |
| Beyond the normal, 1280 × 820 | [Light](request-panel/RequestAbovePanel-1280-light.png) | [Dark](request-panel/RequestAbovePanel-1280-dark.png) |
| Joining a project, 960 × 640 | [Light](request-panel/RequestJoinPanel-960-light.png) | [Dark](request-panel/RequestJoinPanel-960-dark.png) |

## 2.5 Keyboard and assistive technology

The [request tests](../../../../crates/workspace-ui/src/request/tests.rs) cover:

- The card is a dialog named by its question. Every button, heading, point and field has a name. An amount and its normal are one phrase.
- Tab stays inside the card, also over a page with a control of its own.
- The focus returns to the control from before in eight cases: Escape, a denial, Escape while an answer is on its way, a request that ended, Escape from a field of the second step, **Cancel** of an opening project, the way to the window and the way to the projects. If something else has the focus by then, it keeps it.
- One minute before the end the card says so once. The text does not change while the time runs down.
- Every text has a contrast of at least 4.5 on what is behind it, and the focus ring of at least 3 on the card, in Light, Dark and both with increased contrast.

The frame of [#154](https://github.com/upmaru/opsmaru-desktop/pull/154) keeps its own return target, because it also closes cards without the owner. It hears that a card is done after the card has returned the focus, so its choice counts. All 850 workspace UI library tests passed on a local merge of `5cb4896` with its `eb806a3`.

At `c004b00`, 826 workspace UI library tests, including 112 for requests, and all 38 design review tests passed. Formatting, Clippy for both crates with warnings denied and all 18 strict OpenSpec checks passed.

## 3.1 Agents and facts of a project

Checked `4d5a80b` on Apple Silicon macOS with cached dependencies. The review app uses invented projects.

| Case of the task | Test in `crates/workspace-ui/src/project/agents/tests.rs` | Scene in the review app |
| --- | --- | --- |
| One agent | `one_agent_stands_below_the_instances_and_the_facts_beside_them` | `ProjectOneAgent` |
| Two agents | `with_two_agents_the_largest_total_counts` | `ProjectTwoAgents` |
| No agents | `without_an_agent_the_page_says_so` | `ProjectNoAgents` |
| Can only look, access not confirmed | `looking_and_not_confirmed_are_not_the_same` | `ProjectLookOnly`, `ProjectNotConfirmed` |
| No normal | `an_agent_without_a_normal_says_so` | `ProjectNoNormal` |
| A total that is exceeded, a container without a limit, nothing read yet | `no_number_is_invented`, `an_amount_is_exact_or_in_smaller_units` | `ProjectExceeded`, `ProjectNoLimit`, `ProjectNotRead` |
| Empty, and opened from the sidebar with the mouse and the keyboard | `an_empty_project_keeps_its_agents`, `an_empty_project_opens_from_the_sidebar` | `ProjectEmpty`, `ProjectEmptyWaiting` |
| A container that waits, which is no instance and has no name here | `what_waits_is_never_an_instance`, `the_place_begins_a_row_of_its_own_if_the_last_is_full` | `ProjectOneAgent`, `ProjectEmptyWaiting` |
| Many that wait, also in the list, in an empty project and as last known | `however_many_wait_there_is_one_place` | `ProjectManyWaiting`, `ProjectManyWaitingList`, `ProjectLastKnown` |
| What waits before the details are read, and after they were dropped | `what_waits_is_known_without_the_details` | `ProjectNotRead` |
| A folder | `a_folder_is_called_a_folder` | `ProjectFolder` |
| Made by the owner | `a_project_of_the_owner_has_no_repository_and_is_not_closed_here` | `ProjectOwn` |
| Gone from Incus, also while the list still has its instances | `a_project_that_is_gone_is_not_an_empty_one`, `older_rows_do_not_bring_a_gone_project_back`, `a_gone_project_opens_from_the_sidebar_too` | `ProjectGone`, `ProjectGoneRows` |
| Limits that may be old | `limits_that_may_be_old_are_read_again_only_when_asked` | `ProjectMayBeOld` |
| Last known values, and Macus answers again | `last_known_values_cannot_be_changed`, `values_stay_while_macus_is_away_and_need_a_reading_after` | `ProjectLastKnown`, `ProjectReturned` |
| Another installation, denied, no access to workloads | `another_installation_and_lost_access_drop_everything` | |
| Another project with the same name | `a_replacement_with_the_same_name_gets_nothing_of_the_old_one`, `an_older_wish_does_not_reach_the_replacement` | |
| Replies after access loss, a return to the same page, a newer catalog or another read | `another_installation_and_lost_access_drop_everything`, `returning_to_the_same_page_does_not_revive_a_read`, `a_read_cannot_overwrite_a_new_catalog_or_another_id`, `only_the_newest_read_can_answer_once_for_its_own_project` | |
| Failure and retry, two projects after reconnecting | `a_failed_read_needs_an_owner_retry`, `reading_one_project_after_reconnecting_leaves_the_other_stale` | |
| Leaving the page, an open instance, a hidden window | `details_are_in_memory_only_while_the_page_shows_them`, `a_window_that_shows_again_reads_nothing_by_itself` | `ProjectNotRead` |
| A project without agents, `default`, Docker | `other_projects_stay_as_they_were`, `without_a_source_there_is_nothing_and_without_a_way_no_button` | `ProjectOther` |
| Selecting an instance and going back | `an_instance_takes_the_place_of_the_facts_and_gives_it_back` | `ProjectInstance`, `ProjectInstanceBack` |
| Keyboard and small windows | `tab_goes_from_the_instances_to_the_agents_and_then_to_the_details`, `the_focus_stays_on_the_page_when_its_button_goes`, `every_agent_can_be_reached_in_a_small_window`, `add_an_agent_works_with_the_keyboard` | `ProjectAdd`, `ProjectList`, `ProjectLongNames` |

Every scene was drawn offscreen in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540. All 156 files matched the renders from `c288696` byte for byte. `ProjectOneAgent` was compared with the screen *Project page*.

In the samples a project gives each agent what its access to Macus allows. `a_project_and_the_access_of_its_agents_agree` in `crates/design-review/src/projects.rs` tests that for every scene.

Before the read guard, each rule about dropping data, another project, a gone project, the sidebar and Macus answering again was taken out of the code once. So were the rules about how many wait, and the agreement of a sample with the access of its agent. At least one of these tests failed each time.

| Check | Result |
| --- | --- |
| Format, locked build of the workspace, isolation, Clippy with warnings denied | Passed |
| Project tests | 38 passed, including replies delivered after the page, installation or catalog changed |
| Workspace tests | 1,211 passed, 4 ignored. The separate offscreen checks passed too. |
| Tests of the scripts, strict validation of the plans | 17 script tests and 18 OpenSpec checks passed |

Two helper tests needed permission to inspect their own temporary child processes with `ps`. Both passed on the rerun. Linux and the candidate were not built locally.

### List beside project details

On Apple Silicon macOS at `820d6a1`, all 70 focused tests of projects, instance details and instance lists passed. The two new tests failed on the previous code. `the_list_fits_beside_project_and_instance_details` checks opening List, selecting an instance, dismissing its details and resizing. `only_visible_details_take_room_from_the_list` checks that removing project details restores the full table and that `default` keeps it.

We compared 12 offscreen renders of `ProjectList` and `ProjectManyWaitingList` in Light and Dark against the earlier samples. At 800 × 540, Name and Status now fit without scrolling sideways. At 960 × 640, Type fits too. At 1,280 × 820 all four columns fit, and the four files matched the previous renders byte for byte.

All 659 `workspace-ui` library tests passed, including the 70 above. Formatting, the locked workspace build, isolation and all-target Clippy with warnings denied passed. The full workspace test count above belongs to `4d5a80b`.

### Project access across pages

After merging `develop` at `0401d6d`, the project samples use the same invented memberships on Ready, Now and Map. Last known access and access after a connection returns stay unconfirmed. A missing Incus project gives no working access. Older or unread limits leave current memberships intact.

The [project scene tests](../../../../crates/design-review/src/projects.rs) follow Codex through all three views with unconfirmed, look-only and container-request access. A separate grant to Claude Code gives Codex no access.

On Apple Silicon macOS, all 717 `workspace-ui` library tests and 37 `design-review` tests passed offline. Formatting, all-target Clippy with warnings denied and 18 strict OpenSpec checks passed. All 156 offscreen project renders matched the previous samples byte for byte in both themes at all three sizes. This check used only sample data.

### Leaving a project during a read

Three [project page tests](../../../../crates/workspace-ui/src/project/agents/tests.rs) failed on `dfd8f0d`. A replacement client now offers **Read again** and ignores the old reply even while the new read is pending. First-run setup drops project details. A project gone from Incus closes an open instance and an older link to the instance leads to the gone project. Another test covers leaving Ready and reading details once.

All 721 `workspace-ui` library tests and 37 `design-review` tests passed offline on Apple Silicon macOS, along with formatting and all-target Clippy with warnings denied. These checks used sample data.

### A project that takes another project’s name

Four new tests failed on `e4e3605`. The [action test](../../../../crates/workspace-ui/src/actions_tests.rs) checks that a Stop question loses confirmation immediately, focus returns to Close and a delayed answer cannot restore the action. The [shell test](../../../../crates/workspace-ui/src/shell_tests.rs) checks that the old sample console and its pending question close together.

The [project tests](../../../../crates/workspace-ui/src/project/agents/tests.rs) check that only the visible project keeps its details, in either catalog order. Choosing the same project keeps a manual read in progress, including after reconnecting. Closing an instance when its project disappears reveals the supplied recovery command. The test also checks that hiding or covering the page clears that command.

On Apple Silicon macOS, 725 `workspace-ui` library tests and 37 `design-review` tests passed offline. Formatting and all-target Clippy with warnings denied passed. This check used simulated interactions. The render comparisons above belong to the earlier revisions.

### A project omitted from the agent catalog

Twelve focused headless tests passed offline on Apple Silicon macOS. Three new cases cover an omitted project while an instance is selected, a Stop confirmation has focus or a sample console has an open question. The ordinary instance row remains available, the old selection and console close, and even a late answer cannot restore confirmation. Only an explicit **Gone from Incus** report hides the row and shows a supplied recovery command. The behavior was already present at `b6086f9`.

### A later catalog and changing pages during a press

After integrating `develop` at `f4472a1`, the [project tests](../../../../crates/workspace-ui/src/project/agents/tests.rs) reproduced two problems. A later catalog started a reading for a project omitted from an earlier list. A mouse press on **Add an agent** could finish on a different project after direct navigation. The tests now check both fixes, a delayed first list, **Read again**, changing projects with the keyboard and a fresh press on the new project.

On Apple Silicon macOS, 85 project and 30 waiting request tests passed offline. These are sample checks only. No new frames were drawn for the change to event handling.

### A project beyond the instance list limit

On `f069af0`, `a_truncated_list_cannot_say_a_project_is_empty` failed when the first 10,000 instances belonged to another project. It now checks the title, heading, explanation and announcement, the agents and waiting request, an explicit **Gone from Incus** and a complete list with no matching rows. All 86 project and 30 waiting request tests passed offline on Apple Silicon macOS. The sample layouts were unchanged and no new frames were drawn.

### When every agent already has the project

On `b704c92`, the page offered **Add an agent…** even when grants were unknown. The new [test](../../../../crates/workspace-ui/src/project/agents/tests.rs) checks unknown and empty grants, every eligible agent already in the project, a membership waiting for confirmation, an old press, losing the last eligible agent while the row has focus, and a fresh key press when one returns. All 87 project and 30 waiting request tests passed offline on Apple Silicon macOS.

We compared 36 offscreen frames in Light and Dark at the three review sizes. The row disappears in `ProjectTwoAgents`, `ProjectLookOnly`, `ProjectNotConfirmed` and `ProjectMayBeOld` because both agents already belong. In `ProjectLastKnown` the grants are unknown. Sixteen frames changed where the row was visible. The other 14 and all six `ProjectAdd` controls matched the earlier renders byte for byte.

Samples at 1,280 × 820 with invented data

| Case | Light | Dark |
| --- | --- | --- |
| Both agents already belong | [Light](project/ProjectTwoAgents-1280-light.png) | [Dark](project/ProjectTwoAgents-1280-dark.png) |
| Another agent can join | [Light](project/ProjectAdd-1280-light.png) | [Dark](project/ProjectAdd-1280-dark.png) |

### Differences from the screen

| Difference | Reason |
| --- | --- |
| The same icon for every agent | The app has no other icon for an agent. |
| No tasks and no web address | The design leaves them out. |
| No "is working" on a tile | The list of instances does not know it. |
| The bar does not count the container that waits | It is not made yet, so it is no instance. |
| The outline says "New container" and not the name that the agent wants | The name is in the sealed preview, which nothing opens before the owner opens the card. Now leaves it out for the same reason, as sections 2 and 9 and the known differences of the design say. The count in the live topic is enough here. |
| One outline for all that wait, with their number | Agents decide how many requests there are, so the number must not decide how much is drawn. |
| Memory and disk are what the containers may use, with a line that says so | The design has decided that. The app has no reading of the whole project. |
| The line below the instances stays | It says where start and stop are, as on every page of a project. |
| **Remove…** stands below the words in a small window | Beside it the words had 90 px. |

### Not done

- The rings of the new controls are not in the test that measures the contrast of every ring. That test opens a page from its shared list, which has no such project. Only the ring of **Add an agent…** has a test here, for its place and size in both looks.
- The outline of what waits cannot be pressed. The card that it would open is not on this page yet.
- `lib.rs` does not name the types of a project and of a change yet, so only this crate can match on a change.
- The buttons open nothing in the product. Their cards are in [3.2](#32-cards-that-change-a-project).

## 3.2 Cards that change a project

Checked `c2f7a30` on Apple Silicon macOS with cached dependencies. The review app uses invented projects, and its answers are invented too. Nothing was sent to a Macus.

| Case of the task | Test in `crates/workspace-ui/src/project/card/tests.rs` | Scene in the review app |
| --- | --- | --- |
| A link with a token | `what_can_have_a_password_in_it_is_a_link`, `a_link_does_not_stay_anywhere`, `a_link_is_refused_for_a_new_repository_too` | `ProjectOpenLink` |
| An address with a host | `an_address_has_an_owner_and_a_name`, `an_address_with_a_host_goes_out_as_it_is` | `ProjectOpenHost` |
| An address that is refused, or not complete | `an_address_that_macus_refuses_can_be_corrected`, `an_address_that_is_not_complete_is_a_mistake_after_the_field` | `ProjectOpenRefused`, `ProjectOpenPart` |
| A repository that has a project | `a_repository_that_has_a_project_leads_to_it` | `ProjectOpenExists` |
| No agent with access | `without_an_agent_the_card_leads_to_connecting_one`, `an_agent_that_loses_its_access_is_not_chosen_any_more` | `ProjectOpenNoAgent`, `ProjectAddNoAccess` |
| A waiting request that would end | `a_card_says_what_happens_to_the_containers`, `a_card_says_only_what_is_known`, `many_names_and_requests_stay_short` | `ProjectRemoveAgent`, `ProjectClose` |
| An answer that is not confirmed | `an_answer_that_is_not_confirmed_is_only_checked`, `the_question_names_the_agent_that_was_sent` | `ProjectOpenUnknown`, `ProjectCloseUnknown`, `ProjectCloseNotKnown` |
| The first focus on **Cancel** | `every_card_starts_on_cancel_and_return_changes_nothing` | Every card |
| A double press, a held key | `each_wish_goes_out_once_and_names_the_project`, `a_double_click_sends_once`, `the_card_itself_sends_and_checks_once`, `a_held_key_does_not_say_yes` | `ProjectOpenSending` |
| Keyboard only | `a_project_opens_with_the_keyboard_only`, `tab_does_not_leave_the_card`, `escape_closes_every_card_also_from_the_field` | |
| Names, roles and a result that is announced once | `every_part_has_a_name`, `a_result_is_announced_once` | |
| Another project with the same name | `a_project_with_the_same_name_gets_nothing` | `ProjectCloseReplaced` |
| A change meanwhile, a project or agent that is gone | `a_change_shows_again_and_a_quick_yes_does_not_count`, `a_change_waits_for_the_answer_that_is_under_way`, `a_project_or_agent_that_is_gone_leaves_only_close` | `ProjectCloseChanged`, `ProjectCloseGone` |
| Not confirmed by macOS, not sent | `without_touch_id_nothing_changes`, `taking_access_away_asks_for_no_fingerprint` | `ProjectAddNotSent` |
| A small window | `only_the_middle_scrolls_in_a_small_window` | Every card |

After pasting a link, the test looks for its password in the field, in everything that assistive technology gets, in the announcement and in Undo. The types with private text cannot be printed, which `private_text_cannot_be_printed` checks when it compiles. The clipboard still holds what the owner copied.

The page behind a card shows an answer that is not known. `a_change_that_is_not_confirmed_needs_a_reading` and `a_change_that_is_not_confirmed_belongs_to_one_project` in `project/agents/tests.rs` test it. In `crates/design-review/src/projects/cards.rs` the tests press the buttons of a page, and check that the focus comes back and that a card and its page have the same facts.

Twelve rules were taken out of the code one at a time, among them the ID of the project, the second of waiting, the new field after a link and the first focus. At least one test failed each time. The rule that **Check again** asks once first had no test of its own, because the button is off then too. `the_card_itself_sends_and_checks_once` was added for it.

| Check | Result |
| --- | --- |
| Format, locked build of the workspace, isolation, Clippy for the workspace with warnings denied | Passed |
| `workspace-ui` tests | 806 passed, 129 of them for projects and 40 of those for the cards |
| `design-review` tests | 42 passed |
| Strict validation of the plans | 18 passed |

Every scene of a card was drawn offscreen in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540, and at the first size with increased contrast. The 208 pictures of the 26 earlier scenes matched those of `6550912` byte for byte.

After merging `develop` at `b36d92b`, format, the locked build, isolation, Clippy, 830 `workspace-ui` tests and the `design-review` tests passed again. The pictures of the cards did not change.

Samples with invented data

| Card | Light | Dark |
| --- | --- | --- |
| Open a project | [Light](project/ProjectOpenByHand-1280-light.png) | [Dark](project/ProjectOpenByHand-1280-dark.png) |
| Add an agent | [Light](project/ProjectAddAgent-1280-light.png) | [Dark](project/ProjectAddAgent-1280-dark.png) |
| Remove an agent | [Light](project/ProjectRemoveAgent-1280-light.png) | [Dark](project/ProjectRemoveAgent-1280-dark.png) |
| Change the repository | [Light](project/ProjectRepository-1280-light.png) | [Dark](project/ProjectRepository-1280-dark.png) |
| Close a project | [Light](project/ProjectClose-1280-light.png) | [Dark](project/ProjectClose-1280-dark.png) |
| A link was removed | [Light](project/ProjectOpenLink-1280-light.png) | |
| The repository has a project | [Light](project/ProjectOpenExists-1280-light.png) | |
| Not known if it closed | [Light](project/ProjectCloseUnknown-1280-light.png) | |
| Another project has the name | [Light](project/ProjectCloseReplaced-1280-light.png) | |

### A reading of another project

Up to `5f5650e` the page kept one unconfirmed change for all projects. Reading another project dropped it, and so did a second one, so the first project looked current again. `0064526` keeps them by the ID of the project. Three tests in `project/agents/tests.rs` check it:

- `reading_another_project_keeps_what_is_not_known`, also when the next reading of the first project fails
- `two_changes_can_be_unknown_at_once`, also when a list leaves one project out, one is gone, and the installation changes
- `an_older_reading_does_not_say_what_became_of_a_change`, for the page itself, another page, a hidden window, an open instance and a lost connection

Each of the six rules behind this was taken out once, and at least one test failed each time. Format, the locked build, isolation, Clippy with warnings denied, 833 `workspace-ui` tests, 43 `design-review` tests and 18 strict OpenSpec checks passed on Apple Silicon macOS.

### Not done

- Nothing in the product opens a card. The window can, which is recorded in [6.2](#cards-of-projects-in-the-window). Reading and changing projects is task 8.4, and showing it is 9.4.
- Macus does not yet refuse a change for a project that was replaced under the same name. The card names the ID that the owner saw, so that Macus can. See [the open issue](https://github.com/upmaru/macus/issues/199).
- The cards were not tried in a real window, with Touch ID or with VoiceOver.
- The measures of a card were a copy of those in `request/view.rs`. Both kinds of cards share them since [6.2](#cards-of-projects-in-the-window).

## 3.3 The guide for projects

The [guide](../../../../docs/workspace/projects.md#what-differs-from-the-approved-pictures) describes the page and the cards, and lists each difference from the approved pictures. The five cards were compared side by side with them in Light and Dark at 1,280 × 820.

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

## 6.2 Request cards and the sidebar

The [frame tests](../../../../crates/workspace-ui/src/workspace/overlay_tests.rs) and [terminal fixture](../../../../crates/workspace-ui/src/shell_tests.rs) use invented data. At `31e58f5`, all 716 workspace UI library tests and all 36 design review tests passed locally. The terminal counts keys and runs no commands.

At `855a2c0`, the follow-up passed 94 focused workspace UI tests and both waiting sample tests locally. The frame keeps a pending answer, **Check again**, opening progress and ended results when a refreshed list omits the request. A failed send cannot reactivate the old card, even if the ID returns. A press on the previous drawing cannot answer a removed request.

The follow-up for last known lists passed 128 focused workspace UI tests locally. When the list becomes last known, the card keeps a pending answer and its result. If nothing was sent, the old card closes without claiming the request has ended. Disconnecting closes the card. A refreshed **+** remains inactive until the window is visible and the owner presses it.

The focus follow-up passed 170 focused tests locally. Replacing a card before redraw carries the original return target across both cards. Settings leaves an unheard arrival for the main window. A refreshed **+** from the same source keeps its keyboard position and rejects an earlier press. Removing it moves the cursor to Now.

- A new request updates the number beside Now and is announced once, including while the owner types in a terminal. If it arrives behind Find or a card on Now, the announcement waits for the dialog to close. Its preview stays out of the list. Last known requests have a muted count and no action.
- The card takes focus on **Deny**. Its keys stay out of the page and the terminal. Escape restores focus. Find and a card cannot open over one another. The shell question takes precedence over a card. An unanswered card closes. **Keep shell** returns to an answer in flight or its result. Hiding the window, losing access or confirming quit discards the card.
- Returning to Map from Find or a card does not repeat an arrival. Hiding the window drops the card and preview. On return, the remaining notices and the offered **+** are still there. Reading a preview requires a new press.
- A different installation or owner and loss of access dismiss the card. A press on **+** cannot move to another installation between press and release. Omacus and a workspace without a source offer none of these controls.
- In **WaitingSidebar**, the 24 px **+** follows History and precedes the first project. Its label is **Open a project**. Only a capable source with an action offers it. Up to `51eff97` this sample only recorded presses. Now the + opens the card from task 3.2, and task 9.4 connects it to Macus. The [other samples](../../../../crates/design-review/src/waiting.rs) can remove an answered notice in memory without changing a project or starting a container.

### Comparison with *Sidebar, +* and Now

Compared the sidebar, Now and both cards in Light and Dark at 1280 × 820, 960 × 640 and 800 × 540. These captures show the synthetic app only.

| Sample | Light | Dark |
| --- | --- | --- |
| **+** with keyboard focus, 1280 × 820 | [Light](frame/SidebarProject-1280-light.png) | [Dark](frame/SidebarProject-1280-dark.png) |
| Project request, 800 × 540 | [Light](frame/OverlayProject-800-light.png) | [Dark](frame/OverlayProject-800-dark.png) |
| Container request, 960 × 640 | [Light](frame/OverlayContainer-960-light.png) | [Dark](frame/OverlayContainer-960-dark.png) |

- The sidebar uses the review app’s solid background, icons and **SAMPLE DATA** label. The capture shows the keyboard focus ring. Hover supplies the tooltip in the drawing.
- The project behind the **+** uses the existing instance page. The project details belong to task 3.1. The samples use their own projects, grants, container counts and times. They omit tasks and web links as in the [design](../design.md#matching-the-approved-design).
- The [Now differences](#61-waiting-requests-on-now) still apply to the contents of the page. The number now appears on every workspace page. The project and container cards use the existing solid surface and a scrolling middle when space is short. Approval in this sample needs no system confirmation because it changes only the invented list.

### Cards of projects in the window

Checked on Apple Silicon macOS with cached dependencies, at the commit that adds this section. Projects, agents and answers are invented, and nothing was sent to a Macus. The product offers no cards, so nothing in the app changes. The [guide](../../../../docs/workspace/README.md#cards-over-a-page) has the rules, and what each answer means after a card was closed.

The first tests are in [`overlay/project_tests.rs`](../../../../crates/workspace-ui/src/workspace/overlay/project_tests.rs), those with a terminal in [`shell_tests.rs`](../../../../crates/workspace-ui/src/shell_tests.rs).

| What | Test |
| --- | --- |
| The + and each button open their card, and the focus goes back | `every_button_opens_its_card_over_the_page`, `a_yes_sends_what_the_card_says` |
| What is not known is left out | `a_card_leaves_out_what_is_not_known`, `the_requests_of_an_agent_are_known_only_from_a_whole_list` |
| Nothing without an offer, or while nobody knows who has access | `without_an_offer_or_the_agents_nothing_opens`, `nothing_opens_in_a_window_that_nobody_sees` |
| One at a time. A request that arrives is counted, and announced afterwards. | `a_card_keeps_the_window_until_it_is_closed`, `a_request_and_find_come_before_a_project` |
| A double press, a held Return, a press that ends on another project | `a_double_press_and_a_held_return_send_nothing`, `a_press_belongs_to_the_project_on_which_it_began` |
| A hidden window, another installation, lost access, a lost connection | `a_card_goes_with_the_window_the_installation_and_the_access` |
| Each answer, with the card open and after Escape | `a_card_that_goes_in_the_moment_of_the_yes_sends_nothing`, `a_reading_from_before_the_answer_does_not_count`, `every_answer_reaches_the_page`, `what_was_sent_goes_on_and_the_page_says_that_nobody_knows`, `checking_again_can_end_the_doubt` |
| An answer after the card, the project or the installation is gone | `a_late_answer_says_nothing_about_another_installation`, `a_late_answer_about_a_project_that_is_gone_shows_nothing`, `a_late_answer_to_the_plus_leads_nowhere` |
| A change while the card is open, and two at once | `an_open_card_hears_what_changes`, `an_open_card_hears_who_has_access`, `an_open_card_keeps_its_agents_while_access_is_not_known` |
| A change just before a wish goes out, or an earlier one that nobody knows about | `no_second_change_goes_out_while_the_first_is_not_known`, `a_yes_to_something_older_does_not_go_out`, `the_frame_looks_again_before_it_sends`, `access_that_ended_or_changed_is_not_given_to_a_project` |
| An opened project shows, and connecting an agent leads back | `an_opened_project_shows_and_connecting_leads_back` |
| The focus if its place is gone or moved | `the_focus_finds_a_place_when_the_button_is_gone`, `what_moves_below_a_card_does_not_take_the_focus` |
| A terminal in use gets no key, and the question before quitting comes first | `a_project_card_takes_keys_from_a_used_terminal_and_yields_to_quit`, `what_was_sent_waits_below_the_question_to_quit`, `a_confirmed_quit_drops_the_card_and_an_opened_project_asks_first` |

Each of the 49 rules behind these tests was broken once in a copy, and at least one test failed each time. Three gaps that this showed have tests now. One of them was a real mistake: a change that was held back took away the mark that nobody knows about the one before it.

The review scenes now open their card with the button in the window and no longer draw it themselves. All 464 pictures were compared with those from before this work, byte for byte:

| Pictures | Difference |
| --- | --- |
| 54 | None |
| 394 | Only the + beside **Projects**, which is now offered together with the cards |
| 8 of `ProjectCloseGone` | Also the page behind the card. Macus names the project no more, so the page no longer has it. |
| 8 of `ProjectLastKnown` | The connection is now lost while the page is open, as in the app, so the agents that were read before still show. Before, the scene began without a connection. |

So the cards themselves look the same. The pictures in [3.2](#32-cards-that-change-a-project) are from before and lack the +. The 416 pictures of the cards with a request did not change.

The cards, the page and the + were compared again with the pictures *Projects, +*, *Open by hand*, *Add, remove, repository*, *Close a project* and *Project page*, in Light and Dark. The [differences](../../../../docs/workspace/projects.md) in the guide are still all of them.

| Sample at 960 × 640 | Light | Dark |
| --- | --- | --- |
| The card of the + over a terminal in use | [Light](frame/ShellProjectCard-960-light.png) | [Dark](frame/ShellProjectCard-960-dark.png) |

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, Clippy for the workspace with `-D warnings` | Passed |
| Tests of `workspace-ui` | 927 passed |
| Tests of `design-review` | 43 passed |
| Tests of the product | 26 passed |
| `cargo build --locked --workspace` and `scripts/check-isolation.py` | Passed |
| Strict OpenSpec validation and `git diff --check` | Passed |

Not checked: both Linux targets, a window on a screen, VoiceOver, Orca, Touch ID and a real Macus.

What remains of task 6.2 is the hosted run on macOS and both Linux targets for this revision.
