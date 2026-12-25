# Design

## Context

While an instance is open, Macus sends its processes with name, arguments, working directory, start time, CPU time and memory. The app shows them as a tree. [`add-macus-instance-detail`](../add-macus-instance-detail/design.md) left finding coding agents for later.

The plan in Macus ([decision 7](https://github.com/upmaru/macus/blob/a9b17ee/openspec/changes/add-native-app/design.md)) already settles that matching happens in the app, with a default list, by "executable or first argument", with agents first and their children below them. This design follows it, except for [four points](#differences-from-the-plan-in-macus).

**Nothing here was checked on a real process.** The rules come from package files, source code and documentation read on 2026-12-25. Section 6 of the tasks checks them.

## Goals / Non-Goals

Let the owner see at a glance which known agents run in the open instance and in which folder. Do not add load to an instance, control an agent, read its files or conversation, or guess what it is doing.

## Decisions

### 1. Only on the instance page at first

| Option | Cost in instances | Privacy | Change in Macus | Result |
| --- | --- | --- | --- | --- |
| **Instance page** | None. The script already runs while the page is open. | Nothing new reaches the app. | None | **Chosen** |
| Instances list, only the instance that was open | None if the last result is kept, or the same script for longer | The app would keep data of an instance it has left. | None | One row with agents and the rest unknown. It reads as "no agents elsewhere". |
| Instances list, watch all running instances | The script runs in each. Every 2 seconds it starts about three processes for each one it finds, so about 90 in an instance with 30 processes. A virtual machine is never idle. | Every command line of every instance reaches the app. | The limit of eight watched instances, which all clients share, would have to grow. The app would need more than one instance topic. | Too costly for a list |
| Instances list, a light summary from Macus | One slower and smaller reading for each instance | Only the kind and number of agents would leave the instance. | A new topic. See [Macus](#macus). | Later |

The figure of three processes comes from reading the script. Its real cost is still to be measured in task 6.4 of `add-macus-instance-detail`.

The Instances list shows nothing about agents, not even a dash, so that it does not suggest there are none.

### 2. How an agent is recognized

**What the app has.** Macus sends the command line and the short process name, not the path of the executable. The short name is no evidence: with Node 24 it is `MainThread` instead of `node`, a program can choose it, and it is cut at 15 bytes. So the rules use the command line only.

**The program** is the file name at the end of the first argument. A first argument that has a space and does not start with `/` is a title and has no file name. `npm exec @openai/codex` is one.

**The script.** If the program is `node`, `nodejs`, `bun`, or `python` with an optional version, take the first argument that is not an option:

- Skip options and, for those that take a separate value, the value: `-r`, `--require`, `--import`, `--loader`, `--experimental-loader`, `-C` and `--conditions` for Node and Bun, `-W` and `-X` for Python.
- For Python, `-m NAME` gives a module instead. For Bun, skip `run`.
- `-e`, `--eval`, `-p`, `--print`, `-c` and `-` mean that there is no script, also with a joined value such as `--eval=code`.

Macus cuts a command line at 4 KiB. The last argument of one that long may be incomplete, so it never counts as the program or script.

The script counts if its file name is the agent's command, as in `/usr/local/bin/gemini`, or if the last `node_modules/` in its path is followed by one of the agent's own files. No other argument counts, so `vim claude` and `node server.js claude` never match.

| Agent | Program | Script and its interpreter | Not a session, by its first word |
| --- | --- | --- | --- |
| Claude Code | `claude`, `claude.exe`, or any file directly in `…/claude/versions/` | Node: `claude`, `@anthropic-ai/claude-code/cli.js` | `daemon`, `remote-control`, `rc`, `agents`, `attach`, `logs`, `gateway`, `self-hosted-agent-proxy`, `self-hosted-runner`, `mcp` |
| Codex | `codex`, `codex-x86_64-unknown-linux-musl`, `codex-aarch64-unknown-linux-musl` | Node or Bun: `codex`, `@openai/codex/bin/codex.js` | `app-server`, `remote-control`, `exec-server`, `mcp-server`, `sandbox`, `agents`, `mcp` |
| pi | `pi`, `pi-rpc` | Node: `pi`, and `dist/cli.js` or `dist/bundle/cli.js` in `@earendil-works/pi-coding-agent` or `@mariozechner/pi-coding-agent` | A number, for another program called `pi` |
| Gemini CLI | None | Node: `gemini`, and `bundle/gemini.js` or `dist/index.js` in `@google/gemini-cli` | `mcp` |
| OpenCode | `opencode`, `opencode2`, `opencode.exe`, `.opencode` | Node: `opencode`, `opencode-ai/bin/opencode` | `serve` |
| Aider | `aider` | Python: `aider`, or the module `aider` | None |
| Amp | `amp` | Node: `amp`, and `dist/main.js` or `dist/amp.js` in `@sourcegraph/amp` | None |
| Goose | `goose`, only without arguments or with `session`, `s`, `run`, `acp` or `term` as its first word | None | Everything else, which includes the database migration tool `goose` |

The first word is the first argument after the program or script that is not an option. Matching is exact and distinguishes upper and lower case. A process in state `Z` or `X` never matches.

**One agent, not two.** Some agents start themselves again: Gemini CLI by default, and Codex and OpenCode in older versions or with an older Node. A process is only a launcher if an interpreter runs it, exactly one of its direct children is the same agent, and its parent is not such a launcher. The child is shown, because it does the work. Everything else counts separately, also an agent that another agent started.

**What supports this.** "Read" means seen in source or documentation, "inferred" follows from it.

| Agent | Read | Inferred |
| --- | --- | --- |
| Claude Code 2.1.358 | [Setup](https://code.claude.com/docs/en/setup): npm and the installer give the same native program, linked from `~/.local/share/claude/versions/`. [Agent view](https://code.claude.com/docs/en/agent-view#the-supervisor-process): each background session is its own process, and a process started with `daemon` is the supervisor. | The supervisor starts sessions by the versioned path. Its "host process" for each session is not described, so one background session could show twice. |
| Codex 0.180.0 | [The npm launcher](https://unpkg.com/@openai/codex@0.180.0/bin/codex.js) replaces itself with the native program, or starts it as a child on older Node. [Subcommands](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/cli/src/main.rs). | |
| pi 1.11.0 | [It sets its title to `pi`](https://github.com/earendil-works/pi/blob/v1.11.0/packages/coding-agent/src/cli/setup.ts), which [replaces the command line](https://github.com/libuv/libuv/blob/v1.53.0/src/unix/proctitle.c). | The command line is then `pi` and empty arguments, without the script. |
| Gemini CLI 0.74.1 | [It starts itself again](https://github.com/google-gemini/gemini-cli/blob/v0.74.1/packages/cli/index.ts) through Node, with Node's options before the script. | |
| OpenCode | npm package files of versions 1.3 to 1.19: a Node launcher and `.opencode` up to 1.15, a native program since 1.16. | The background service has `serve` as its first word. |
| Aider | [Its command](https://github.com/Aider-AI/aider/blob/5dc9490/pyproject.toml) is a Python entry point. | The interpreter comes first and the script second. |
| Amp | npm package files: a native program now, `dist/main.js` before. | |
| Goose 1.64.0 | [Subcommands](https://github.com/aaif-goose/goose/blob/v1.64.0/crates/goose-cli/src/cli.rs), and those of [the migration tool](https://github.com/pressly/goose#usage). | |

**What it misses, and what it gets wrong.** The page cannot mark either, so the guide lists them.

- An agent under another name, inside another program or in an editor, and one that is not in the list. Nothing is shown as a "possible agent", because a guess would be wrong more often than useful.
- **A shared server.** Codex can run its sessions in `codex app-server`. The server keeps the folder in which it was first started, so showing it would name the wrong folder. Then the agent has a row, the commands it runs are below the server, and work can go on after the row has gone. OpenCode 2 has a similar service.
- Another program with the same name: the text editor `amp`, or anything the owner calls `pi`.
- A subcommand such as `claude update` shows for a moment while it runs.
- An option with a separate value before the subcommand, as in `codex -c key=value app-server`, is taken for a session.

Each new agent adds one row, test cases and a check on a real process. GitHub Copilot CLI and Cursor CLI are the next candidates. They are left out because their processes could only be inferred, and the installer that the Cursor documentation now leads to gives the same command names to another program.

### 3. The list is fixed at first

Macus plans an editor in Settings. The app has no Settings page and stores no preferences. A rule is also more than a name: a wrong one hides an agent or shows a database tool as one. So the first version ships the list and names it on the page. The tree still shows every process.

When there is a Settings page, it can add program names of the owner's own and turn listed agents off. The rules above stay in the app.

### 4. What is shown

The Agents list is a table of its own between the state of the reading and the process tree. It has room for up to four rows and scrolls beyond that. Below its heading stands: "Found by program name. A listed agent's process exists. The app cannot tell whether it is working or waiting."

| Column | Value |
| --- | --- |
| Agent | The name in the table above |
| Folder | The working directory of the process, usually the folder in which it was started. It is a path in the instance, not on the Mac. If it does not fit, the start is cut, because the end names the project. |
| Age | The time since the process started: "Under 1 min", "12 min", "3 h 5 min" or "2 d 4 h" |
| CPU time, Memory | Of this process alone, as in the tree |
| Processes below | All its descendants that are listed |

- The rows have the order of the tree, so that they do not jump. Several agents in one folder are several rows. The process ID is in the row's accessible label and in the details.
- CPU and memory do not add up the children. Memory shared between processes would count twice, and the figures would differ from the tree.
- **Age** uses the Mac's clock, because a reading has no time of its own. It updates once a minute while the page is visible and the reading is current. This asks Macus for nothing. A start more than a minute in the future shows a dash, one closer than that "Under 1 min".
- **No activity.** There is no "working", "idle" or "waiting", and no colored dot. An agent that waits for an answer and one that waits for its model look the same from outside, and work can happen in a server. The state of the process, such as "Sleeping", stays in its details, where it already is.

**The tree stays as it is.** Agents and their children keep their place in it. Selecting an agent selects its process, and the tree scrolls to it. Its children are right below. Moving agents to the top of the tree instead would tear them from the shell or `tmux` that started them, and showing them twice would need two selections.

### 5. Selection, focus and updates

There is one selected process and one set of details. Both tables show it.

| Action | Pointer | Keyboard | Result |
| --- | --- | --- | --- |
| Select an agent | Click | Up and Down in Agents | Selected in both tables. Focus and the page stay where they are, and the tree scrolls inside its own frame. |
| Go to it in the tree | Double-click | Enter | Focus moves to the row in the tree. |
| Select another process | Click in the tree | Up and Down in the tree | The Agents selection follows, or ends if the process is no agent. |
| Clear, then go back | | Escape, twice | As today, from either table |

- Tab goes from **Back to Instances** to Agents, the processes and then the details. Without agents it is as today. Opening the page still focuses **Back to Instances**.
- Selection follows PID and start time. If a process runs another program and stops being an agent, it leaves the list and stays selected in the tree. Hidden values are hidden again, as they already are when a command line changes.
- If the last agent ends while Agents has focus, focus moves to the process tree.
- When rows come or go, the list grows or shrinks and the tree takes the difference. The first visible process stays the first. If the page is scrolled and focus is not in Agents, or it is scrolled past the start of the list, its position is corrected by the same height.
- Agents that start or end are not announced. Readings never are.

### 6. States

| Reading | Agents shows |
| --- | --- |
| Current, with agents | "Agents" and their number |
| Current, without | "No known agents", then "The app looks for Claude Code, Codex, pi, Gemini CLI, OpenCode, Aider, Amp and Goose. Others are only in the process list." |
| Current, not all processes listed | The same, with "Only the 4,096 listed processes were checked." |
| Last known, with agents | "Last known agents", with ages up to the time in the notice above. The sentence below the heading is in the past: "A listed agent's process existed at the last reading. The app cannot tell whether it was working or waiting." It never says that they still run. |
| Last known, without | Nothing. An old reading cannot say that there are none now. |
| Not running, no shell, no longer exists, waiting and all others without a reading | Nothing. The notice above gives the reason. |

A stop clears the agents with the processes. After a start they appear with the first reading. "Agent" already names the Incus agent of a virtual machine in one notice. That notice keeps its words, "The virtual machine's agent does not answer", and it never shows together with the Agents list unless the list is last known.

### 7. Folders and command lines

The approved rule shows a folder only for the selected process. **This change relaxes it for recognized agents**, because the folder is what tells two agents apart. The owner decides this, see [below](#decisions-for-the-owner).

- The folder goes through the existing redaction. In the list it always stays hidden where the rules match, also while **Show hidden values** is on in the details. Assistive technology hears "hidden value".
- The folder is not in the tree, a heading or an announcement.
- Recognition returns which agent it is and nothing else. No type holds or prints the argument that matched. This matters because an agent's command line can hold the owner's prompt.
- Everything else in decision 5 of `add-macus-instance-detail` applies unchanged: memory only, nothing in logs, errors, files, fixtures or evidence. Agents are recognized where the reading is built, off the UI thread, and are dropped with it.

### 8. Appearance and assistive technology

Use the existing table, colors and text sizes in both themes. No agent gets a logo or a color. At 960 × 640 all columns fit beside the sidebar. At 800 × 540, Agent, Folder, Age and CPU time are visible, the rest scroll sideways, and the page scrolls to the tree and details as it does now.

The table is named "Agents". A row's label is, for example, "Claude Code in /srv/one, PID 812, agent 1 of 3". Figures stay in the cells, so that a new reading or minute does not repeat the row.

### 9. Room for the terminal, and for start and stop

Those plans touch the same page. This one adds a single section directly above the process tree and changes nothing in the top row, the summary or the state notice. If the terminal brings tabs, Agents belongs to the tab with the processes. An agent that the owner starts in that terminal shows up like any other. A stop clears the list by the existing rules. The three can land in any order, and whichever lands later adjusts the order of Tab.

## Differences from the plan in Macus

| Macus plan | Here | Why |
| --- | --- | --- |
| Match the executable or the first argument | Match the first argument only for an interpreter, and look past its options | Read literally, `vim claude` is an agent, and `node --max-old-space-size=4096 /usr/local/bin/gemini` is not. |
| Seven agents | pi as well | It was named in the request for this plan. |
| A Settings editor | Later | There is no Settings page, and the list is useful without one. |
| Agents and their children grouped at the top | A list of agents at the top, children in the tree | The children are already nested there. |

## Macus

Nothing has to change for this version. When it is approved, the plan in Macus (decision 7, task 6.2 and the requirement "Instance process and agent inspection") should be updated to match.

**For agents on the Instances list** Macus would need, in a change of its own:

- A summary for each running instance with the kind and number of agents only. No folder, argument or process ID.
- A slower reading than every 2 seconds, not counted among the eight watched instances, and only while a client shows it and the owner has turned it on.
- Unknown as a value of its own, for a stopped instance, one without a shell and one not read yet.
- The matching rules in Macus. Its plan now keeps the server neutral, so that is a decision to change there.
- Perhaps no script at all for containers, if their processes can be read once from the Linux machine around them. This was not examined.

**Worth a follow-up in any case.** Macus computes a start time from the kernel's boot time, which can move when the machine's clock is corrected. Every process would then look new and the selection would end. Section 6 of the tasks checks this with a sleeping Mac. Sending the raw start value as well would avoid it.

## Decisions for the owner

The owner approved all five as recommended on 2026-12-25.

1. **Show agents only on the page of an open instance for now?** Recommended: yes. It costs nothing extra. The Instances list needs a change in Macus.
2. **Show each agent's folder without selecting it?** Recommended: yes, with values that look like secrets hidden. It relaxes a rule you approved. The alternative is to show the folder only after selecting the agent, as now.
3. **Start with these eight agents?** Recommended: yes, the seven from the Macus plan and pi. Copilot and Cursor come after a check on real processes.
4. **Ship without a way to edit the list?** Recommended: yes, until the app has a Settings page.
5. **Leave background servers out of the list?** Recommended: yes. They would show a wrong folder. The cost is that work which Codex continues in its server is seen only in the process tree.

## What the checks prove

| Fixtures and tests here | Packaged app and native window | An isolated Macus, with the owner's OK |
| --- | --- | --- |
| The rules give the listed result for each command line | The assembled app starts and holds no sample data | The command lines are those that real agents have |
| Selection, focus and states while readings change | VoiceOver and keyboard use | Folder, age and children agree with `ps` |
| Folders and command lines stay where they may be | | Launchers, background sessions and servers behave as read |

## Risks / Trade-offs

- **The rules age.** These projects release weekly and have changed how they start several times this year. An agent that is missed stays in the tree. The guide gives the versions that were read.
- **A name can mislead.** Any program can call itself `claude`. The page says that agents are found by name.
- **Folders are on screen.** A folder can name a customer or project. It shows as soon as the page opens.
- **The UI has little time to spare.** The largest reading took up to 12.1 of 16 ms. A second table must fit, and task 4.2 measures it.
- **Agents in a Docker container inside an instance** can appear with a folder that is missing or belongs to that container. This was not examined further.

## Migration Plan

One pull request for recognition, one for the view. The list is reachable only with the second. Macus then pins a new desktop build. Going back leaves nothing behind. Archive `add-macus-instances` and `add-macus-instance-detail` first, because this change modifies a requirement of the second.
