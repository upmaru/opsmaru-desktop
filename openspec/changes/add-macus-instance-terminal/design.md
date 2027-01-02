# Design

## Context

The app holds a certificate that Macus trusts with the `incus` scope. The same certificate can open a command in an instance through the gateway's [native Incus API](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/docs/server.md#native-incus). Macus [decided](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/openspec/changes/add-native-app/design.md) that the app's terminal works this way and not through the `/live` channel.

This design follows the source of Macus at `a9b17ee`, its gateway library [`opsmaru_incus` 0.2.11](https://github.com/upmaru/opsmaru-incus/tree/v0.2.11) and [Incus 7.0.2](https://github.com/lxc/incus/tree/v7.0.2). **Nothing here has been run against a real instance.** Places where that matters are marked, and tasks check them.

## Goals / Non-Goals

Let the owner work in a shell in one instance, and always know whether it is open, ended or cannot open. Open nothing without a click. Store nothing. Do not add a general command runner, and do not use the shell to read state for other parts of the app.

## Decisions

### 1. A Terminal tab on the instance page

The page gets two text tabs, **Processes** and **Terminal**. It always opens on Processes. The choice is not saved.

| Part of the page | Processes | Terminal |
| --- | --- | --- |
| Top row | **Back to Instances**, tabs | The same |
| Summary | As today | Left out, so that the terminal gets the height. The header still names the instance. |
| Below | State, tree and details | One line with the user and the state of the shell, then the terminal |

Switching tabs changes nothing else. The shell keeps running, and the app keeps watching the instance as [`add-macus-instance-detail`](../add-macus-instance-detail/design.md) describes.

The page says today "Nothing here changes the instance." That stops being true, so the sentence goes. The one about the script that Macus runs stays with the processes.

**Room for the other two plans.** The plan for start, stop and restart puts its buttons at the right end of the top row, and a result line under it only when there is something to say. Both tabs show them. Its dialog already says that stopping ends open terminals, so this change does not ask a second time. Focus goes from **Back to Instances** to the tabs, then to those buttons, then to the content. Agents belong in the Processes tab.

[`add-macus-instance-actions`](../add-macus-instance-actions/design.md) renamed the requirement "Read-only instance view" to "Limits of the instance view". This change starts from that text and name. It names both exceptions, the three actions and the terminal, and keeps the scenarios of both changes. So `add-macus-instance-actions` is archived first.

Terminal text is 13 px JetBrains Mono, which the app already has. At 960 × 640 that gives about 90 columns, and at 800 × 540 about 69. Programs are told the real size. The page does not scroll in this tab. The terminal does.

### 2. The terminal engine

GPUI Kit 1.0.0, which this repository pins, has no terminal. Neither has 1.1.0, the latest. A terminal needs an engine, which turns a stream of bytes into a grid of cells, and a view that draws the grid.

| Option, as of 2026-12-26 | License | Upkeep and size | Fit |
| --- | --- | --- | --- |
| `alacritty_terminal` 0.26.0 | Apache-2.0 | The engine of the Alacritty app. 44 releases since 2020, the latest in April 2026. A 0.4 MB package. Needs Rust 1.85. Adds six packages and 0.7 MB to the macOS app. | The engine of the merged component, until the switch. It has scrollback, selection, rewrapping on resize, alternate screen and a switch that turns clipboard access off. It takes bytes from anywhere. Its code for local shells is linked but not used. |
| `vt100` 0.18.1 | MIT | Active. Very small. Needs Rust 1.85. | It has a screen and scrollback. We found no selection and no rewrapping on resize, so we would write both. |
| `avt` 0.21.0 | Apache-2.0 | Active. Small. Needs Rust 1.86. | Made for recordings. It leaves input out on purpose. |
| **`libghostty-vt` 1.1.0**, the C library | MIT | The engine of the Ghostty app, released by that project. Its interface is stable since 1.0.0 in November 2026. Its size in our app is not known yet. | **Chosen.** It has all of the above, limits the characters in a cell and the bytes of the scrollback, and is tested with random input by its project. It needs the Zig compiler and our own small binding. |
| `libghostty-vt` 0.2.2, a Rust crate by others | MIT or Apache-2.0 | Contains the engine of July 2026. Its interface still changes. | Its build script clones a repository, and its types cannot move to the thread that reads. |
| Ready-made GPUI terminals: `gpui-terminal`, `gpui_xterm`, `ely-terminal`, `boltz-terminal`, `bezel-terminal`, `gpui-libghostty` | MIT or Apache-2.0 | One has 72 releases in four months, two have one | The first five are built on another GPUI or GPUI Kit than ours, so their views do not fit into our window. The last one brings the native Ghostty library. |
| Zed's own terminal | GPL-3.0 | Active | Its license would apply to our app. |
| A web terminal such as xterm.js | MIT | Active | Adds a browser engine to draw untrusted output. |

**The owner chose `libghostty-vt` on 26 December 2026, in place of `alacritty_terminal`.** The view stays ours. The versions and licenses come from crates.io and the projects' own files.

**Use the C library 1.1.0 through our own small binding, built from its released source.** One step downloads three files: the source, its dependencies and Zig 0.17.1. Their sizes and digests are fixed in this repository. Everything after that works offline, on Apple Silicon, x86-64 Linux and ARM64 Linux. [The engine document](engine.md) compares this with the crate and with a prebuilt library, lists every download, and goes through the present code and its tests point by point.

The component was built and merged with `alacritty_terminal`, and [the prototype](../../../docs/macus.md#terminal-prototype) was measured with it. Those results are true for that engine only. [The list](engine.md#shown-again) says which ones have to be shown again before the switch is merged. Until then the present engine stays, so the other parts of this change can go on. The six checks that need a person at the Mac concern the view, which does not change.

**A guard stands in front of the engine and decides what reaches it.** As soon as this engine may answer a program, it also answers questions that we do not allow, and a minor release added more of them. So the guard reads the bytes first.

- It passes on text and complete sequences from a fixed list, and drops the rest. Titles, links, the clipboard, notifications and images are not on the list. A new version of the engine therefore adds nothing by itself.
- It keeps at most 4 KiB of an unfinished sequence, so the engine never sees one.
- It answers questions about the kind of terminal, the size and the colors itself. The engine answers only for the cursor's position and the listed modes.

The engine is built without images, saved sessions, search and input encoding, and with its safety checks on. A fault in it then ends the app instead of writing to memory it does not own. If that build misses the speed limits, the owner decides.

The view is a GPUI element that draws only the visible rows. It draws each cell at its own place, so text cannot change the order of what is shown. The prototype showed two things that it must do itself:

- **Limit the time for new characters.** The first use of a character takes about 0.1 ms to find a font and draw it. A screen full of new Chinese characters held up the window for 325 ms. So the view keeps the shapes it has drawn and spends at most 5 ms of each update on new ones. The rest appear in the next updates.
- **Have its own input handler.** Input methods need GPUI's text input interface, but the ready-made handler offers accents when a key is held. The view's own handler repeats the key.

### 3. Where the code lives

| Crate | Gets | In the Linux app |
| --- | --- | --- |
| `crates/terminal`, new | The engine, view, keyboard, selection and paste. It knows nothing about Macus and opens no connection. | No |
| `crates/ghostty-vt`, new | The declarations of the C library, a safe type around them and all of the `unsafe` code. Only `crates/terminal` uses it. | No |
| `crates/observation` | States and reasons in plain types. No terminal content. | Yes, unused |
| `crates/workspace-ui` | The tabs, the user field, the states and the question before leaving. The host hands it the terminal view, as it hands over the list today. | Yes. Without a terminal from the host there are no tabs. |
| `crates/macus` | The connection | No, macOS only as today |
| `crates/desktop` | Joins them, in its macOS part only | No |
| `crates/design-review` | The same view with a scripted, invented session | Not applicable |

`crates/terminal` works on Linux, so CI tests it there and design review shows it on both systems. The Linux app does not link it. The isolation check proves both.

### 4. Opening a shell

Before the first shell, the tab shows a **User** field that contains `root`, an **Open shell** button and this text: "What you do in this shell can change the instance. Macus records that a shell was opened, not what you type." Focus stays on the tab. The user's name is not saved, and the field starts with `root` each time the page opens.

One click does this once.

1. Check that a current list shows the instance as Running and that the user name is valid: 1 to 32 letters, digits, `.`, `_` and `-`, not starting with `-` or `.`.
2. Send `POST /1.0/instances/NAME/exec?project=PROJECT` over a new connection with the pinned certificate and the app's own certificate. The owner's bearer credential is not sent. Names are percent-encoded.
3. Read the operation ID and its two secrets from the answer. Check their form before using them in an address.
4. Open two WebSockets on `/1.0/operations/ID/websocket?secret=SECRET`, one for `control` and one for `0`, the terminal. Incus starts the command when both are open and gives up after 10 seconds.

The request asks for `interactive` and `wait-for-websocket`, gives the size in cells, and sets only `TERM=xterm-256color`. The answer can come with a length or in chunks, so read both, up to 64 KiB. `httparse`, which the WebSocket library already brings, reads the parts.

If any step fails, the app closes what it opened and says why. It never repeats step 2, because the first request may have been accepted.

**The command** is one fixed script with the user name as a separate argument. Nothing is inserted into the script.

```sh
sh -c 'if command -v su >/dev/null 2>&1; then exec su -l "$1"; fi
[ "$1" = root ] || exit 125
cd; exec sh -l' macus-shell USER
```

`su -l` gives the user's own login shell. Without `su` it falls back to `sh`, but only for root, because it must not open a root shell when another user was asked for. One request covers both cases, so a failure never has to be answered with a second one. The script needs `sh`, as the process list does.

### 5. While it is open

| Topic | Rule |
| --- | --- |
| Input | Binary messages only. Incus takes a text message as the end of input. |
| Resize | Send `{"command":"window-resize","args":{"width":"90","height":"24"}}` on `control`, with the numbers as text. Send only when the number of columns or rows changed, only the latest, and at most every 50 ms. |
| Signals | Control-C and the others are typed characters, and the terminal in the instance turns them into signals. Incus also accepts a signal on `control`, but it reaches only the command it started, not the program in front. Do not use it. |
| A lot of output | Read a message only when the engine has taken the last few. The gateway and Incus then wait, and so does the program. Nothing is dropped and memory stays limited. Messages above 1 MiB end the shell. |
| Drawing | The engine runs off the UI thread. The view takes the newest grid at most once per frame. |
| Slow input | Queue at most 2 MiB. When it is full, refuse new keys and pastes and say so. Never drop part of a paste. |
| `/live` lost | The shell has its own connections and continues, even while the page marks its status as last known. |

### 6. The end of a shell

When the command ends, Incus sends an empty text message on the terminal connection. The app then draws what is left, closes both connections and asks `GET /1.0/operations/ID/wait?timeout=5` for the exit status. Incus forgets it 5 seconds after the end, so a missing status is not an error. The `control` connection can close first. That alone does not end the terminal.

| What the owner sees | When |
| --- | --- |
| The shell ended, with the exit status if it is not 0 | The normal end |
| This image has no `sh` | Status 126 or 127 before any output, and nothing was typed |
| This image has no `su`, so only root can open a shell | Status 125 before any output, and nothing was typed |
| The virtual machine's agent does not answer. It may still be starting, or it has no Incus agent. | A virtual machine, and the operation failed before any output |
| The instance stopped | A current list reports it as Stopped while the shell is open, or within 5 seconds after a shell ended with status 129, without a status or with its connection |
| The instance no longer exists | The list reported it removed |
| Macus reached its time limit for a connection | The gateway closed with code 1008 and its deadline text |
| Macus ended the connection | Any other close by the gateway |
| The connection was lost | Anything else |

**A status alone never proves that the instance stopped.** Incus gives 129 when it does, but the owner can also type `exit 129`. So the app first shows the status, and changes the reason only when the list confirms the stop. Macus reads an instance again after each event, so a quick restart can pass without the list ever showing Stopped. Then the status or the lost connection stays as the reason, and the app claims no more.

The last three rows add that programs in the shell have probably ended too. The gateway closes its side toward Incus, and Incus then ends the command it started.

The last output stays on screen, dimmed and titled "Shell ended", and can still be read and copied. **Open shell** appears again. A new shell starts with an empty terminal. Nothing opens one except that button.

### 7. Leaving, hiding and quitting

Incus cannot reconnect to a running shell. Closing the connection ends it: Incus kills the command it started and the terminal in the instance hangs up. Programs made to survive that, such as `tmux`, go on.

| The owner | Shell | Question first |
| --- | --- | --- |
| Changes the tab | Continues | No |
| Goes back, opens another page or presses Escape outside the terminal | Ends | If they typed or pasted into it |
| Closes the window while Macus stays in the menu bar | Continues, and the menu says "Shell open in 1 instance" | No |
| Closes the window with no menu | Ends, because the app quits | If they typed or pasted into it |
| Chooses **Quit Macus** in the menu | Ends | If they typed or pasted into it. The window comes forward to ask. |
| Quits from the Dock, logs out or shuts down | Ends | No. GPUI is told only when macOS is already quitting. |

The question is "End the shell in web?" with "Programs running in it will end." and the buttons **Keep shell** and **End shell**. Keep has the focus, and Escape means keep. The app cannot see whether something is running, so it goes by whether the owner used the shell.

**One shell at a time.** Macus allows up to four. There is one window, and a shell ends with its page, so a second one can never be needed here. The bound of four stays for a later change that keeps shells running.

### 8. When the instance or Macus changes

| Event | Result |
| --- | --- |
| The instance stops, restarts or is deleted | The shell ends, with that reason if the list confirms it. A restart does not open a new one. |
| It is renamed | Incus renames only stopped instances, so the shell has ended before. |
| It is replaced by one with the same name | An open shell cannot move, because its secrets belong to one command. It ends with the old instance. A later **Open shell** opens in whichever instance has the name, as [the instance page already explains](../add-macus-instance-detail/design.md#2-two-topics-each-with-one-job). |
| It is paused, which Incus calls Frozen | The shell stays open but typing is off, with "The instance is paused". What is typed meanwhile is not kept. |
| It is not running, or the list is not current | **Open shell** is disabled with the reason |
| The certificate is removed | Macus closes the connections within 5 seconds. The page closes as it does today, and the text on screen is dropped. |
| The server restarts | The shell ends as a lost connection. The page and its last output stay. |
| Macus upgrades the runtime | Incus closes to clients, so the shell ends |
| Another installation is selected | The page closes and the shell ends |

### 9. Limits that can cut a shell

Read in the source and not measured.

| Limit | Value | Effect |
| --- | --- | --- |
| [Silence](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/server/lib/macus/proxy.ex) at the gateway | 60 s | **Should not cut a quiet shell.** Incus [pings each of its connections every 10 s](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instance_exec.go), and the [gateway counts any bytes from Incus as activity](https://github.com/upmaru/opsmaru-incus/blob/v0.2.11/lib/opsmaru/incus/gateway/web_socket_relay.ex). No test covers more than 10.5 s, so tasks 1.2 and 8.3 do. |
| **Lifetime of a connection** at the gateway | **1 hour** | **Cuts every shell after one hour, also a busy one.** |
| Data in one direction | 1 GiB | Ends a shell that printed that much |
| Native requests at once | 64 for all clients | Each shell uses two. Beyond that Macus answers 503, and the app says that Macus is busy. |
| Trust check | Every 5 s | Ends the shell after the certificate is removed. A check that takes over 1 s [also ends it](https://github.com/upmaru/opsmaru-incus/issues/112), which can happen on a very busy Mac. |
| Opening both connections | 10 s, set by Incus | Nothing starts |

The app does not warn before the hour, because Macus does not tell it the limit and the limit may change.

### 10. Untrusted output

Any program in the instance, or a file shown with `cat`, can print control sequences. The person at the Mac trusts the app, not the output.

| A program tries to | The app |
| --- | --- |
| Read or set the clipboard (OSC 52) | Ignores it. Both directions are off. |
| Make a link (OSC 8) | Shows the text only. Nothing in the terminal can be clicked, and no address is opened. |
| Set the title, notify or ring | Ignores titles and notifications. The bell briefly marks the state line, at most once a second, without sound. |
| Get an answer typed into the shell | Answers only fixed questions: the kind of terminal, cursor position, modes, size and theme colors. No answer contains text the program chose. Each has a fixed form in which only numbers vary: the cursor's position, the size, and the number and state of a mode. The number of a mode is the one the program asked about. A question about a color gets the theme's color, even after the program changed it. |
| Use up memory | Scrollback holds about 5,000 lines and at most 64 MB. The engine limits the characters in a cell, and the view draws the first 8 extra ones. The guard in decision 2 limits the length of a sequence, and drops links and titles. |
| Hide or reorder text | Cells are drawn in place, so text direction marks have no effect |

**Paste.** Remove control characters except tab and line break, including the sequence that would end a bracketed paste. Limit a paste to 1 MiB and refuse more. If it has a line break, ask first: "Paste 3 lines?" with the first lines, because each line can run at once. Do not ask when the program in the shell has said that it takes pasted text as one block, as most current shells do.

### 11. Nothing leaves memory

| Place | Rule |
| --- | --- |
| Memory | The engine keeps the screen and scrollback while the page is open. Drop them when the page closes, access ends or a new shell opens. |
| Clipboard | Only when the owner copies |
| Logs and errors | Input, output, secrets and answers from Incus are held in types whose debug output says only that a value exists. Errors are our own words, never text from the server. The engine's log stays off, and nothing from the engine is ever printed. Production installs no logger, and the isolation check keeps it so. |
| Announcements | States only, never terminal text |
| Files | Nothing, including no history and no crash text |
| Fixtures and review | Written by hand, with invented names |
| Evidence | Counts, states, timings and revisions. Screenshots only of design review or of a test instance the test created. |

Macus writes three or four [access records](https://github.com/upmaru/macus/blob/a9b17ee401256f70feb769c1afadc25a110ff8c5/docs/server.md#diagnostics) for a shell, under the app's certificate: the request that opened it, which names the instance, and later the two connections with their length and byte counts. They hold no query, so no secret, and no content. Other Incus clients can see that the command runs and for which user, but nothing typed or shown.

### 12. Keyboard, copy and reading aloud

| Key, with focus in the terminal | Does |
| --- | --- |
| Command with any key | Belongs to the app and is never sent. Command-C copies, Command-V pastes, Command-A selects all, Command-K clears the scrollback, Command-[ goes back, with the question. |
| **Control-Tab and Control-Shift-Tab** | Move focus out of the terminal, forward and back, so nobody is trapped in it |
| Tab, Escape, arrows, Page Up, Page Down, Home, End and Control with a letter | Go to the shell. On the rest of the page they keep their present meaning. |
| Shift with Page Up, Page Down, Home and End | Scroll the scrollback |
| Option with a letter | Types the character of the keyboard layout. Many layouts need it for `@`, `[` or `\|`. |
| Option with Left or Right | Moves by a word |

Kit binds Tab and Command-C for the whole window, so the terminal needs its own key context that comes first. Holding a key repeats it instead of offering accents. Text from an input method appears at the cursor while it is composed and is sent only when it is accepted.

Drag to select, double-click for a word, triple-click for a line. New output does not move the view while the owner has scrolled up. A program that uses the whole screen gets arrow keys from the scroll wheel. It gets no other mouse input in this version.

**VoiceOver.** The terminal is one element with the terminal role, the name "Terminal, web, shell open as root" and a hint for Control-Tab. Its text is the visible screen, readable line by line, with the cursor's place. Opening, ending, pausing and the bell are announced once. New output is not read by itself in this version. The prototype gives macOS the text, each line's place and the cursor. How it sounds still needs a person to hear.

**Colors.** Each theme gets 16 terminal colors that contrast with its background by at least 4.5 to 1, except the one closest to the background. Colors that a program chooses itself are left as they are. Bold text uses the bright colors, because only the regular font is bundled. Changing the theme redraws an open shell without reconnecting. No new font or icon is needed, so the list of bundled files that Macus checks does not change.

## Compared with the plan in Macus

| Point in `add-native-app` | Here |
| --- | --- |
| Native exec over `/1.0` with the app's certificate, opened only by **Open shell**, resizing, closing with its view, access record | The same |
| `su -l` for the chosen user, default root, falling back to `sh` | The same, but `sh` only for root. A root shell for another user's name would be wrong. |
| Up to four sessions | One, for the reason in decision 7. It stays within the bound. |
| "Rendered by the shared desktop terminal component" | There was none. This change makes it. |

## Macus

**Nothing has to change for the terminal to work.** Recommended before it ships:

1. **Raise the lifetime of a native connection from 1 hour to 24 hours.** In `server/lib/macus/proxy.ex`, set `@max_lifetime` to `86_400_000`, the most the gateway library accepts. The same value is used there as `peer_grant_ttl`, which decides how long another Incus server may take part in a copy. Give that its own constant and keep it at one hour. Change the limits table in `docs/server.md`. Silence, trust checks, data and the number of requests keep their limits. The longer lifetime would also apply to downloads, uploads and event streams that keep moving. If that is not wanted, the library first needs a separate lifetime for WebSockets.
2. **Test the quiet shell.** Add a gateway fixture with a backend that only pings for longer than the silence limit, and check that both connections stay open.

Useful but not needed: the open issue [opsmaru-incus#112](https://github.com/upmaru/opsmaru-incus/issues/112), so that a slow trust check does not end shells.

## What the checks prove

| Fixtures and tests here | A native window, without a real Macus | An isolated Macus, with the owner's OK |
| --- | --- | --- |
| Every request, message, limit and end, against a local TLS server | The assembled app starts and offers no shell | A real shell in a container and a VM |
| Control sequences, paste rules and privacy | Input methods, VoiceOver, key repeat and focus | Resizing, Control-C, full-screen programs |
| Speed and memory with a lot of output | Both themes and window sizes | Quiet for minutes, and past the hour |
| Linux app unchanged | | What still runs after closing, quitting and a crash |

## Risks / Trade-offs

- **It is a root shell.** The certificate already allows this, but now it is one click away. The app opens it only on that click and says what it can do.
- **A shell in a hidden window can be forgotten.** The menu says that one is open, and the gateway's lifetime ends it.
- **The engine is a large dependency that reads untrusted bytes, and it is not written in Rust.** It is pinned to an exact version, built with its safety checks on and tested here with random input. A fault that those checks find ends the whole app, and with it the shell. A security fix needs a new desktop build.
- **The guard is security code of our own.** A mistake in it can let a sequence through. The engine therefore gets no function for the clipboard, titles or notifications, and a test compares every answer with the fixed list.
- **The binding is written by hand.** A wrong size or offset would damage memory. A test compares it with the library's own list of types.
- **Building needs a second compiler.** Zig is not at 1.0, so an update of the engine can need another Zig version. Each update is a reviewed change of the digests.
- **The drawing and accessibility parts are ours to maintain.** That is the cost of not finding a component that fits.
- **The question can appear when nothing is running.** The app cannot know better.
- **A crash of the app** closes its connections. The gateway should then end the shell, as the source reads. Task 8.4 checks it.

## Migration Plan

1. The prototype showed that the approach works. It is not merged. Its checks by a person can finish while the next steps go on.
2. Merge `crates/terminal` with design review, then the connection, then the tab. The tab appears in the app only with the last part. The engine is switched in between, [in steps of its own](engine.md#landing-without-stopping-other-work), and before the measurements in sections 6 to 8 of the tasks.
3. Change Macus before it pins that desktop build. The bundle must then also carry the license texts of the engine and of what is linked into it.

Going back to the previous pin leaves nothing behind. Archive `add-macus-instance-detail` first, then `add-macus-instance-actions`, then this change. The first adds the requirement that the second renames and this one modifies.
