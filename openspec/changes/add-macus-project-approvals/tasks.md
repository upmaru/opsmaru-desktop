# Tasks

Each numbered task is one pull request to `develop`, unless it says otherwise. It leaves a working app and passes the checks in `README.md` for macOS and Linux. A task is ticked when its work and its checks are done.

**Two kinds.** Sections 1 to 7 need nothing from Macus. They use sample data in the review app, and the product does not show them. Sections 8 and 9 wait for the parts of Macus and exOS that each task names.

| Short name | Plan |
| --- | --- |
| Projects | [`add-agent-repo-projects`](https://github.com/upmaru/macus/tree/f9081cb/openspec/changes/add-agent-repo-projects) in Macus |
| Route | [`route-workloads-through-exos`](https://github.com/upmaru/macus/tree/f9081cb/openspec/changes/route-workloads-through-exos) in Macus |
| Answers | [`allow-app-agent-requests`](https://github.com/upmaru/macus/tree/d479ac0c/openspec/changes/allow-app-agent-requests) in Macus |
| Normals | [`add-approved-normals`](https://github.com/upmaru/exos/tree/e4b7302/openspec/changes/add-approved-normals) in exOS |

A task with a visible result shows its scenes in Light and Dark at 1,280 × 820, 960 × 640 and 800 × 540. It is done when they were compared with the screens that it names from the [design](design.md#matching-the-approved-design). The pull request lists every difference with its reason. Pictures with invented data are client evidence only.

**Four kinds of evidence** are recorded apart, each in a file of its own under `evidence/` in this change. None counts for another.

| Kind | Tasks | Record |
| --- | --- | --- |
| Client tests, with fixtures and sample data | 1 to 6, 7.2, 8, 9 and 10 | `client.md` |
| Hardware, only with the owner's consent | 7.1 and 11 | `hardware.md` |
| Product integration, with an isolated Macus | 12 | `integration.md` |
| Release: signing, notarization, distribution | None here | Stays with Macus |

**What changed on 3 January 2027.** The owner decided that Macus asks for Touch ID and not the app, and Macus built its live topic. What was built before with sample data stays ticked, because its checks were done. Tasks 2.6 to 2.8, 3.4, 3.5, 5.3 and 6.4 change it. The product shows nothing of a part before its task here is done.

After 1.1, sections 2 to 7 can be built at the same time. Each changes only [its files](design.md#build-order-and-files). Task 3.2 also needs 2.1.

## 0. Decide and agree

- [x] 0.1 Record the owner's answers to the six choices in the [proposal](proposal.md#owners-choices). Change this plan where an answer differs. Sections 8 and 9 do not start before, except 8.6 and 9.1. Verify that no text here contradicts an answer. Done on 30 December 2026: all six as recommended, accepted by merging this plan. Nothing differed. The texts that left choice 3 open now say it.
- [x] 0.2 Compare this plan with both plans of Macus and exOS after they are merged: names, fields, limits, states and texts. Verify that every row of the [table of what they must provide](design.md#what-macus-and-exos-must-provide) names a merged task or is still marked as missing. Done for Macus `f9081cb` and exOS `e4b7302`. The merge itself changed nothing here. The comparison added requests for a folder, projects that the owner made, the day after a no and a project that is gone from Incus.
- [ ] 0.3 Agree with Macus and exOS on what is missing. Verify with a link to a change in the repository that owns each. Needs 0.1. Agreed with Macus: the rule for the app, the live topic and the preview for the app are in Answers, and how agents work while none has access is [merged](https://github.com/upmaru/macus/pull/189). **Open: the amounts of a refused request,** which exOS has not planned yet.
- [ ] 0.4 Record what the owner says to the [screens that were drawn after the approval](design.md#matching-the-approved-design). The owner has received them and has not commented on them. They can be built with sample data meanwhile, and change if a comment differs. The product does not show them before. Verify that no text here contradicts a comment.
- [x] 0.5 Record the owner's choices of 3 January 2027 about the confirmation, and compare this plan with the live topic of Macus. Verify that no text here says that the app asks for Touch ID, that each state, field and end of the topic has its row in [decision 13](design.md#13-what-the-topic-says-and-what-it-does-not), and strict validation. Done by reading Macus `d479ac0c` and, for containers, `64b37351`, which is not merged. Nothing was run.
- [ ] 0.6 **Owner decision:** the [five questions](design.md#questions-for-the-owner) about what the app shows. The parts can be built with sample data meanwhile, as recommended, and change if an answer differs. Verify that the answers are in the design with their date, and that no text here contradicts one.
- [ ] 0.7 Ask Macus the [six questions](design.md#questions-to-macus). Verify with a link to an answer or a change in Macus for each, and correct decisions 12 to 14 where one differs. Compare the topic again once the requests for containers are merged.

## 1. Shared

- [x] 1.1 Add the icons that sections 3 to 7 need, their entries in `icons.json` and `scripts/candidate.py`, and one empty scene file for each of them in the review app. Needs the first pull request of section 2. Verify that the candidate check knows every icon, that each scene opens by name, and that a build of the product contains none of them. Done: one icon was missing, for a normal. Section 5 keeps its scenes in `agents.rs`, which has some already. The isolation check reads the names from the scene files, so a new scene needs no entry there.

## 2. Card, with sample data

- [x] 2.1 Build the card with its model for every kind of request and every reason. Screens: *Card, open a project*, *Card, join*, *Card, above the normal*, *Card, first container*, *Card, inside the normal*, and *opened again*, *no place* and *a small window* from *Card, further states*. Test the words of each kind, several reasons at once, an unknown reason, when the third choice is missing, a request for a folder, a request without a reason or a limit, control and direction characters, names of 63 characters, a request that is higher than the window, and that the choices stay in view.
- [x] 2.2 Build the second step with its four fields. Screen: *Second step*. Test the first and a later normal, each field empty, too small, too large and with letters, **Back** and forward with changed numbers, the end during the second step, and that only the last button sends. [Client tests](evidence/client.md#22-the-second-step).
- [ ] 2.3 Build what happens after an answer and at the end of a request. Screens: *opening* and *a failed step* from *Card, further states*, and *Card, ended*. 2.7 and 2.8 change the ends and the failed step later. Test each outcome, a double press, Return and Escape on a new card, a Return that is held while the card opens, a change less than a second before a yes, an answer from elsewhere, a request that can't be shown, **Check again** without a second answer, and closing and opening the card while a project opens. [Client tests](evidence/client.md#23-request-outcomes).
- [ ] 2.4 Give the card its form for the menu bar, 420 px wide. Screen: *Panel*. Test that the third choice leads to the window and that no text is cut without an ellipsis. [Client tests](evidence/client.md#24-the-card-for-the-menu-bar).
- [ ] 2.5 Finish the card for the keyboard and assistive technology, and write its guide. Test the name and role of the card, the focus inside it and where it returns, each amount with its normal, one announcement when one minute is left, and contrast in both appearances. [Client tests](evidence/client.md#25-keyboard-and-assistive-technology).

- [ ] 2.6 Show what follows if nobody confirmed. `Outcome::NotConfirmed` gets the reasons of [decision 12](design.md#12-macos-asks-through-macus), and the texts and comments in `request.rs` that say "nothing was sent" change, because Macus asks only after the app has run it. The card has the command with **Copy** for `not_set_up`, in the window and in the menu bar. Every yes has the fingerprint, so `Host::confirms` goes. Test each reason and an unknown one, a cancelled question without a new text, the command in the clipboard and nothing else there, no run of anything by **Copy**, a fresh yes after the setup, the end of the request while the command shows, a second step that comes back, and that no text is cut at 800 × 540 and at 420 px. Compare with the parts of *Card, above the normal* that it uses. Needs 2.1 to 2.5.
- [ ] 2.7 Show each end that Macus reports, and a request with missing parts. Lost access with a time goes. Test each row of the table of ends in [decision 13](design.md#13-what-the-topic-says-and-what-it-does-not) and an unknown one, a time that runs out before Macus reports an end, an approval and a denial that are reported after it, a project without a name with the yes off, a container without an agent, a project or a time, and "changed" with the same content.
- [ ] 2.8 Follow an opening as the topic reports it. The failed step, **Try again**, `SavedOpening::retry` and `Host::again` go. Test steps in whole seconds, one in the same second as the request and one in the same second as its end, `covered` without a line of its own, a step that takes longer than a minute, **Cancel**, an opening that was cancelled elsewhere, one that was closed and opened again, the progress of another project with the same name, and a join, which has no steps. Needs question 2 of 0.6.

## 3. Project page, with sample data

- [x] 3.1 Add the agents below the instances and the facts of the project beside them. [Project, the frame and Ready](design.md#build-order-and-files) each contribute their own files to this task. Screen: *Project page*. Test one, two and no agents, an agent that can only look, access that is not confirmed, no normal, a total that is exceeded, a container without a limit, an empty project, one that the owner made, one that is gone from Incus, last known values, a project without agents, and selecting an instance and going back.
- [x] 3.2 Add the cards to open a project, add or remove an agent, change the repository and close the project. Screens: *Open by hand*, *Add, remove, repository* and *Close a project*. Needs 2.1. Test a link with a token, an address with a host, one that is refused, a repository that has a project, no agent with access, a waiting request that would end, an answer that is not confirmed, and the first focus on **Cancel**.
- [x] 3.3 Extend the guide for projects and list every difference.
- [ ] 3.4 Tell projects apart as [decision 14](design.md#14-which-project-is-meant) says. The one ID in `project/agents.rs` and `project/card.rs` becomes the installation, the number and the revision, and each `Wish` for a project that is there names them. Test the same number with a higher and with a lower revision, another number with the same name, another installation with the same number, details that arrive late for each of them, a change between opening a card and its yes, a project that is reported as closed once and one that is only missing, and a lost connection: the repository, the limits, the normals and the use go, and the name, the state and the agents stay as last known. Correct the guide.
- [ ] 3.5 The cards of 3.2 get the reasons and the command of 2.6. Test each reason for opening, adding and changing the repository, and that removing and closing show no fingerprint and work while the confirmation is not set up. Needs 2.6.

## 4. History, with sample data

- [x] 4.1 Add the switch and the list of actions with its details. Screen: *History, refused*. Test denied, refused with and without amounts, expired, approved and failed, opening again, an entry without a project, a gap, 50,000 entries, a day change, a filter and selection for each list, and that nothing refused counts as waiting.
- [x] 4.2 Extend the guide and list every difference. See [Actions in the review app](../../../docs/workspace/map.md#actions-in-the-review-app) and [differences from the approved picture](../../../docs/workspace/map.md#differences-from-the-approved-picture).

## 5. Ready, with sample data

- [x] 5.1 Give Ready, the panel of an agent on Now and the one on the map their second set of texts, from one place, and a value that chooses the set. [Ready and the frame](design.md#ready-and-the-frame-in-task-51) each contribute their own files to this task. The product always chooses the present one. Screens: *Ready, first request* and *Ready, look only*. Test each text in each place for both sets, all three tabs, an agent with one, many and no projects, access that is not confirmed, a new agreement that is needed, exOS without an answer, and that every present text is unchanged. [Client checks](evidence/client.md#ready)
- [x] 5.2 Extend the [guide for setup](../../../docs/workspace/setup.md#ready-with-projects-in-the-review-app) and list [every difference](../../../docs/workspace/setup.md#ready-first-request-and-ready-look-only).

- [ ] 5.3 Ready and **Connect to workloads** with a confirmation, in the review app. Test a wait of two minutes after **Allow changes**, **Copy**, **Try Again** and **Connect to workloads**, leaving the page meanwhile, each reason, the command for `not_set_up`, the access that is shown after each, a clipboard that keeps what it had, an agent that can only look, for which nothing changes, and no fingerprint on these controls. Needs 2.6 for the two boxes.

## 6. Now and the frame, with sample data

- [x] 6.1 Show waiting requests on Now: heading, sentence, button, the agent at the gate, the place in the ring and the lines in the list. Screens: *Now, a project* and *Now, a container*. Test one, two and nine requests, two that end in the same second, the last one that ends while the page shows, last known requests, a ring that is full, and one announcement for each new request. See the [client checks for `8214b8e`](evidence/client.md#61-waiting-requests-on-now).
- [ ] 6.2 Let the frame show a card over any page, the number beside Now and the + beside **Projects**. Screen: *Sidebar, +*. Test the order of the arrow keys, a card over a used terminal that gets no key, a card and a question to quit, Find while a card is open, hiding the window, another installation, and that nothing of this shows without a source. See the [client checks](evidence/client.md#62-request-cards-and-the-sidebar). Built and tested on macOS, also with the cards of section 3. Open: the hosted run on macOS and both Linux targets.
- [x] 6.3 Extend the guides for Now and the workspace and list every difference. See [requests that wait](../../../docs/workspace/now.md#requests-that-wait) and [cards over a page](../../../docs/workspace/README.md#cards-over-a-page).
- [ ] 6.4 Show on Now what Macus does not know. Test a request without an agent and one without a project, containers that are not available while agents work through exOS, while they work directly and before the first answer, last known containers beside a project that can be answered, requests that Macus can't show, alone and beside others, with the number and the dot, a request that is still listed after its time, and "Approved" after a yes for a container. Needs questions 3 to 5 of 0.6.

## 7. Panel in the menu bar

- [ ] 7.1 Try the panel in the review app before anything depends on it. Show that it opens while another app is in front, takes keys, has a focus ring and names for VoiceOver, closes with Escape and a press beside it, is right on two screens and in full screen, and does not bring the app forward. Record the result on Apple Silicon as hardware evidence, and only what follows from it in the design. If it fails, stop and ask the owner. Needs the owner's consent for a time at which the app may be on the screen.
- [ ] 7.2 Build the dot, the panel and the way to the menu. Screen: *Panel*. Needs 2.4 and 7.1. Test one and several requests, a request that ends in the open panel, one that can't be shown, alone and beside others, with the dot until it ends, the same request in the window, the step to the new normal, the menu without a request, and no menu bar item at all.

## 8. Data from Macus

These tasks need 0.2 and 0.3, except 8.6, which has what it needs from 0.3. They change no view. Each refuses an answer with unknown, missing or contradicting fields as a whole.

**Fixtures** have the form of the answers of the merged Macus and invented content. An answer that was recorded is redacted before it is committed: no real repository, folder, project, agent's text, setting name, value, host name, ID or digest stays in it. Verify each pull request of this section for that.

- [ ] 8.1 Read the live topic with the waiting requests, the projects and how agents work. **Needs from Macus:** Answers 2.1, which is merged, and 2.2, which is built and not merged. Test the first state and one that says `unavailable`, each later `state` as the whole truth, another version, a new request, each `end` once and an unknown one, an ended request that the app never had, a closed project, a project that is missing after a reconnect, `containers` current with `others` and unavailable with each reason, every field that can be `null`, a request that is listed after its end, another installation on the same connection, a channel that Macus closes because the app fell behind, a reconnect, removed access, a project that opens step by step, a Macus without the topic, that an address, a folder or a description in it is refused, that nothing in it starts the helper, and that a hidden window keeps the topic only for the dot.
- [ ] 8.2 Read one request for the card with a fixed request of the bundled helper. **Needs from Macus:** Answers 3.1, Projects 2.1 and Route 2.11. **From exOS:** Normals 1.3 to 1.5. Test each kind, each reason, `automatic_off` alone and beside another, an empty and a missing list of reasons, which are refused, a folder name that is empty, `.`, `..` or contains `/`, which is refused too, a hidden value, a request that ended meanwhile, the limits in size and time, and that no log or error has any content.
- [ ] 8.3 Send an answer. **Needs from Macus:** Answers 2.5 and 3.1, and Projects 2.1. **From exOS:** Normals 1.5. Test that it names what was shown, the plan for a container and the revision of the request for a project, a changed plan, a changed normal, a normal that is not possible, an answer from elsewhere, a lost answer, no second submission in any case, `not_confirmed` with each reason and an unknown one, a deadline that leaves Macus its two minutes, a card that closes while macOS asks, and that a denial needs none of this. The app does not link LocalAuthentication, which the isolation check verifies.
- [ ] 8.4 Read the projects with their agents, limits and use, and open, change and close them. **Needs from Macus:** Answers 2.5, 3.2 and 3.3, and Projects 2.2 and 3.1. **From exOS:** Normals 2.2. Test that each change names the number and revision that were shown and the selected state, that **Cancel** of an opening does too, that details of another installation or number are dropped and older ones are marked, that only a press of the owner reads, a change that the topic reports meanwhile, a failed step, a closed project, a refused address, an agent that lost its access, 64 projects, `not_confirmed` with each reason, and an answer that does not arrive.
- [ ] 8.5 Read how requests ended. **Needs from Macus:** Answers 3.3, in one command for all projects (question 6 of 0.7). **From exOS:** Normals 1.4, and the amounts, which are missing. Test an answer with and without amounts, more entries than the limit, and that the app never works out an amount.
- [ ] 8.6 Read how agents work and what is confirmed in each project. With 9.1 this is Route 2.13. **Needs from Macus:** Route 2.10 and how agents work while none has access, which are built, and Projects 1.1 and 1.5 for the projects of each agent. An answer without that field is read as working directly, and `null` as not known. Test the present answer without change, the new one, both directions of the switch, an agent that needs a new agreement, an earlier access that has not ended, exOS without an answer, and an answer that contradicts itself.
- [ ] 8.7 Issue the token of the app and that of an agent with changes allowed through a Macus that asks for a confirmation. **Needs from Macus:** the form of the answer (question 5 of 0.7) and Answers 3.5. Today these requests end after 15 and 75 seconds, which is less than the two minutes of the owner. Test the longer deadlines, each reason of `not_confirmed`, a Macus without a confirmation, which answers as today, a token that the app must not expect a second time, and that a request for look-only access and each removal are unchanged.

## 9. Show it in the product

Each task turns on one part when its data is there, and leaves the app as it was with a Macus that does not have it. They come one after another, except 9.7, which waits for none of them. All need section 8 as named, those with one of the later screens need 0.4, and those that need an answer of the owner need 0.6.

- [ ] 9.1 **Texts first.** Ready, Now and the map follow what Macus reports. Needs 5.1 and 8.6. Macus must not send agents through exOS before an app with this task is available, because the present texts would be wrong. Verify both ways with these fixtures, and that the texts name the terminal as long as the app cannot answer.
- [ ] 9.2 Requests on Now, their number and the card. Needs sections 2 and 6, and 8.1 to 8.3. Verify a request from arrival to its end with one helper process for the details and one for the answer, and that nothing is read before the card opens.
- [ ] 9.3 The dot and the panel. Needs 7.2 and 9.2. Verify that the main window stays closed.
- [ ] 9.4 The project page, its cards and the +. Needs section 3, 6.2 and 8.4. Verify that `default`, the projects of Docker and those made with the native client are unchanged, and that a project which the owner opened with the + has everything.
- [ ] 9.5 Actions in History. Needs 4.1 and 8.5. Verify that the gateway requests are unchanged.
- [ ] 9.6 Update `docs/macus.md`, `docs/macus-helper.md` and the isolation check with exactly the requests that the helper may send. Verify that a request which is not in the list cannot be built. `macus confirmation` is not in it, and the command that the app shows is only text. The guides say what Macus says about the limits of the confirmation, and to confirm only what one just asked for.
- [ ] 9.7 **Before Macus asks for a confirmation there:** **Connect to workloads** and **Allow changes** with it. Needs 5.3, 8.7 and 0.6. The app that is in use today would give up before the owner has confirmed. Macus must not take Answers 3.5 into a release before an app with this task. Verify both ways with fixtures, a Macus with and without a confirmation.

## 10. Check the whole client

- [ ] 10.1 Run every check in `README.md` on Apple Silicon and both Linux targets at one revision, and record it as client evidence. Verify that Omacus is unchanged.

## 11. Hardware

Only with the owner's consent, on Apple Silicon and with sample data.

- [ ] 11.1 In a review build on Apple Silicon, go through every card and page by keyboard and with VoiceOver, in both appearances and all three sizes, with increased contrast, reduced transparency and reduced motion. Record the Mac, the version of macOS and the revision.
- [ ] 11.2 Let the owner compare the review build with the approved design.

## 12. Macus integration

This is product evidence. Ask the owner first, use an isolated Macus and none of their data, and remove only what the test made.

- [ ] 12.1 Take a candidate of the merged revision into Macus as the [candidate guide](../../../docs/candidates.md#update-macus) says. Verify that the packaged app and its helper agree on every request.
- [ ] 12.2 With a real agent: open a project, join it with a second agent, approve a container once and as the new normal, deny one, let one expire, have one refused for lack of room, remove an agent and close the project. Do each answer once in the window and once in the panel. Cancel one question of macOS, leave one unanswered, and answer one request with the confirmation not set up. Connect the app and allow changes for an agent with the confirmation set up. Verify in Macus and exOS that each was recorded once, and that nothing was made without a yes.
- [ ] 12.3 Stop Macus, exOS and the app one after the other between an answer and its result. Verify that the app says what is not known and sends nothing again.
