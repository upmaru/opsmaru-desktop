# Requests of agents

An agent can ask for a project of its own, for the project of another agent, or for a container. The card shows what it asks and takes the answer. Macus does not offer such requests to the app yet, so the product shows none, and the card is only in the review app, with invented facts.

[`request::Card`](../../crates/workspace-ui/src/request.rs) is one view with a model of its own. It asks nothing itself. The host gives it a `Request`, sends its `Answer` and reports the `Outcome`.

## The card

| Request | First on the card | Main button |
| --- | --- | --- |
| Open a project | The points | **Open it** |
| Open it again | When you closed it, and how many containers are still in it | **Open it again** |
| Join the project of another agent | What the agent could then see | **Let it join** |
| No more projects fit | That you have to close one first | **Show projects** |
| Create a container | Why Macus asks | **Approve once** |

An agent works in a repository or in a folder without one. The card says which, and gives a folder only its own name, so the code that reads the requests has to refuse a path. A folder belongs to one agent, so nobody can ask to join its project, and the model has no such request.

For a container, the box has every reason that Macus gives, warnings first. If a container goes beyond your normal, it shows only the amounts that differ. **Approve and make this the new normal…** is there only if Macus suggests a normal that belongs to this request. It leads to a second step with the limits of each container and four totals that you can change. What differs from before says what it was, and a new image says that it is new. Nothing is sent before the last button there. A total that is too small for what the project has with this container cannot be sent, and neither can one above 9,999. That is a limit of the app, unless Macus suggests more.

The suggestion must include exactly the images from before and the one requested. Each per-container limit must be the larger of the previous limit and the requested amount. If the images or limits differ, the card hides the third choice without trying to correct the suggestion. It does the same if it cannot show a name in full. **Approve once** and **Deny** stay. Two images of the same release and day show the start of their fingerprints.

The second step shows the exact per-container limits, using bytes for an amount that is not whole in MiB. The project totals may be larger than the minimum. The **Memory** and **Disk** totals round up to whole GiB so the project still fits. The answer includes the images and limits shown and only the four totals you see when you confirm, including any edits. A `Normal` has only what the step shows, so the code that reads the requests has to leave out a suggestion with anything else in it, such as another network.

An empty `why` means that the product said "inside the normal". A missing reason must never become that, so the code that reads the requests has to refuse it. For a request that it refuses, the host gives `Wants::Unreadable`. The card then says **This request can’t be shown**, who asked, when, and when it ends. It has only **Close**, and the request still waits.

The dark box has the request as the agent sent it. A hidden value is named and not shown. Characters that nobody can see stand as their codes. Everywhere else a text of the agent ends after 200 characters, and the line below the title always says when it asked.

## An answer

- The focus starts on **Deny**. Return presses only what has the focus, and a key that is still held from before does nothing. Escape closes the card without an answer.
- An answer goes out once. The card never sends it again. If nobody knows what came of it, the card says so, and **Check again** asks only for the result.
- An ordinary update to a waiting request shows the first step again. Approval waits one second. You can still click **Deny** immediately. If the request or step changes while you hold a button, releasing it sends nothing. Press again for the choice now shown.
- When an answer or **Check again** brings back changed content, a refused normal or an unsent answer, the card ignores both approval and denial for one second. Either button can move under the pointer. If **Show projects** replaces **Open it**, it also waits one second before it can open the page.
- When Macus refuses a normal, the card hides the original suggestion, even if the owner edited the totals before sending it. A refresh with that same suggestion cannot bring it back on this card. A different valid suggestion can be shown.
- The same one-second wait applies when **Check again** reports that confirmation was canceled. Canceling the Mac’s confirmation directly lets you click again immediately if the request stayed the same. If Macus sent a changed request during confirmation, the card shows the new version and ignores both answers for one second.
- A request that has ended cannot be answered. The card checks the clock at each press and before offering another answer after a canceled or unsent attempt, even without an end notice.
- `Card::end` reports that the request with this ID can no longer be answered. While an answer or **Check again** runs, the card keeps the first end and matching project progress. A result of the answer itself (`Done`, `Opening` or `Ended`) counts first. A result of an earlier attempt changes nothing.
- For a container, **Check again** can confirm approval even if a notice of denial, expiry or loss of access arrived during the check. This holds for **Approve once** and for approval with a normal. Approval alone says nothing about whether the container was created.
- After an uncertain project approval, a check that reports approval alone counts as a notice. If the card already has a denial, expiry or loss of access, that end takes precedence over the notice and any separate progress updates.
- Matching progress shows how the project opens even if confirmation was canceled, the answer never arrived, Macus refused the answer without ending the request, the request changed or the approval result is unknown. An approval notice can come before or after that progress. With an end alone the card offers only **Close**.
- A direct reply to **Deny** cannot open a project. If the result is unknown, **Check again** can find an approval elsewhere. The card keeps matching project progress whether it arrives before or after that check reports approval. A known denial, expiry or loss of access still ends the request. When that denial matches the owner’s answer, the card reports the denial without guessing where it was given.
- For a project, the card follows each step until it is open. The request ID, project and agent in `Opening` must match the card. **Cancel** stops the opening. Escape closes the card and leaves the work running. To restore saved progress, call `Card::resume` before creating a card. It returns the card for later calls to `Card::follow`, or `None` on a mismatch without moving focus. The approval must be at or after the request and before its deadline. Each later step must report exactly the same approval timestamp as the first step, including fractions of a second. Once approved, the project can still be opening after that deadline. The furthest step counts even when the initial reply comes last. A stopped step stays visible until **Try again** or a later step.
- A check that finds the same decision as the owner's answer cannot tell where it was given. The card reports that decision without naming a place. After an uncertain approval, a check that finds an approved project keeps matching progress whether the steps arrive before or after the check. When Macus directly refuses an answer because someone already answered, the card says so and offers only **Close**, even if it also receives project progress. A check that finds the opposite decision also says it was answered elsewhere.
- **Close** and Escape only dismiss the card. **Cancel** and **Try again** ignore presses for one second when progress first appears or reopens, after a retry or when **Try again** appears or disappears. This protects a click where the other button used to be. A press on **Try again** applies only to the step and stop time shown when the press began. If either changes before you release the button, press again for the new failure. When the card returns to **Deny**, Return and Space wait one second too. The owner can still click **Deny** immediately after an ordinary change or **Back**.

### Reporting a retry

Keep one `SavedOpening` in memory per approval, starting with `SavedOpening::from(opening)`. The host must keep this state in sync with the progress on the card. The callback receives only the request, so it cannot independently verify which failure the owner saw.

1. **Try again** clears the stop on the card and calls `Host::again` once. Inside the callback call `saved.retry(request)` before dispatch. Retry only the returned stop, without sending another approval. A mismatch or a repeated call returns `None`.
2. Report later snapshots to `saved.follow(report)`, including while the card is closed. Pass accepted updates to the open card with `Card::follow`. Keep the saved state when the card closes. Discard it on cancellation or a change of installation.
3. Pass `saved.clone()` to `Card::resume`. A bare `Opening` carries no retry history. Replacing the saved state with a repeated snapshot could offer the same failed step again.

If the retry cannot be delivered, report a new stop on that same step. Keep the confirmed `made` and `access` values. Only confirmed progress may advance them. A repeated report of the original stop is ignored and would leave the card waiting.

For each new failure on the same step, `stopped` must be strictly later than the last stop, even if the clock stands still or goes backwards. The host must preserve that order across refreshes. A later step can fail at the same time. The current sample interface uses one timestamp for both order and display and has no separate delivery error. A product host needs a reliable way to order failures and distinguish delivery problems from a step that failed in Macus.

## In the menu bar

The same card is 420 wide there, or as wide as its place. The review app draws it below the title bar at the right. The panel for it does not exist yet.

- A text that has no room goes on in the next line, also an amount and its normal. Only a very long name in the question ends with an ellipsis. The exact request has all of it.
- A question that needs two lines has two lines of about the same length. The name of an agent stays in one line, and so does **at** with its time. A screen reader gets the usual text.
- It has no second step. The third choice says that it opens Macus. It closes the card with `Left::ForWindow`, and `show_normal` opens that step on a card in the window.

## Keyboard and screen readers

| Key | What it does |
| --- | --- |
| Tab, Shift-Tab | Go through the choices and fields. They stay inside the card |
| Return, Space | Press what has the focus. A key that is still held does nothing |
| Escape | Closes the card without an answer |
| Page Up, Page Down, Home, End | Scroll the middle, unless a field has the focus |

Tab goes from **Deny** to the main button, the third choice and back to **Deny**. In the second step it goes from **Back** to the main button and the four totals. No key gives a yes without the focus on its button.

When the card closes, the focus returns to where it was before the card opened. If something else has taken the focus meanwhile, it stays there. A host can choose another place when it hears `Left`, for example if the control from before is gone.

The card is a dialog. Its name is the question with the line below it. The question is a heading, and each reason is a group in which an amount and its normal are one phrase. A total says its unit, what it was and what is wrong with it. Every reason has an icon and words besides its color.

The card announces a change, what is wrong with a total, what became of an answer and the end of a request. It says once that one minute is left, and does not count down.

This was tested with the accessibility tree of the app. VoiceOver was not tried.

## Differences from the approved pictures

In both forms:

- The card is solid. GPUI cannot blur what is behind it in its own window. The panel can become translucent when it has a window of its own.
- The focus ring is the one of the whole app. It lies on the edge of the button, not around it with a gap.
- The container of another agent has the general icon for an agent. The app shows no logo of another company.
- The box for joining a project does not say who made the containers, because Macus does not report it. The box is therefore one line shorter in the menu bar.
- Behind the card is the sample workspace. If the window is low, the middle of the card scrolls and a line stands above the choices.

Only in the menu bar:

- The line around the card is part of its 420. In the picture it lies outside, so that card is 422 wide with it. The texts have the same room.
- In *Card, first container*, "wants" is on the second line of the box instead of the first.
- The pictures show the menu bar of the Mac with the dot, and a terminal. The review app has neither. The line to other requests and to the menu comes with the panel.

Only in the window, for a request with an unknown result, "the" is on the first line of the box instead of the second.

## Synthetic pictures

Run this from the repository root with a fresh output directory. It writes 416 PNGs covering 52 scenes in Light and Dark at 1280 × 820, 960 × 640 and 800 × 540, and at the first size with increased contrast too. A second argument chooses the scenes with that text in their name.

```sh
TZ=UTC cargo run --locked -p design-review --example request_frames -- target/requests
```

The frame opens the card with `Workspace::review_request`, over any page. [Cards over a page](README.md#cards-over-a-page) says when it does not, and what closes it.

In the interactive review, open **Requests** in the toolbar and choose **Next scenario**.
