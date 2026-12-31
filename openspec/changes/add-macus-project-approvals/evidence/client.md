# Client tests

With fixtures and sample data only. Nothing here was run against Macus or on hardware for this record.

| Task | Date | Checked | Not checked |
| --- | --- | --- | --- |
| 2.1 | 30 December 2026 | On Apple Silicon macOS: the words of each kind and reason, and the layout, in `crates/workspace-ui/src/request/tests.rs`. Every state was compared with its screen in Light and Dark at the three sizes, drawn offscreen. All checks of `README.md` pass. Both Linux targets run in the pull request | VoiceOver, a window on a screen |
| 3.1 | 31 December 2026 | [Agents and facts of a project](#31-agents-and-facts-of-a-project) on Apple Silicon macOS. Includes delayed reads, 26 scenes drawn offscreen in Light and Dark at three sizes, and a [List layout check](#list-beside-project-details). | Linux, VoiceOver and a window on a screen |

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
- The buttons open nothing. Their cards are task 3.2.
