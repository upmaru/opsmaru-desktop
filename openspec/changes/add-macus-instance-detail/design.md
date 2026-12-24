# Design

## Context

The app holds one `/live` connection and joins `instances` while the Instances page is visible. Macus also offers [`instance:PROJECT:NAME`](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus_web/instance_channel.ex) to the same certificate. While anyone is subscribed, the server runs [one fixed script](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus/live/instance/snapshot.ex) inside the instance. The script reads `/proc` every 2 seconds, and the server sends the whole snapshot when it differs from the last one.

This design follows that code, not only the plan in Macus. Neither has been checked here against a real instance.

## Goals / Non-Goals

Let the owner see what runs in one instance and trust what the page says about it. Send nothing but joins, leaves and heartbeats. Do not poll, signal processes, run commands from the app or store anything.

## Decisions

### 1. The detail is a view of the Instances page

Instances stays the open page in the sidebar. The header shows the instance name. The view starts with a **Back to Instances** button, then the summary, then the processes. It has no tabs until the terminal gives it a second view.

| Action | Pointer | Keyboard | VoiceOver |
| --- | --- | --- | --- |
| Select an instance | Click its row | Up and Down in the table | As today |
| Open it | Double-click, or **Open** above the table | Enter in the table, or Tab to **Open** | Press **Open**, named "Open web in project default" |
| Go back | **Back to Instances**, or Instances in the sidebar | Escape or Command-[ | Press **Back to Instances** |

**Open** appears beside the selected instance. Rows are not buttons for assistive technology, so the button is needed as well as the double-click.

Opening moves focus to **Back to Instances** and announces the name, project and state once. Going back selects the same instance and returns focus to the table. If the list is still on its way, as after a hidden window, both happen when it arrives, but focus stays where the owner has moved it since. If the list reported it removed, nothing is selected, even if a new instance has its name, and focus goes to the table, or to Instances in the sidebar when there are no rows. In the process table, the first Escape clears the selection and the next one goes back.

Hiding the window drops the data but keeps the instance open. A change of installation, or losing access to workloads, returns to the list page, which already explains both.

### 2. Two topics, each with one job

The `instances` topic stays joined. It decides whether the instance exists and supplies its type, status and image. The `instance` topic supplies only the reading from inside it.

- Join after a current list contains the instance. Join a stopped one too: the server runs nothing in it, and sends a reading by itself once it starts.
- Leave when the owner goes back, opens another page, or hides or closes the window. The menu never joins. The server ends its script about 5 seconds after the last subscriber leaves.
- Leave when the list reports the instance removed, by a `remove` or by a complete list without it. Clear the reading and say that it no longer exists. Stay on the view, so that the page does not change under the owner. From then on, do not join for a new instance with the same name, even after a reconnect or a hidden window. The owner opens that one from the list.
- Never hold more than one `instance` topic. Leave the old one before joining another, and drop late replies by their join reference.
- If only this topic is lost, or a join is not answered within 10 seconds, rejoin on the same connection after 1 to 30 seconds, as for the list. The list and Overview continue. A current reading resets the wait. If only the list is lost, its status is marked as last known and the reading continues.
- Check the name with the server's own rule before joining: 1 to 255 bytes of printable ASCII without `/`, and no `:` in the instance name.

**A replacement can go unnoticed.** Macus identifies an instance [only by project and name](https://github.com/upmaru/macus/blob/11785ec20d8e065ba667298d7c3229db814218eb/server/lib/macus/live/instances.ex). The list has no creation time or other lasting identity. If another client deletes an instance and creates one with the same name while the connection is down or the window is hidden, the next list looks as if nothing happened. The same can happen while connected, because the server answers a delete event by reading that name again. The view then continues with whichever instance has the name now. Its next snapshot replaces the whole reading, so the two are never mixed. A reading kept through a lost connection stays marked as last known until then, and hiding the window drops it.

Asking the owner to reopen the instance after every gap would avoid this, but it would close the view on each server restart and upgrade. A new start time proves nothing, because a restart changes it too.

### 3. What the reading shows

A snapshot replaces the last one. The app keeps no history.

| Shown | Source |
| --- | --- |
| Name, project, type, status, image | The list |
| Started | Start time of process 1. Not `booted_at`, which in a container should be the boot time of the Macus virtual machine, because the script reads the kernel's value. |
| CPU | `cpu_percent`, as a share of all the instance's CPUs, with their number. The first reading after a start has none. |
| Memory | Total minus available, and total |
| Addresses | The first eight and how many more. IPv4 has no interface name. Loopback and link-local IPv6 are not sent. |

A missing value is a dash, never zero.

**Process tree.** Use the table that the list uses, with Name, PID, CPU time, Memory and Started. Kit's own tree has no columns. Indent a child under its parent, in PID order among siblings, so that rows do not jump as usage changes. The tree is always fully expanded, with no filter, sorting or collapsing. Stop indenting after eight levels. The accessible row label gives the level and the parent's name. A process whose parent is not listed is a root. The snapshot is not taken at one instant, so also break any parent loop.

Show CPU time rather than a percentage for each process. A snapshot has no timestamp to divide by.

Identify a process by PID and start time. Selection and focus follow it, and end when it does. An update must not scroll the table.

**Details of the selected process.** Show its state, parent, working directory and command line below the table. The command line wraps in a box of limited height that scrolls. Arguments that contain spaces are quoted, and an empty one shows as `""`. Empty arguments at the end are left out, because a program that renames itself leaves them behind. Macus sends at most 4 KiB of it without saying that it was cut, so add a note at that length.

**Limits.** Macus lists at most 4,096 processes and counts the rest. Show "4,096 of 5,210 processes" and say that the rest are not listed. The table draws only visible rows. Read the message and build the tree off the UI thread, and keep only the newest reading if the UI is behind. Macus limits a raw snapshot to 1 MiB. As JSON that is at most about 8 MiB, inside the client's 16 MiB message limit, so an oversized message still means the list.

### 4. States

No message means no change, not a problem: the server stays silent while a reading is the same. So the app never marks a reading old by its age. Only an event does.

| State | When | Processes show | Old reading |
| --- | --- | --- | --- |
| Waiting | `pending` without an old reading, or `not_running` or `not_found` although the list says Running | That the first reading has not arrived | Cleared |
| Live | A snapshot | The tree | Replaced |
| Not running | `not_running` | The status from the list, and that Macus reads only running instances | Cleared |
| No longer exists | The list reported it removed | That it was deleted or renamed, and **Back to Instances** | Cleared |
| No shell | `no_shell` | That the image has no `sh`, which Macus needs | Cleared |
| Agent not answering | `agent_unavailable` | That the virtual machine may still be starting, or lacks the Incus agent | Last known |
| Incus closed | `incus_closed`, and the list says the same | That Incus is closed, for example during an upgrade | Last known |
| Too much to read | `snapshot_too_large` | That the process list is larger than Macus can read | Last known |
| Macus is busy | Join refused with `watch_limit` | That Macus already watches eight instances. It tries again. | Last known |
| Interrupted | Topic or connection lost, or any other reason | That reading was interrupted and the app is trying again | Last known |
| Cannot be watched | The name fails the check, or `invalid_topic` | That the live channel does not accept this name | None |
| Incompatible | Another version, a missing field, or no such topic | That the versions of the app and Macus do not match | Last known |

Two details come from the server code. It reports `incus_closed` for a second or more whenever its script ends, for example when the instance stops. The app believes that reason only while the list is closed too, and otherwise shows **Interrupted**. It also keeps saying `not_running` after a start until the first reading arrives, which is why the list decides. While the list is not current, `not_running` counts as it is.

**Last known** keeps the summary figures and the tree, titled "Last known processes" with the reason and the time they stopped being current. They become live only with a new snapshot, so `pending` after a reconnect leaves them as they are. Process details are cleared when the processes are known to be gone, so a stopped instance never shows a process list.

If the server refuses this topic as unauthorized although it admits the app to the list, the reading is cleared and the state is **Interrupted**. If the list is lost before the first reading, the state gives the list's reason. A name that cannot be watched and an incompatible version are not tried again until the owner opens the instance again, the view is shown again or the connection is made again.

If the gateway is unavailable and there is no reading, show the existing connection message. Every state has text, an icon and a color from the current set, and is announced once. Readings are never announced.

### 5. Command lines and working directories

Both can hold passwords and tokens. The owner may see them, because the certificate already gives full access to Incus. Nothing else should.

| Place | Rule |
| --- | --- |
| Screen | Show them only for the process the owner selected, with values that look like secrets hidden (decision 6). The table and its accessible labels have the short process name only. Offer no copy button. |
| Memory | Keep the newest reading only. Drop it when the view closes, the window hides, the instance stops or access ends. |
| Logs and errors | Hold them in a type whose debug output says only that a value exists. Put no process data in an error, panic or announcement, and never print a received frame. The WebSocket library can log frames at its most detailed level, so production installs no logger. |
| Files | Write nothing. |
| Fixtures and review data | Write them by hand from the server source, with invented names and arguments. Never record them from an instance. |
| Evidence | Record counts, states, timings and revisions. Take screenshots only of design review or of a test instance whose processes the test started. |

Tests put a marker value in every process name, argument and directory, then search all other output for it.

The short name can also be set by a program, but Linux limits it to 15 bytes. Displayed text drops control and invisible characters, as in the list.

The page says that Macus runs a small script inside the instance while the view is open, so the owner knows what looking involves.

### 6. Values that look like secrets are hidden by default

In the details of the selected process, replace each value that looks like a secret with `••••••`. The mask has the same length for every value, even an empty one. The rest stays readable, for example `python3 server.py --password ••••••`.

**This is best effort.** It misses secrets in unusual forms and sometimes hides something harmless. So decision 5 stays as it is for the whole command line, recognized or not. The page always shows a note below it. It is "Values that look like passwords or tokens are hidden. Other secrets may still be visible.", also when nothing was hidden. While the owner shows the hidden values it is "Hidden values are showing. Other secrets may also be visible." The state that draws the values also picks the note, so the two cannot disagree. A change of the note is not announced.

**The control.** A **Show hidden values** button sits beside the command line, only when something is hidden there or in the working directory. It covers both, for the selected process only. Click it, press Enter or Space on it, or press it with VoiceOver. It then reads **Hide values**, keeps focus and announces "Hidden values shown" or "Values hidden", never a value.

Values are hidden again when the selection changes, the process ends, its command line or working directory changes, the reading is cleared, the view closes or the window hides. Nothing is saved, so every process starts hidden. If the button disappears while it has focus, focus goes to the process table.

**Accessible text matches the screen.** It is built from the masked text and says "hidden value" for each mask. The full text reaches the view only while the owner shows it.

**Rules.** Turn line breaks and tabs into spaces and drop control and invisible characters first, so that they cannot split a name. Then apply every rule to every argument and join overlapping matches. Add quotes after masking, so that they do not show that a hidden value has a space. Upper and lower case count the same, except in known prefixes.

A name is split into words at punctuation, digits and a change from lower to upper case. It suggests a secret when any of these is true:

- A word ends with `password`, `passwd`, `passphrase`, `secret`, `token`, `credential` or their plurals, or with `apikey`, `privatekey`, `secretkey`, `accesskey`, `storepass`, `keypass`, `requirepass` or `masterauth`. This covers `PGPASSWORD` and `clientsecret`.
- The last word is `pass`, `pwd`, `auth`, `authorization`, `cookie`, `sig` or `signature`. `PWD` alone with a value that starts with `/` is the working directory.
- `key` follows a word that ends with `api`, `secret`, `private`, `access`, `auth`, `signing`, `encryption`, `master`, `account` or `shared`. A bare `key` does not count, because it is usually a file or a sort key.

It does not when the last word describes something else: `file`, `path`, `dir`, `url`, `uri`, `endpoint`, `name`, `type`, `count`, `limit`, `length`, `size`, `ttl`, `expiry`, `timeout` or `stdin`. Nor does a name with `tokens` whose value is only digits, as in `--max-tokens 4096`.

| Rule | Hidden |
| --- | --- |
| Option with such a name | The next argument, unless it starts with `--`, which is taken as another option. Options starting with `no-` have no value. |
| Such a name before `=` or `:` | The rest of the argument, if the name starts it or follows another `=`. Otherwise up to the closing quote, or up to a space, `&`, `;` or quote. The closing quote is the one that matches a quote directly before the value or the name, and an escaped quote does not count. This covers assignments, JSON, URL queries and headers. If a header's value is in the next argument, that one. After `Bearer`, `Basic`, `Digest` or `Token`, also the next word or argument, unless that argument starts with `--`. |
| An argument with spaces, such as a script for `sh -c` | Also the word or quoted text after such an option inside it |
| `Bearer` | The next word, in the same argument or the next, unless that argument starts with `--` |
| `scheme://user:password@host` | The password. For `http` and `https`, also behind another scheme as in `git+https`, everything before `@`, because tokens are also used as the user. |
| `-----BEGIN … PRIVATE KEY-----` | Up to the matching end, across arguments, or to the end of the command line |
| JWT | `eyJ` and base64url text with at least one dot, to its end |
| Known prefixes: `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_`, `glpat-`, `xoxa-`, `xoxb-`, `xoxp-`, `xoxr-`, `xoxs-`, `xapp-`, `sk-`, `sk_live_`, `sk_test_`, `rk_live_`, `rk_test_`, `AIza`, `npm_`, `pypi-`, `hf_`, `dckr_pat_`, `hvs.`, `hvb.`, `SG.`, `whsec_`, `AGE-SECRET-KEY-1` | The whole token, if at least 16 letters, digits, `_`, `-` or `.` follow, with a digit among them |
| Short options of four kinds of program, known by the file name in the first argument | The value of the first `-p` of `sshpass`, joined or not, `-pVALUE` of `mysql` and `mariadb` and their `dump` and `admin` tools, `-a` of `redis-cli`, and the part after `:` in `-u`, `-U`, `--user` and `--proxy-user` of `curl` |

Other short options are not hidden. `-p` usually means a port, and hiding it everywhere would teach the owner to show values every time.

**A command line cut at 4 KiB** can end inside a secret. In its last argument, also hide a URL's text after `://` when it ends before the host is complete, and a JWT or known prefix of any length that runs to the end.

In a working directory, the same rules apply to the path as one argument, so `/srv/token=example-one` shows as `/srv/token=••••••`.

**In the app, not in Macus.** The app already receives the full text, and only the app can show a value again without another request. The scanner is a small pure function over at most a few KiB, run once when the selected text changes. It needs no dependency. [The test cases](tasks.md#redaction-cases) define its results.

### 7. Agents come later

Macus plans to group processes that look like coding agents, such as `claude` or `codex`. **This change leaves that out.** It needs an editable list of names, and the app has no settings page to edit it. It also has to match on arguments, which this change keeps out of the table. The tree is useful without it, and the matching can be added on top without another server message.

## Macus

No server change is needed before or during this work. These limits are worth a follow-up there. Until then the page or the workspace guide explains them.

- A snapshot above 1 MiB fails as a whole, so an instance with many long command lines shows nothing.
- Nothing marks a command line that was cut at 4 KiB.
- Macus sends secrets as they are. Hiding recognized values on the server would keep them out of every client's memory and give all clients the same rules. But no client could show them again without a new request, and the certificate gives access to them anyway. Worth it only if more clients appear.
- The list does not say when an instance was created, so the app cannot recognize a replacement with the same name. A lasting identity in the list would let it.
- `incus_closed` also covers a script that ended for another reason.

## What the checks prove

| Fixtures and tests here | A native window, without a real Macus | An isolated Macus, with the owner's OK |
| --- | --- | --- |
| Joining, leaving, every message and every state | The assembled app starts and holds no sample data | A real container and VM show their own processes |
| Tree, selection and focus while readings change | VoiceOver and keyboard use in a native window | Figures agree with `incus info` and `ps` |
| 4,096 processes every 2 seconds within the time limits | | The script stops after the view closes |
| Command lines appear only in the selected process, with every redaction case as listed | | States during a stop, an upgrade and a restart |

Fixtures follow the server source at one pinned revision. They do not prove that an installed Macus behaves the same way.

## Risks / Trade-offs

- **Command lines are on screen.** Someone watching the screen can read the one that is selected, including any secret the rules miss.
- **Hiding can look like safety.** The line below the command line says that other secrets may be visible, and the wording never claims otherwise.
- **The rules need care.** New token formats appear. Each change to the rules adds a test case.
- **Similar processes look alike.** Several `python3` rows differ only by PID until one is selected. That is the cost of keeping arguments out of the table.
- **Looking has a cost.** The script starts several commands for each process every 2 seconds. With thousands of processes that is real work inside the instance. Hardware checks measure it.
- **Container figures depend on Incus.** CPU and memory come from the container's own `/proc`, which must be limited to the container. Hardware checks compare them.

## Migration Plan

Merge the live reading first, then the view. The view is reachable only once both are in. Macus then pins a new desktop build. Going back to the previous pin leaves nothing behind. Archive `add-macus-instances` before this change, because the view relies on its requirements.
