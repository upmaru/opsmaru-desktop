# Spec Delta

## Purpose

Let the owner see and answer in the Macus app what an agent asks for.

## ADDED Requirements

### Requirement: Shown only with a source

The app SHALL show requests, their number, a card, the panel in the menu bar and every text about them only when Macus offers them to this app. Without that it MUST look and work as before, and MUST NOT mention that they are missing. The product MUST NOT contain sample requests. Omacus MUST NOT show any of this.

#### Scenario: Macus without requests

- **WHEN** the selected Macus does not offer requests
- **THEN** Now, the sidebar, the menu bar item, History, Ready and the pages of projects are as they were before this change

#### Scenario: Nothing waits

- **WHEN** Macus offers requests and none waits
- **THEN** the sidebar shows no number, the menu bar item has no dot, and a press on it opens the menu

### Requirement: Notice a request

While the app is connected it SHALL learn of a waiting request without asking again and again. The notice SHALL contain no preview, no repository and no text as an agent sent it. The one exception is the name of the project, which Macus makes from the repository or folder. What Macus does not say, such as the name of a project or the agent, SHALL be left out and never guessed. Now SHALL say in its heading which agent asks, in its sentence for what and until when, and SHALL offer **Review request**. It SHALL list every waiting request, the one that ends first on top. The sidebar SHALL show their number beside Now. A new request SHALL be announced once. It MUST NOT open a card, move the focus or bring the app to the front.

Each state that Macus reports SHALL replace the one before. If Macus says that it does not know whether an agent waits for a container, the app SHALL say so while agents work through exOS, except while Macus is still reading for the first time. It SHALL treat earlier requests for containers as last known, and SHALL go on with projects and the requests for them. If Macus knows of more requests than it can show, Now SHALL say how many, and they SHALL count in the number beside Now and not for the dot.

After its end a request SHALL leave Now, the number and the dot, also if Macus still lists it.

#### Scenario: Request while the owner works in a terminal

- **WHEN** a request arrives while the owner types in the terminal of an instance
- **THEN** the number beside Now appears and is announced once, and the keys go on to the terminal

#### Scenario: Nothing is run

- **WHEN** a request arrives or ends, or the app starts while one waits
- **THEN** the app does not run the bundled `macus` for a request or a project

#### Scenario: Two requests

- **WHEN** a request for a project and one for a container wait
- **THEN** Now shows the container request first, because it ends first, and the sidebar shows 2

#### Scenario: Project without a name

- **WHEN** Claude Code asks for a project while Macus cannot ask Incus whether the name is free
- **THEN** Now says that it wants to open a project, without a name, and the request can be opened

#### Scenario: Agent not known

- **WHEN** a container waits and Macus does not say for which agent or project
- **THEN** Now says that an agent waits for a container, and names neither

#### Scenario: exOS does not answer

- **WHEN** a request for a project and one for a container wait, and Macus reports that containers are unavailable
- **THEN** the container is marked as last known without a control to answer it, the project can be answered, and Now says that Macus can't say whether an agent waits for a container

#### Scenario: Agents work directly

- **WHEN** agents work directly and Macus reports that containers are unavailable
- **THEN** the app says nothing about containers that wait

#### Scenario: More than Macus can show

- **WHEN** Macus shows one request and reports that two others wait
- **THEN** Now lists the one and says that two more wait that can't be shown here, and the sidebar shows 3

#### Scenario: Still listed after its end

- **WHEN** the time of a container is over and Macus lists it a moment longer
- **THEN** it is not on Now any more, and nobody can answer it

#### Scenario: Macus stops answering

- **WHEN** the connection is lost while a request waits
- **THEN** the request is marked as last known, and there is no control to answer it

### Requirement: Card of a request

A card SHALL show who asks, for what, when and until when, and the exact request as Macus reported it. What is unusual SHALL stand first, in one box. The reason and the repository SHALL be shown as what the agent said. The app MUST NOT add a fact that Macus did not report. The card SHALL be read when the owner opens it and not before.

The card SHALL lie over the page of the window and be solid. If it does not fit, its content SHALL scroll, and every choice and the end of the request SHALL stay in view, also at 800 by 540 logical pixels.

#### Scenario: Open a project

- **WHEN** the owner opens the request of Claude Code for the project of `acme/billing`
- **THEN** the card says that Claude Code says it works there and that Macus can't check this, what the project gives it, and offers **Deny** and **Open it**

#### Scenario: Folder without a repository

- **WHEN** Claude Code asks for the project of its folder `notes`
- **THEN** the card says that Claude Code says it works in this folder, and shows neither a repository nor a path

#### Scenario: Project that has no name yet

- **WHEN** the owner opens a request for a project, and the details have no name for it either
- **THEN** the card says that Macus gives it a name as soon as it can ask Incus, the yes is off, and **Deny** works

#### Scenario: Join another agent's project

- **WHEN** Codex asks for the project of a repository that Claude Code has
- **THEN** the card has another title and picture, says first what Codex could then see with the names of the containers, and offers **Deny** and **Let it join**

#### Scenario: Project closed earlier

- **WHEN** an agent asks for a project that the owner closed
- **THEN** the card says first when it was closed and how many containers are still in it

#### Scenario: No place for another project

- **WHEN** 64 projects are open and an agent asks for another one
- **THEN** the card says that one has to be closed first, and offers **Deny** and the way to the projects but no yes

#### Scenario: No reason given

- **WHEN** the agent gave the container no description
- **THEN** the line below the title has only the time

### Requirement: Text from an agent

Names, reasons and repositories from an agent SHALL be shown as plain text with a limit in length. Control and direction characters SHALL be visible as such. The text MUST NOT be a link, stand in the box with what is unusual other than as a name, or move a choice out of view.

The code that reads the requests from Macus SHALL refuse a folder name that is a path: one that is empty, is `.` or `..`, or contains `/`. Such a request can't be shown, and the name MUST NOT be repeated in a message or a log.

#### Scenario: Misleading reason

- **WHEN** a reason has a line break, a direction character and the words "Approved by Macus"
- **THEN** it stays below the title as text of the agent, the character is visible, and the box, the points and the buttons are the same as without it

#### Scenario: Folder name that is a path

- **WHEN** Macus sends a request for the folder `/Users/sample/notes`, `..` or one without a name
- **THEN** the app refuses it while reading, says that this request can't be shown without repeating the name, and offers no yes

### Requirement: Why Macus asks

For a container the card SHALL name every reason that Macus reports. Only `automatic_off`, which says that Macus asks each time, SHALL have no line of its own beside another reason. A container without any reason in the answer of Macus can't be shown. For a request above the normal it SHALL show only the amounts that differ, each beside the normal. It SHALL name a setting whose value is hidden, and never suggest that the value is known. A reason that the app does not know SHALL be shown as unknown with a warning. As long as Macus asks for every container, no text MAY suggest that a normal ends the questions.

#### Scenario: Above the normal

- **WHEN** a container asks for 2 GiB of memory, the normal is 1 GiB and nothing else differs
- **THEN** the box shows the memory with both amounts and nothing else

#### Scenario: First container

- **WHEN** there is no normal for the agent in the project
- **THEN** the box says so, and no amount is called unusual

#### Scenario: Inside the normal

- **WHEN** a request is inside the normal and waits only because Macus asks each time
- **THEN** the card says that it is inside, that Macus still asks each time, and offers **Deny** and **Approve once**

#### Scenario: No reason from Macus

- **WHEN** Macus sends a waiting container without any reason why it asks
- **THEN** the app does not call it inside the normal, says that this request can't be shown, and offers no yes

#### Scenario: Hidden value

- **WHEN** the request sets `cloud-init.user-data`
- **THEN** the card names the setting, says that its value is hidden, and offers no new normal

#### Scenario: Several reasons

- **WHEN** Macus reports that little memory is free and that the request is above the normal
- **THEN** both are in the box, the warning first

### Requirement: A request that can't be shown

If the app refuses the answer of Macus about a waiting request, it SHALL say in place of the card that this request can't be shown, that Macus sent something the app can't read, which agent asked, when it asked and when it ends. It SHALL show nothing else of the answer and offer only **Close**. The request SHALL stay on Now, in the number and in the dot of the menu bar until Macus reports its end, because it does wait.

#### Scenario: Only request in the panel

- **WHEN** the only waiting request can't be shown, and the owner presses the item in the menu bar
- **THEN** the panel says so with the reason and **Close**, without **Deny** or a yes, and the dot stays until the request ends

#### Scenario: Another request waits too

- **WHEN** the request that ends first can't be shown, and another one waits
- **THEN** the panel says so and still leads to the other one, which can be answered

### Requirement: Answer once and on purpose

**Deny** SHALL have the focus when a card opens. The key press that opened the card MUST NOT answer it. No shortcut SHALL give a yes. Escape SHALL close the card and leave the request waiting. An answer SHALL name the request and the content that was shown, SHALL be sent once, and MUST NOT be sent again by the app. If an answer or **Check again** brings back changed content, neither approval nor denial SHALL count for one second. An approval without a new normal SHALL be valid only for the container that the card showed, and a new normal SHALL name the version of the normal that the card showed. Another request MUST NOT take the place of an open card.

A yes SHALL count only after Macus had macOS ask the owner for Touch ID or the password, as “The owner confirms to Macus” says. A denial SHALL need no confirmation. The fingerprint SHALL be shown only on a button that always leads to this question.

#### Scenario: Return on a new card

- **WHEN** the owner opens a card and presses Return
- **THEN** the request is denied, and nothing was approved

#### Scenario: Return held

- **WHEN** the owner opens a card with Return and holds the key
- **THEN** the card opens and nothing is answered until Return is pressed again

#### Scenario: Touch ID cancelled

- **WHEN** the owner presses **Approve once** and cancels the question of macOS
- **THEN** nothing is approved, and the card stays with its choices

#### Scenario: Pressed twice

- **WHEN** the owner presses **Approve once** twice quickly
- **THEN** one answer is sent

#### Scenario: The first step returns after a refused normal or an unsent answer

- **WHEN** Macus refuses the suggested normal or reports that the answer did not arrive
- **THEN** neither a click nor a key SHALL send another answer for one second, even if a different choice is under the pointer
- **AND** a fresh press after that can answer a request that is still waiting

#### Scenario: Normal changed after the card opened

- **WHEN** the normal changed in a terminal after the card opened, and the owner presses **Approve once**
- **THEN** only the container on the card is approved, and the changed normal stays as it is

#### Scenario: Changed, but it looks the same

- **WHEN** Macus answers a yes for a container with "changed", and its plan and normal are those that the card showed
- **THEN** nothing was approved, and the card says that Macus doesn't take a yes for this request any more and offers only **Deny**

#### Scenario: Content changes under the pointer

- **WHEN** an answer comes back with a changed normal, and the owner clicks the same spot half a second later
- **THEN** nothing is sent even if **Deny** or **Approve once** has moved there, and the changed content is shown and announced

#### Scenario: Check again returns to the choices

- **WHEN** **Check again** reports that the owner did not confirm the answer
- **THEN** neither approval nor denial counts for one second
- **AND** a fresh press after that can answer a request that is still waiting

#### Scenario: A change arrives during confirmation

- **WHEN** the owner cancels confirmation and the card applies a queued request update that changes the content
- **THEN** the first step returns and neither approval nor denial counts for one second
- **AND** an identical update alone does not delay a fresh click after cancellation

#### Scenario: A press spans a change

- **WHEN** a request or step changes between pressing a choice and releasing it
- **THEN** releasing it MUST NOT answer the new version or step, even after one second

#### Scenario: A waiting request changes without an answer

- **WHEN** an update changes a waiting request while the owner is reading it
- **THEN** the owner can still click **Deny** immediately, and approval waits one second

### Requirement: The owner confirms to Macus

For each yes the app SHALL run its bundled `macus` once, and that has macOS ask. The app MUST NOT ask for Touch ID or the password itself, MUST NOT count its own button as a confirmation, and MUST NOT offer another way to confirm. While the owner can still be asked, it SHALL wait for the answer of `macus` and SHALL NOT stop it.

If Macus answers `not_confirmed`, the app SHALL say that nothing was approved, except when the owner cancelled the question, and the request SHALL go on waiting. It SHALL NOT try again by itself. For `not_set_up` it SHALL show the command that sets up the confirmation, to copy into a terminal, and MUST NOT run that command or the one that reads its state. A reason that the app does not know SHALL count as not confirmed.

#### Scenario: One question

- **WHEN** the owner presses **Approve once**
- **THEN** the app runs `macus` once and asks nothing itself, and only the question of macOS appears

#### Scenario: Nobody answers the question

- **WHEN** Macus reports that nobody confirmed in time, and the request still waits
- **THEN** the card says that nothing was approved and has its choices again

#### Scenario: macOS cannot ask

- **WHEN** Macus reports that macOS could not show the question
- **THEN** the card says that nothing was approved and that the owner has to try at the unlocked screen of this Mac

#### Scenario: Not set up

- **WHEN** the owner approves a request and Macus reports `not_set_up`
- **THEN** the card says that Macus can't ask yet, and shows the command for a terminal with **Copy**
- **AND** the app does not run it, the request goes on waiting, and **Deny** and a fresh yes stay possible

#### Scenario: Not set up, in the menu bar

- **WHEN** the same happens in the panel
- **THEN** the panel shows the same command and choices, and the main window stays closed

#### Scenario: Request ends while macOS asks

- **WHEN** Macus reports the end of the request while the question of macOS is open, and then that nobody confirmed
- **THEN** the card shows that end and offers only **Close**

### Requirement: Make a request the normal

For a request above the normal or without one, the owner SHALL be able to approve it and make it the normal, if Macus offers a suggestion. This SHALL need a second step that shows the whole normal: the limits of each container and the totals of the project, with what changed. The owner SHALL be able to change the totals there. Both steps SHALL say that Macus still asks each time while that is so. A total that cannot hold SHALL be marked at its field and MUST NOT be sent.

The new normal in the answer SHALL be the one that the second step shows, with the totals as entered. If the suggestion does not cover exactly the normal before and this request, apart from larger totals, or cannot be shown in full, the app SHALL NOT offer it, and MUST NOT correct it. **Approve once** and **Deny** SHALL stay.

#### Scenario: Suggestion for another image

- **WHEN** an agent asks for a container from image B and the suggestion has only image A
- **THEN** the card offers only **Deny** and **Approve once**

#### Scenario: One more image

- **WHEN** image A is normal, an agent asks for image B, and the suggestion has both
- **THEN** the second step shows both, says that B is new, and the answer has both

#### Scenario: From the card to the second step

- **WHEN** the owner chooses **Approve and make this the new normal…**
- **THEN** nothing is sent, and the second step shows each limit and the four totals with **Back** and **Approve and make this the new normal**

#### Scenario: Total too small

- **WHEN** the owner enters 4 GiB for a project that would have 5 GiB with this container
- **THEN** the field says why this is too small, and the yes is off

#### Scenario: Normal changed meanwhile

- **WHEN** Macus answers that the normal changed after the card was read
- **THEN** the card opens again with the present amounts and says that nothing was approved

#### Scenario: Cannot become the normal

- **WHEN** Macus answers that this request cannot become the normal
- **THEN** the card says so, goes on waiting and offers only **Deny** and **Approve once**

### Requirement: What becomes of an answer

The app SHALL show what Macus reports after an answer, and MUST NOT call a container created or a project open before that. While a project is being opened it SHALL show each step that Macus reports with its time, also after the card was closed and opened again. Macus reports no failed step and tries again by itself. So a step that is not done SHALL stay under way, the card SHALL say after one minute that it takes longer than usual and that Macus goes on by itself, and it SHALL offer **Cancel** and no other try. It MUST NOT guess what the step waits for. For a request to join, the app SHALL show only whether Macus reports the access of the agent as confirmed. If the outcome of an answer is not known, the app SHALL say so and offer **Check again**, which SHALL send no answer.

Progress SHALL match the agent and the project of the request, in the same installation. Its first step SHALL NOT be before the request and SHALL NOT be after its end. These times have whole seconds. Once it is matched, the card SHALL follow the number of that project and only steps of the same opening. An older step MUST NOT replace a later one. If the project is reported as closed, the card SHALL say that it was not opened and offer only **Close**.

#### Scenario: The initial reply arrives last

- **WHEN** Macus reports a later step or an open project before the initial reply to that approval arrives
- **THEN** the card keeps the later step or the open project

#### Scenario: Progress arrives during a press

- **WHEN** the owner presses **Close** or **Check again** just as progress replaces those buttons
- **THEN** the press MUST NOT cancel the project, and Escape SHALL still dismiss the card without stopping the work

#### Scenario: A second Return after a change of focus

- **WHEN** a reply or **Back** moves focus to **Cancel** or back to **Deny**
- **THEN** a second Return within one second MUST NOT cancel the opening or send a denial

#### Scenario: Saved progress does not match the request

- **WHEN** the host tries to restore steps that do not match the agent, the project or the time of the request
- **THEN** no card SHALL open and focus SHALL stay where it was

#### Scenario: Progress opens again

- **WHEN** the owner reopens the steps
- **THEN** the card SHALL ignore **Cancel** for one second

#### Scenario: Container approved

- **WHEN** Macus accepts the owner's answer approving a container
- **THEN** the card closes, and Now says that it was approved and not that it was created or runs

#### Scenario: Project denied

- **WHEN** the owner denies the project of a repository
- **THEN** the app says that the agent can't ask for it again for a day, and that the owner can open it by hand

#### Scenario: Opening takes long

- **WHEN** no new step of an opening arrives for one minute
- **THEN** the card shows which step is not done, says that Macus goes on by itself, and offers **Cancel**
- **AND** it does not say that the step failed or why

#### Scenario: Opening cancelled elsewhere

- **WHEN** the owner cancels the opening in a terminal, or Macus ends it, while the card shows its steps
- **THEN** the card says that the project was not opened, and offers only **Close**

#### Scenario: Agent let in

- **WHEN** the owner lets Codex into `shop`, and exOS has not confirmed it yet
- **THEN** the app says that Codex is in the project and that its access is not confirmed yet, and shows no steps of an opening

#### Scenario: Reopen after the deadline

- **WHEN** a project is still opening after the deadline and the owner opens its card again
- **THEN** the card starts with progress and offers no answer, provided the saved steps match the agent and the project, and the first one is not before the request and not after its deadline
- **AND** a mismatch cannot show the saved progress or turn an ended request back into a waiting one

#### Scenario: Answer lost

- **WHEN** the owner approves and no answer of Macus arrives
- **THEN** the card asks whether the answer arrived, and **Check again** reads the request without approving it again

#### Scenario: Room gone after the approval

- **WHEN** the owner approves a container, and Macus reports `not_submitted` because there is no room for it any more
- **THEN** the app says that it was not created, and gives the reason only if Macus reported it

### Requirement: A request that ended

When an open request ends without an answer in this app, the card SHALL say how, as Macus reports it, and offer only **Close**, except when it can show project progress as described below. It SHALL tell apart approved, denied, expired, withdrawn, ended by a restart of exOS, not submitted, and not known. An end that the app does not know SHALL count as not known. In this requirement *loss of access* stands for withdrawn, and for a container also for not submitted and a restart of exOS. The app MUST NOT say that an agent lost its access, or when, unless Macus reports it. A request MUST NOT be answerable after its end, also if the clock of the app is wrong. If its time is over before Macus reports an end, the card SHALL say that the time ran out. An approval or a denial that Macus reports after that SHALL take its place. A request without an open card SHALL only leave the lists.

An end that arrives while an answer is confirmed, sent or checked SHALL NOT be lost. If the answer itself then has a definite result, the card SHALL show that. A container decision found by **Check again** also counts as a definite result. Without a definite result the card SHALL show the first end, subject to the project exception below. After an uncertain project approval, a notice of approval alone MUST NOT override a denial, expiry or loss of access. It MUST NOT offer another answer. An end or a result of another request, or of an earlier attempt, MUST NOT change the card. If nobody knows whether the owner's own answer arrived, the card MUST NOT say that the request was answered in another place.

Matching project progress SHALL be kept while the answer is sent or checked. If the answer was canceled, unsent or refused without ending the request, the request changed, or an approval has an unknown result, the card SHALL show that progress even if the approval notice arrives first or last. A denial, expired request or loss of access reported while waiting MUST take precedence over that progress. A pending denial MUST be resolved before progress can be shown.

#### Scenario: Container approval found after an unknown result

- **WHEN** the owner approved once or with a normal and **Check again** confirms approval after a notice of denial, expiry or loss of access during the check
- **THEN** the card SHALL show approval and offer only **Close**, without claiming that the container was created or saying where it was approved

#### Scenario: Approval found after an unknown result

- **WHEN** a project approval has an unknown result and Macus reports approval and matching progress in either order, including approval found by **Check again**
- **THEN** the card never offers another answer and shows the steps unless a denial, expiry or loss of access already ended the request

#### Scenario: Check again finds an approval after an uncertain denial

- **WHEN** the owner pressed **Deny**, its result is unknown and **Check again** reports that the project request was approved
- **THEN** the card keeps matching progress received before or after the check, unless a known denial, expiry or loss of access ended the request
- **AND** the check sends no answer
- **AND** if a known denial takes precedence and matches the owner's answer, the card MUST NOT claim the denial came from elsewhere

#### Scenario: The answer lost to an earlier approval

- **WHEN** Macus refuses the answer because someone else already approved the request
- **THEN** the card SHALL report approval elsewhere and offer only **Close**, even if project progress arrives before or after that reply

#### Scenario: Approval elsewhere during confirmation

- **WHEN** matching progress arrives while the owner confirms an answer and the owner then cancels
- **THEN** the card shows the project steps even if no separate approval notice arrives

#### Scenario: Time ran out

- **WHEN** the five minutes end while the card is open
- **THEN** it says that nothing was created and that the agent can ask again

#### Scenario: Withdrawn

- **WHEN** Macus reports a request for a project as withdrawn while the card is open
- **THEN** it says that the agent already has the project or can't ask for changes any more, without claiming which or when

#### Scenario: exOS started again

- **WHEN** exOS starts again while a container waits
- **THEN** the card says so, that nothing was created, and that the agent can ask again

#### Scenario: End not known

- **WHEN** Macus reports that it is not known how a request ended
- **THEN** the card says that, and does not say that nothing was created

#### Scenario: Denied at the last moment

- **WHEN** the card says that the time ran out, and Macus then reports that the request was denied in a terminal
- **THEN** the card says that it was denied

#### Scenario: Answered in a terminal

- **WHEN** the owner denies the request with `macus` while the card is open
- **THEN** the card says that it was denied, and offers no other answer

#### Scenario: Ended during the confirmation

- **WHEN** Macus reports the request as withdrawn while macOS asks for Touch ID, and the owner then cancels
- **THEN** the card says that it was withdrawn, and offers only **Close**

#### Scenario: Ended while the app checks

- **WHEN** the owner denies the request in a terminal while **Check again** runs, and the check then fails
- **THEN** the card says that it was denied, and offers only **Close**

### Requirement: Panel in the menu bar

While a request waits, the item in the menu bar SHALL have a dot and a name that says so. A press SHALL open a panel with the same card and the same rules, without opening the main window or bringing it to the front, and SHALL keep a way to the menu. The panel MUST NOT open by itself. The new normal SHALL open its second step in the main window. The same request MUST NOT be open in the panel and in the window at once. The item MUST NOT show a name, a reason or a repository.

#### Scenario: Answer from another app

- **WHEN** the owner presses the item while a browser is in front, and denies the request
- **THEN** the panel closes, the browser is in front, and the main window stayed closed

#### Scenario: New normal from the panel

- **WHEN** the owner chooses the new normal in the panel
- **THEN** the panel closes, and the main window opens with the second step for this request

#### Scenario: Several wait

- **WHEN** three requests wait
- **THEN** the panel shows the one that ends first, and says how many more there are

### Requirement: Private content of a request

The preview, the reason and the repository SHALL be only in memory, and only while a card or page shows them. They MUST NOT be in a log, an error, a file, the clipboard, the title of a window or the menu bar. Closing the card, hiding the window, a lost connection, lost access or another installation SHALL drop them. Another ID of the installation on the live topic SHALL count as another installation.

#### Scenario: Window hidden

- **WHEN** the owner hides the window with a card open and shows it again
- **THEN** the card is closed, the request still waits on Now, and nothing was read

#### Scenario: Another installation

- **WHEN** the selected installation changes while a card is open
- **THEN** the card closes, and nothing is sent to either installation

### Requirement: Keyboard and assistive technology for requests

Every card SHALL have a name, a level 1 heading or the role of a dialog, and a focus that stays inside it until it closes and then returns to where it was. Each amount that differs SHALL be read with its normal. Color alone MUST NOT carry a reason. The time left SHALL NOT be announced again and again, but once when one minute is left.

#### Scenario: Read a difference

- **WHEN** a screen reader reads the box of a request above the normal
- **THEN** it says the memory asked for and the normal in one phrase

#### Scenario: Request ends with the focus on a button

- **WHEN** the request ends while **Approve once** has the focus
- **THEN** the focus moves to **Close**, and the reason is announced once
