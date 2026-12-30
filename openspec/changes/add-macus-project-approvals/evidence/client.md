# Client evidence

Tests and pictures with invented data. They say nothing about a real Macus, exOS, VoiceOver or a window on a screen. Those are recorded apart.

## 3.1 Agents and facts of a project

30 December 2026, on Apple Silicon, without a network, from `93c33da` with this change.

| Case of the task | Test in `crates/workspace-ui/src/project/agents/tests.rs` | Scene in the review app |
| --- | --- | --- |
| One agent | `one_agent_stands_below_the_instances_and_the_facts_beside_them` | `ProjectOneAgent` |
| Two agents | `with_two_agents_the_largest_total_counts` | `ProjectTwoAgents` |
| No agents | `without_an_agent_the_page_says_so` | `ProjectNoAgents` |
| Can only look, access not confirmed | `looking_and_not_confirmed_are_not_the_same` | `ProjectLookOnly`, `ProjectNotConfirmed` |
| No normal | `an_agent_without_a_normal_says_so` | `ProjectNoNormal` |
| A total that is exceeded, a container without a limit, nothing read yet | `no_number_is_invented`, `an_amount_is_exact_or_in_smaller_units` | `ProjectExceeded`, `ProjectNoLimit`, `ProjectNotRead` |
| Empty | `an_empty_project_keeps_its_agents` | `ProjectEmpty` |
| A folder | `a_folder_is_called_a_folder` | `ProjectFolder` |
| Made by the owner | `a_project_of_the_owner_has_no_repository_and_is_not_closed_here` | `ProjectOwn` |
| Gone from Incus | `a_project_that_is_gone_is_not_an_empty_one` | `ProjectGone` |
| Limits that may be old | `limits_that_may_be_old_are_read_again_only_when_asked` | `ProjectMayBeOld` |
| Last known values | `last_known_values_cannot_be_changed` | `ProjectLastKnown` |
| A project without agents, `default`, Docker | `other_projects_stay_as_they_were`, `without_a_source_there_is_nothing_and_without_a_way_no_button` | `ProjectOther` |
| Selecting an instance and going back | `an_instance_takes_the_place_of_the_facts_and_gives_it_back` | `ProjectInstance`, `ProjectInstanceBack` |
| Keyboard and small windows | `tab_goes_from_the_instances_to_the_agents_and_then_to_the_details`, `the_focus_stays_on_the_page_when_its_button_goes`, `every_agent_can_be_reached_in_a_small_window` | `ProjectAdd`, `ProjectList`, `ProjectLongNames` |

Every scene was drawn without a window in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540. `ProjectOneAgent` was compared with the screen *Project page*.

| Check | Result |
| --- | --- |
| Format, locked build of the workspace, isolation, Clippy with warnings denied | Passed |
| All tests of the workspace | 1,191 passed, 4 ignored |
| Tests of the scripts, strict validation of the plans | Passed |

Linux and the candidate were not built.

### Differences from the screen

| Difference | Reason |
| --- | --- |
| The same icon for every agent | The app has no other icon for an agent. |
| No tasks and no web address | The design leaves them out. |
| No "is working" on a tile, and no tile for a waiting container | The list of instances does not know either. The number of waiting containers stands in the facts. |
| Memory and disk are what the containers may use, with a line that says so | The design has decided that. The app has no reading of the whole project. |
| The line below the instances stays | It says where start and stop are, as on every page of a project. |
| **Remove…** stands below the words in a small window | Beside it the words had 90 px. |

### Not done

- The rings of the new controls are not in the test that measures every ring. That test opens a page from its shared list, which has no such project. The rings were only looked at in the pictures.
- In the list look of a small window, the table is as wide as without the facts and scrolls sideways. Its columns are chosen in `instances.rs`, which this task does not change.
- The buttons open nothing. Their cards are task 3.2.
