# Tasks

The owner approved this plan on 2026-12-25 with the recommended answer to each of its [five questions](design.md#decisions-for-the-owner). Section 1 is one pull request, sections 2 and 3 another.

## 1. Recognition

- [x] 1.1 Add the rules in decision 2 to `crates/observation` as a pure function from a process to a known agent or none. Test every row of [the cases](#recognition-cases), every listed program, script file, package and excluded word, each interpreter option with and without a value, empty arguments, a command line cut at 4 KiB and random input. Verify that it runs in linear time, never panics and adds no dependency.
- [x] 1.2 Find the agents of a reading where it is built, with folder, start time, figures and number of processes below each. Test launchers and their children, a launcher with two such children, an agent started by an agent, missing parents, a parent loop, processes that have ended, and 4,096 processes that are all agents. Verify that every process keeps its place in the tree.
- [x] 1.3 Feed command lines through the messages of `crates/macus`, with fixtures written by hand. Extend the marker test of `add-macus-instance-detail` task 1.4 to agents: a marker in a prompt argument, a folder and a script path must appear in no error, debug output, standard output or file.

## 2. Agents on the instance page

- [x] 2.1 Add the Agents table as in decision 4, with ages as in the same decision. Test every column, missing values, a folder that is cut at the start, a folder with a hidden value in its visible and accessible text, and that hidden values stay hidden in the table while the details show them. Test ages at each unit, for clocks that differ, and that they stop with the reading. Verify that the minute update runs only while the page is visible, current and has agents, and sends nothing.
- [x] 2.2 Share one selection between both tables as in decision 5. Test pointer, keyboard and accessible press in each direction, Enter, double-click, Escape and the order of Tab with and without agents. Test at 800 × 540 that selecting an agent does not scroll it out of view.
- [x] 2.3 Test live updates: agents that start and end before, after and at the selected one, the last agent ending with focus in Agents, a PID used again, a process that becomes another program, and a launcher whose child appears later. Verify that focus, selection, the first visible row of the tree and the position of a scrolled page hold, and that nothing is announced.
- [x] 2.4 Show every state in decision 6. Verify that no text says that there are no agents without a current reading, that the note about working and waiting always shows with agents, and that no text, icon or color claims activity. Include a connection that is lost before the instance reports it, more processes than the limit, and an instance that stops and starts.
- [x] 2.5 Add review scenes with invented folders: several agents, two in one folder, a folder with a hidden value and one without a folder, no known agents, last known agents, and 4,096 processes with agents. Render them at 960 × 640 and 800 × 540 in both themes and look at each. Update the README, workspace guide and `docs/macus.md`, with the agents and versions read and what the rules miss.

## 3. Boundaries

- [x] 3.1 Verify that the app joins no other topic, that the Instances list shows and requests nothing about agents, and that no permission, dependency or stored file was added. Verify that Linux still offers no Instances page and that all its tests pass. Extend the isolation check so that production contains no invented folder.
- [x] 3.2 Review every committed fixture, screenshot and record for real folders and command lines before opening each pull request. Record how each was written.

## 4. Client checks, fixtures only

- [x] 4.1 Run every check in `README.md` on Apple Silicon and x86-64 Linux, plus the candidate checks. Record revisions and results in `docs/macus.md` as fixture evidence.
- [x] 4.2 Repeat both ten-minute measurements of `add-macus-instance-detail` task 4.2 with 4,096 processes, once with 20 agents and once with all of them agents. Verify the same limits: 500 ms off the UI thread, 16 ms on it, and memory that stops growing. Record the machine and measurements.

## 5. Packaged app and native window, without a real Macus

- [ ] 5.1 Assemble the packaged app from a verified candidate. Start it with a temporary home and an empty state directory. Verify that it opens, shows nothing about agents, stores nothing and contains no sample folder.
- [ ] 5.2 In the native design review on macOS, find an agent, read its folder, move to it in the tree and go back, with VoiceOver and with the keyboard alone. Verify that updates do not interrupt VoiceOver, that a hidden value is never read, and that both themes are readable. Record the OS and revision.

## 6. Isolated Macus, only with the owner's explicit OK

Use a temporary home, an isolated state directory and test instances. Do section 6 of `add-macus-instance-detail` first. Never use the owner's installation, agents or accounts. Install each agent as its documentation says, in a test instance, and start it only as far as it goes without an account. If one needs an account, ask the owner or record it as not checked. Record the agent, version, way of installing, program and script names, and results. Never record a prompt or a whole command line.

- [ ] 6.1 For each of the eight agents, compare its processes with [decision 2](design.md#2-how-an-agent-is-recognized): program, script, short name, launcher and children. Do it for each documented way of installing on Linux and, for agents that run through Node, with two Node versions. Change the rules and cases where they differ, and mark what was not checked.
- [ ] 6.2 Run a Claude Code background session, and Codex and OpenCode with their servers. Record how many rows each session gives, which folder they show and where their commands appear. If a session shows twice, add a rule or record it as a limit.
- [ ] 6.3 Run three agents, two of them in one folder, in a container and in a VM. Compare folder, start time, CPU time, memory and number of processes with `ps`. Start and end each and check that the list follows. Repeat with an agent in a Docker container inside the instance.
- [ ] 6.4 Stop and start the instance, restart the server, and let the Mac sleep for ten minutes with an agent selected. Check the states, the ages and whether the selection holds after sleep.
- [ ] 6.5 Repeat 5.2 in the packaged app with a live agent. Record the hardware, OS, both revisions and redacted results apart from sections 4 and 5.

## Recognition cases

Tasks 1.1 and 1.2 use these cases. All folders and values are invented. The command line is written as in a shell.

Recognized:

| Command line | Agent | Tests |
| --- | --- | --- |
| `claude` | Claude Code | A bare name |
| `/root/.local/share/claude/versions/2.1.358 --resume example` | Claude Code | A program named after its version |
| `node /srv/app/node_modules/.bin/claude` | Claude Code | An older npm install |
| `/opt/node_modules/@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex exec example` | Codex | The native program of the npm package |
| `node /usr/local/bin/codex` | Codex | A launcher, by its command |
| `node /opt/node_modules/@openai/codex/bin/codex.js` | Codex | A launcher, by its package |
| `pi "" "" ""` | pi | A title that replaced the command line |
| `node --max-old-space-size=4096 /usr/local/bin/gemini` | Gemini CLI | An option before the script |
| `node --require /srv/hook.js /usr/local/bin/gemini` | Gemini CLI | An option with a separate value |
| `/usr/local/lib/node_modules/opencode-ai/bin/.opencode` | OpenCode | An older native program |
| `/root/.local/share/uv/tools/aider/bin/python3.12 /root/.local/bin/aider` | Aider | A Python script |
| `python3 -m aider --model example` | Aider | A Python module |
| `amp` | Amp | A bare name |
| `goose session` and `goose` | Goose | Its own words, and none |
| `claude "explain the daemon"` | Claude Code | An excluded word inside a prompt |

Not recognized:

| Command line | Tests |
| --- | --- |
| `vim claude`, `grep codex notes.txt`, `man pi`, `sudo claude` | The name as an argument of another program. `sudo` starts the real one as its child. |
| `node server.js claude` | The name after the script |
| `node -e "require('codex')"`, `python3 -c "import aider"` | No script |
| `python3 /usr/local/bin/gemini load` | Another program: Gemini CLI is no Python script |
| `node /opt/node_modules/@openai/codex/node_modules/example/server.js` | A package inside the agent's package |
| `node /srv/claude/server.js` | The name of a directory |
| `Claude`, `claude-example`, `codexample` | Another spelling or a longer name |
| `npm exec @openai/codex` as one argument | A title that ends like an agent |
| `claude daemon run`, `codex app-server --listen example`, `opencode serve` | Servers |
| `goose postgres example up`, `goose -dir migrations status`, `pi 1000` | Other programs with the same name |
| No command line, with the short name `claude` | The short name is no evidence |
| `claude` in state `Z` | A process that has ended |

Counted once or separately:

| Processes | Shown |
| --- | --- |
| `node /usr/local/bin/codex` with the child `codex` | One: the child |
| `node /usr/local/bin/gemini` with the child `node --max-old-space-size=4096 /usr/local/bin/gemini` | One: the child |
| The same, whose child has started another `node /usr/local/bin/gemini` | Two: the child and the one it started |
| `node /usr/local/bin/codex` without a child yet | One: the launcher |
| `claude` with the child `claude -p example` | Two |
| `claude` with the child `bash` and its child `codex` | Two |

Wrong but accepted, tested so that the limits stay known:

| Command line | Result | Why |
| --- | --- | --- |
| `codex -c key=value app-server` | Codex | The value of an option is taken for the first word. |
| `amp notes.txt` | Amp | The text editor of that name cannot be told apart. |
| `claude "daemon"` | None | A prompt of one excluded word looks like the command. |
| `node --title example /usr/local/bin/gemini` | None | An option with a separate value that the rules do not know. |
