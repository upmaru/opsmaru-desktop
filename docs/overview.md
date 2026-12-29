# Read your local workspace

Macus opens on [its page Now](#now-on-macus) and Omacus on [a Now of its own](#now-on-omacus). On a Mac without Macus, or after a setup that did not finish, it opens on [the first run](#first-run). On macOS, [Settings and the menus](workspace/settings.md) have a guide of their own.

## The window of Macus

The window opens at 1280 × 820, or at the largest size that the screen has room for. The smallest size is 800 × 540.

| Sidebar | What it opens |
| --- | --- |
| Now | [Whether Macus works, and your instances and agents](#now-on-macus) |
| History | [The requests that Macus answered](macus.md) |
| Projects | [One page for each project](#projects), by name. The projects of Docker come last. There is no list before one has arrived. |
| Agents | [The page that connects an agent](#connect-an-agent), for each agent that has access. An agent leaves the list when its access ends. |
| This Mac | [Settings](workspace/settings.md), on This Mac. The state of Macus stands below the name. |

The list scrolls if there are many projects, and This Mac stays at the bottom. A name that is too long ends in an ellipsis. Its page and assistive technology have more of it.

The bar above the page has its title, the way back and what you can do there. It stays in place while the page scrolls. Drag the window by the empty part of it. The frosted sidebar continues behind the window buttons in both appearances. It has a solid tint on Linux and when macOS requests reduced transparency or increased contrast. The page is always opaque.

**Keyboard.** The sidebar is one stop for Tab. Up, Down, Home and End move in it without opening anything, and Enter or Space opens the place. The focus then stays in the sidebar. Tab goes on to the bar and to the page. Escape or Command-[ first clears a selection or a filter. Then it goes from an instance to its project, and from any other page to Now. A solid outline marks what has the focus, after the first key.

If a page goes away, for example because the app lost its access to workloads or another installation was selected, Now opens and says why.

## Now on Macus

The heading says whether Macus works, and the sentence below says what it means or what you can do. The same state stands at the bottom of the sidebar and in Settings.

| Heading | This Mac | Color | Meaning |
| --- | --- | --- | --- |
| Macus is ready | Ready | Green | The service answers. The sentence says how many instances are running. |
| Nothing here yet | Ready | Green | The current list is empty. **Create instance** makes the first one. |
| Looking for Macus | Connecting | Cyan | Nothing is verified yet, or the app looks again after it ended the connection itself. |
| Macus is starting | Starting | Cyan | The service answers and is not ready yet. |
| Macus isn't answering | Not answering | Amber or red | Amber after a lost connection, with the time. The last known instances stay. Red if nothing is known. **Try Again** tries at once. It starts nothing. |
| Macus is stopped | Stopped | Gray | The service reports that it is stopped. |
| Macus has a problem | Failed | Red | The service reports a failure. |
| Macus isn't set up here | Not set up | Gray | There is no service. |
| Macus refused access | No access | Red | Verified facts are cleared. |
| This app can't read this version of Macus | Wrong version | Red | Check the installed versions. |
| Macus needs an update | Update needed | Red | The service is too old for live status. |
| This build can't look for Macus | Not available | Gray | Nothing on this computer has been checked. |

Each state has an icon of its own, so you never need the color. The time uses your time zone and has a date if it was on another day.

Lines below the heading say what else you should know: that Macus should move to an Applications folder, that not everything works during an upgrade, why a page is gone, and the progress or the result of an action or a creation.

**Instances** has every instance of every project, sorted by project and then by name, with its state. A click or Enter opens it. **Agents** has the agents that have access, what they may do and until when. A click or Enter opens [the page that connects an agent](#connect-an-agent) for that agent. The app does not know what an agent is doing or whether it is connected, so the page says nothing about it. **Connect an agent** at the top right opens the same page.

Each list is one stop for Tab, and Up, Down, Home and End move in it. A change of the state is announced once. Changes to rows are not.

### Access to your instances

Macus shows your instances to this app only after you choose **Connect to workloads** on Now or in Settings. Now explains before that what connecting does and how to undo it. See [what connecting does](macus.md#connect-to-workloads). It needs the packaged app.

| Now says | Meaning |
| --- | --- |
| Not connected to workloads | Macus does not trust this app with instances. |
| Connecting to workloads | Macus has been asked to trust this app. The button is disabled. |
| Could not connect to workloads | The attempt failed. Now gives the reason and a next step. |
| Access to workloads was removed | Macus trusted this app before and no longer does. The rows are cleared. |

## Now on Omacus

**Now** says whether Omacus works on this computer. It is the only page there. The sidebar shows the Upmaru mark and the name, and the header above the page has the System, Light and Dark choice. The heading gives the situation, and the sentence below says what it means or what you can do.

| Heading | This computer | Color | Meaning |
| --- | --- | --- | --- |
| Omacus is ready | Ready | Green | The service recently reached ExOS. |
| Omacus is starting | Starting | Cyan | The service runs and has not finished checking ExOS. |
| Omacus can't reach ExOS | Failed | Red | The service runs and answers, but cannot serve requests. |
| Connecting to Omacus | Connecting | Cyan | Nothing has been verified yet. |
| Checking Omacus again | Connecting | Cyan | The app closed the connection itself, for example while the window was hidden. |
| Omacus isn't answering | Not answering | Amber | A verified connection was lost at the time shown. |
| Omacus isn't running | Offline | Red | Nothing is listening. |
| Omacus isn't responding | Offline | Red | Something is listening but did not answer in time. |
| Omacus isn't set up | Not set up | Gray | This computer has no Omacus service. |
| No access to Omacus | No access | Red | The service belongs to another account. |
| Omacus can't be verified | Not verified | Red | Another program may be answering in its place. |
| Omacus and this app don't match | Incompatible | Red | They use different versions of the connection. |
| Omacus sent an unreadable reply | Incompatible | Red | Nothing from the reply is shown. |
| This build can't connect to Omacus | Not checked | Gray | Nothing on this computer has been checked. |

**ExOS host** shows the full ID that a verified service reported. When the connection is lost, the host and the last status stay under **Last known** until the service answers again. In every other case neither is shown. The time of loss uses your time zone and has a date if it was on another day.

Now shows nothing else, because the service reports nothing else. **Ready does not mean that agents can work.** Now does not know about agents, instances, waiting requests or permissions, or why the service cannot reach ExOS. A service that is set up without a host looks the same as one that is not running.

There is no button. The app looks again by itself after 1 to 30 seconds, and when the service starts. It cannot start the service or set it up.

Below 640 px the sidebar folds to icons. Point at one to read its name. An outline marks the open page there. The app asks for at least 800 × 540, but a tiling window manager can make it smaller. Now remains usable down to 480 × 320.

Focus starts on Now. Tab moves to the appearance choice. Page Up, Page Down, Home and End scroll. A change of situation is announced once.

## First run

The first run takes the whole window. It is there when no Macus has published its address in the default folder `~/.tama/incus-mac`, and when the last setup is under way, failed or was interrupted, even if Macus can be reached. The app decides this from two files and runs nothing. With another folder selected there is no first run.

1. **Welcome** has one button, **Set up this Mac**. It looks at this Mac and changes nothing. A copy of the app outside Applications has a request to move it instead of the button.
2. **Set up Macus** shows the size of the download, the processors, memory and disk of the virtual machine, the folder, and the eight steps. Steps without work say **Already done**.
3. **Set Up** looks once more. If anything is different from what you saw, the page shows it and starts nothing. Otherwise setup starts.
4. While setup runs, the heading names the step. Below it are what the step does, a bar for the whole setup, five marks and about how long it still takes. The download also has its size and speed. **Show all steps** lists the eight steps with their times. You can quit the app: setup goes on, and the page is there when you open the app again.
5. **Macus is running** ends it. **Continue** goes on.
6. **Let the app in** lets the app show your instances, create one, and start and stop them when you confirm. **Connect to workloads** does the same as on [Now](#access-to-your-instances), with the same explanations if it fails. **Continue** works as soon as Macus has sent the instances. An app that is already connected can go on at once. **Not Now** opens Now, and you can connect there later.
7. **It’s yours. Let someone in.** offers to [connect an agent](#connect-an-agent). **Open Macus** ends the first run, with or without one.

The time left and the weight of each step are guesses until they are measured on real hardware. The bar never moves back.

| The check finds | The page says |
| --- | --- |
| Macus from Homebrew or another copy | It is already set up. The app changes nothing, and **Continue** goes on to **Let the app in**. |
| Services of a copy that is gone | Where it was, and the command that removes them |
| A Mac or folder that cannot be used | The reason from Macus |
| A helper that does not know the request | Download Macus again |
| No clear answer | The check did not finish |

The last four have **Check Again**. If Macus can be reached, they also have **Continue**.

After a failure, the page names the step, gives the message from Macus and says what was kept. **Try Again** looks at this Mac again and starts setup. It never happens without a press. An unfinished download starts from the beginning. **Copy Diagnostics** puts the status of Macus and the end of its setup log on the clipboard, without your home folder and without values that look like secrets. Read it before you share it. If setup starts and reports nothing, the app says so and offers **Check Again**, because it may still be running. The page goes away by itself when the app is connected to workloads and Macus is ready.

Tab reaches every button, and Page Up, Page Down, Home and End scroll. When a page opens, the focus is on its title, so a second Enter starts nothing. On Welcome it is on **Set up this Mac**. See [how these pages are laid out](workspace/setup.md).

## Connect an agent

An agent on this Mac, such as Claude Code, can use your containers and virtual machines through Macus. The page is the last step of the first run. **Connect an Agent…** in the Help menu, **Connect an agent** on Now and an agent in the sidebar open it again. Then it stands beside the sidebar, and **Done** or Escape returns to the page you came from. A shell in the Terminal tab stays open meanwhile, and its output goes on. What you type on this page never reaches it.

1. Choose **Claude Code**, **Codex** or **Other MCP client**.
2. Leave **Allow changes** off if the agent should only look. That includes the settings of your instances, with any password stored there. With the switch on, the agent can create, change and stop your containers and virtual machines and run commands in them, and Macus does not ask you before each step.
3. Press **Copy**. If the agent has no access, Macus gives it the access that you chose. Then the command is on the clipboard.
4. Paste the command in a terminal, start the agent and ask it: List my Macus instances.

The command names a file on this Mac that holds the agent's token. The token itself is never on the clipboard, on the screen or in a log. The app changes no settings of an agent and never starts one, so it cannot tell whether an agent has connected.

| The page says | Meaning |
| --- | --- |
| No access yet | **Copy** gives access and copies the command. |
| Can only look, Can make changes | What Macus reports for the agent's token, and until when. **Copy** copies the command and changes nothing. |
| An earlier token still works | Macus could not end the token before this one. **Try Again** replaces both. |
| Cannot connect | The agent's file has no token that works, but another token does. **Copy** gives a new token and ends the other one. **Remove Access** only ends it. |
| Access has ended | The token has expired or was revoked. **Copy** gives access again, look only unless you turn the switch on. |
| Access not known | Macus did not answer or is too old. The page shows neither access nor command until **Try Again** succeeds. |

**Allow changes** and **Remove Access** apply to one agent. A change gives that agent a new token, and the switch moves after Macus has reported it. The agent needs no new setup. After **Remove Access** the agent's requests fail, and **Copy** gives access again. All clients that use the command under **Other MCP client** share one access.

The app asks Macus when you open the page or press something on it. It also reads once after each start which agents have access, when Macus is ready, the window is visible and the first run is over. That changes nothing, [Settings](workspace/settings.md) shows it, and the app does not repeat it, also after a failure. If you leave while a change is under way, it still finishes, and the page shows the result the next time you open it.

**Keep the app where it is.** The command names the `macus` command inside the app, so the page gives none until the app is in an Applications folder. If you move the app later, run the new command. The app does not install `macus` as a command line tool.

The page names the oldest versions of Claude Code and Codex that should connect. They come from the documentation of Macus. Neither was tried with this app.

Tab reaches the tabs, the switch and the buttons, and arrows change the tab. The page scrolls to what has the focus. The result of each press is announced.

## Projects

The page of a project lists its containers and virtual machines, sorted by name. `default` is always there once a list has arrived. A project without instances leaves the sidebar, but its page stays open until you leave it. Docker manages the projects of its containers, and their pages say so. The list was [checked against an isolated Macus](macus.md#hardware-check), but not with VoiceOver. [An open instance](#one-instance) was checked with synthetic data only. Omacus has no projects.

| Column | What it shows |
| --- | --- |
| Name | The instance's name. Two projects can use the same one. |
| Project | The Incus project that holds the instance. |
| Type | Container or Virtual machine. Any other type appears as received. |
| Status | The status as received, such as Running or Stopped. |
| Image | The image description. |

A dash marks a missing value. Control and invisible characters are left out. The app shows at most 10,000 instances of all projects together and says when there are more. In a narrow window, scroll horizontally for later columns.

If the list is not current, a line above it says **Last known list** and why. That is so when Incus is closed to clients, for example during an upgrade, when Macus cannot read the instances, when the live list or the connection is interrupted, or when Macus sends a list this app cannot read or one that is too large. The last known rows stay, with the selection. Only a complete new list makes it current again.

Opening the page keeps the focus in the sidebar. Tab to the instances or click one to use them. The arrow keys select an instance, and its details open at the right. The selection follows the instance when others around it change. If the instance is removed, the details say so. Escape closes the details and stays on the page. Hiding the window clears the list and what the details have read, and the selection comes back with the window.

The details show the type, image, address, CPU use, memory and [coding agents](#coding-agents) of the instance. Below are **Open terminal**, **Open** and the actions that fit now, or the reason why there is none. **While the details show, Macus runs its small script inside the running instance**, as it does for [an open instance](#one-instance). It starts when the selection has rested for a moment, so moving through the list with an arrow key asks for nothing.

The list itself changes nothing. Select an instance to [start, stop or restart it](#start-stop-and-restart), or [create one](#create-an-instance). Use the `incus` command for other changes. Now and the page of the project show the progress and result of an action after you leave the instance.

### Create an instance

**Create instance** stands above the list of `default`, and on Now if there are no instances yet. It opens a form in place of the list. The form is the question: it shows everything that will happen, and only **Create and start** sends it.

| Line | What it says |
| --- | --- |
| Name | A free name is filled in and follows the image until you type. Allowed are 1 to 63 lowercase letters, digits and hyphens, starting with a letter and not ending with a hyphen. |
| Kind | **Container** starts in seconds and shares the Linux system of Macus. **Virtual machine** has its own, starts more slowly and uses more memory. It is disabled on a Mac that cannot run one inside Macus. |
| Image | Debian 13, Ubuntu 26.04 LTS or Alpine 3.25. Alpine is offered as a container only. |
| Size | 5 GiB of disk for a container. 10 GiB, 2 CPUs and 1 GiB of memory for a virtual machine. |
| Space | How much is free in Macus. It must be at least the disk of the new instance. The image needs space as well, and the app does not know how much. |
| Profile | The names of other devices and settings that your default profile adds, without their values. Shown only if there are any. |
| Source | The server that the image comes from |
| Project | Always `default` |

- **Limits of your default profile come first.** If it sets `limits.cpu` or `limits.memory`, the new instance gets that value, and the form shows it.
- **If your default profile changes while the form is open**, nothing is sent and the form asks for another click. This can be a value that the form does not show, such as the folder of a disk, and then it looks the same as before. `incus profile show default` shows everything.
- **A disk can grow later.** Use `incus config device set NAME root size=20GiB`. `root` is the name of the disk in most default profiles. If yours has another one, use that. A smaller disk is not always possible.
- **Enter in the form sends nothing**, and the button has no shortcut. **Cancel**, the way back in the bar, Escape, Command-[ and opening another page leave the form and forget it.
- The button is disabled with the reason while the list is not current, while another instance is being created, if there is too little space or if the profile has no root disk. If the app could not read all this, choose **Check again**.

**Where images come from.** They come from [images.linuxcontainers.org](https://images.linuxcontainers.org/), the public image server for Incus and LXC. The server and the three images are part of the app, and nothing can change them. Your click approves one download for one instance. It approves nothing for agents or other clients. Macus fetches the image, and the app never connects to the server. Incus reads the list of images over HTTPS and accepts an image only if its checksum matches that list. It may fetch the files over plain HTTP, so others on the network can see which image it is, but cannot change it. **Whoever runs the server decides what is in the images.** The same choice can give a newer build next week.

After the click the list comes back, with one line above it. The line shows the download with its percentage if Incus reports one, and then the creation. A download can take long, and the app follows it until the end. You can leave the page, hide the window and use other instances meanwhile. **Quitting does not stop Macus**, and there is no way to cancel here. The new instance offers no action and no shell until Incus is done.

| Result | Meaning |
| --- | --- |
| Was created and started | **Open** goes to its page. A virtual machine may still be booting. |
| Was created but did not start | It is there. **Start** is on its page. |
| Was not created | There is no such instance, or another client made one with this name. The page shows the message from Incus. **Back to the form** has the same entries. |
| Failed | Incus could not do it, and the app could not see whether the instance exists. The list shows it. |
| Exists | The answer was lost, but the instance carries the mark of this request. |
| Macus does not show it | The answer was lost and there is no such instance. The request may still arrive. If you try again, keep the name: Incus never makes two instances with one name. |
| It is not known | The app could not read what became of the request. Look at the list once it is current. |

**The app never sends a request again by itself.** If it says that nothing was sent or that Macus refused, the form is still there for another click.

**To delete an instance** use `incus delete NAME`. The app cannot do it. A failed creation leaves no instance behind, except one that did not start.

See [how it works and what the access history shows](macus.md#create-an-instance). This was checked with synthetic data only.

### One instance

Select an instance and choose **Open**, press Enter or double-click it. The view shows what runs inside that instance. The way back in the bar, Escape, Command-[ or the project in the sidebar returns to the project with the same instance selected.

**While the view is open, or the details of a selected instance show, Macus runs a small script inside the running instance every 2 seconds to read it.** The view says so. Opening another page, closing the details, or hiding or closing the window ends that. Going back to the project shows the details again, which read the instance until you press Escape there. Reading changes nothing in the instance. The view has two tabs in its title bar: **Details**, which it opens on and which changes no process, and [**Terminal**](#terminal).

| Part | What it shows |
| --- | --- |
| Title bar | Name, project and status from the list. In a small window the status is below the name. |
| Summary | Type and image from the list. Start time, CPU use, memory and addresses from inside the instance. The first reading after a start has no CPU use. At most eight addresses are listed, with the number of the others. |
| Agents | The coding agents among the processes. See [below](#coding-agents). |
| Processes | Name, PID, CPU time, memory and start time. Each process is below its parent, in PID order, and always visible. There is no filter, sorting or collapsing. Indents stop after eight levels. Macus lists at most 4,096 processes, and the view says how many there are. |
| Selected process | State, parent, working directory and command line. No other process shows its command line, and only a coding agent also shows its directory. Macus sends at most 4 KiB of a command line, and a note appears when the end may be missing. |

Times are in UTC. A dash marks a missing value.

**Passwords and tokens.** Values that look like secrets are hidden in the command line and the working directory. This cannot find all of them, and a note in the view says so. **Show hidden values** appears when something is hidden, and shows both for the selected process only. Until they are hidden again, the note says that hidden values are showing. They are hidden again when you select another process, when the process changes its command line, when it ends, and when you leave the view or hide the window. Screen readers get "hidden value" instead of a value until then. See [what is hidden and what is missed](../openspec/changes/add-macus-instance-detail/tasks.md#redaction-cases).

| State | Color | Icon | Processes |
| --- | --- | --- | --- |
| Waiting for the first reading | Cyan | Information | None yet. |
| Live | None | None | Current, and the number of processes says so. They change when Macus sends a new reading. |
| Last known processes | Amber | Clock with an alert | From the last reading, with the reason and the time since when they are not current. |
| No current reading | Amber | Clock with an alert | None, with the reason. |
| The instance is not running | Gray | Information | Cleared. The view continues by itself when the instance starts. |
| Macus cannot read the processes | Red | Cross in a circle | Cleared. The image has no `sh`. |
| This instance cannot be watched | Red | Cross in a circle | None. The live channel does not accept the name. |
| This instance no longer exists | Red | Cross in a circle | Cleared. The view stays until you go back, and does not follow a new instance with the same name. |

If the list is not current, the status is marked as last known. A reading does not become old by its age, because Macus sends nothing while nothing changes.

**A replaced instance can go unnoticed.** Macus identifies an instance only by project and name. If another client deletes it and creates one with the same name while the connection is down or the window is hidden, the view continues with the new one. The same can happen while connected if Macus does not report the removal. The next reading then replaces everything shown.

Opening moves the focus to the way back in the bar and announces the name, project and state. Later only changes of state are announced, not readings or agents that start or end. Tab moves to the agents if there are any, then to the processes, then to **Show hidden values** and the command line, which scrolls with the arrow and page keys. If you lose access to workloads or select another installation, the view closes and Now explains why.

#### Coding agents

The view looks for Claude Code, Codex, pi, Gemini CLI, OpenCode, Aider, Amp and Goose, and lists them above the processes. **It finds them by program name. A listed agent's process exists. The app cannot tell whether it is working or waiting.** Finding them asks Macus for nothing more, and the lists of instances show nothing about them.

| Column | What it shows |
| --- | --- |
| Folder | The working directory, usually where the agent was started. It is a path in the instance, not on the Mac. A long one loses its start. Values that look like secrets are always hidden here, also while the details show them. |
| Age | Time since the process started, by the clock of the Mac. It stops when the reading is no longer current. A dash means that the start is not known or is more than a minute in the future. |
| CPU time, Memory | Of the agent's own process, without those it started. |
| Processes below | All listed processes that it started, directly or not. |

Four agents are in view, and the table scrolls to the others. Both tables share one selection. Selecting an agent selects its process and scrolls the process tree to it, with the processes it started below. Double-click or press Enter to go there. Every process stays in the tree, also when it is an agent.

**No known agents** means that none of these eight was found in a current reading. It does not mean that nothing works in the instance. After the connection is lost, the agents stay as **Last known agents**, and without any the section goes away. If Macus does not list all processes, the section says that only those listed were checked.

What it misses or gets wrong:

- An agent that is not one of the eight, has another name, or runs inside an editor or another program.
- Work in a shared background server, such as `codex app-server` or `opencode serve`. The server is only in the process tree, because its folder can be the wrong one.
- Another program with the same name, such as the text editor `amp`. It is listed as the agent.
- A short command such as `claude update` is listed while it runs.

The rules follow packages, source code and documentation, and were not checked on real processes. See [the versions and rules](macus.md#coding-agents).

#### Start, stop and restart

The buttons are in the details of a selected instance and in the title bar of an open one. Each opens a question that names the instance, its project, type and creation time, and says what will happen. Nothing is sent before you confirm there. **Cancel** has focus first, and Escape cancels.

| Status or place | What is offered |
| --- | --- |
| Running or Ready | **Restart** and **Stop** |
| Stopped | **Start** |
| Frozen, Error, a status that is changing or an unknown one | No button, with the reason |
| An instance that Docker manages | No button. Use the `docker` command. |
| The list is not current, or another action is under way | The buttons are disabled, with the reason, and so is force |

- **Stop and restart are clean.** The instance has 60 seconds to shut down. If it does not, the page offers **Force stop** or **Force restart**, with a question of its own. Force ends the instance as if the power was cut. The app never forces by itself.
- **A temporary instance can only be started.** Incus deletes it when it stops, so the app does not stop or restart it.
- **The question belongs to one instance.** If that instance is removed, replaced or changed while the question is open, or the list is no longer current, you can only close it.
- **One action runs at a time.** You can leave the page, and Now and the page of the project then show the progress and the result. Quitting the app does not stop an action that Macus has accepted.

| Result | Meaning |
| --- | --- |
| Was started, stopped or restarted | Incus finished it. A virtual machine may still be booting. |
| Was not started, stopped or restarted | Nothing was sent. The page gives the reason. |
| Macus refused | Nothing changed. |
| Did not shut down in 60 seconds | Incus gave up waiting. The instance may still stop later, and after a restart it may then not start again. |
| Incus could not do it | Incus tried and failed. The page shows its message. |
| Unknown | The answer was lost. The app does not send the request again. Look at the status, or at **Started** after a restart. |

After you select another installation, the last result shows on Now and on the page of the project only and says that it was in the installation selected before.

See [how it works and what the access history shows](macus.md#start-stop-and-restart). This was checked with synthetic data only.

#### Terminal

**Terminal** opens a shell in the instance, on the Mac only. **What you do in it can change or break the instance, like a shell opened with the `incus` command.** Macus records that a shell was opened, not what you type.

1. Choose **Terminal** beside **Details**. With the keyboard, Tab to the tabs, then use the arrow keys and Enter.
2. Leave **User** at `root` or type another user of the instance. Every image without `su` has only root.
3. Choose **Open shell**. The user's own login shell starts, and focus moves into it.

Nothing else opens a shell, and one is open at a time. **Open shell** is disabled while the instance is not running, is paused or the list is not current. The tab says why.

| Key in the terminal | Does |
| --- | --- |
| Tab, Escape, arrows, Page Up, Page Down, Home, End and Control with a letter | Go to the shell. Control-C stops a program as usual. |
| Control-Tab, Control-Shift-Tab | Leave the terminal, forward and back |
| Command-C, Command-V, Command-A | Copy the selection, paste, select all |
| Command-K | Clears the lines above the screen |
| Command-[ | Goes back to the project, after a question if you have used the shell |

No other key with Command is sent. The wheel scrolls through the last 5,000 lines. A paste of several lines asks first and shows the first ones, unless the shell takes a paste as one block. Characters that cannot be seen or change the order of text show there as `�`. The mark that gives an emoji its color is left alone. Programs in the shell cannot use the clipboard, open links or make a sound. A bell marks the line above the terminal for a moment.

| You | The shell |
| --- | --- |
| Change to **Details** or choose **Connect an Agent…** | Continues |
| Close the window with Macus in the menu bar | Continues. The menu says **Shell open in 1 instance**. |
| Go back or open another page | Ends |
| Choose **Quit Macus**, or close the window without the menu | Ends |
| Quit from the Dock, log out or shut down | Ends without a question |

Where a shell ends, the app first asks if you have typed or pasted into it, also when you quit from the page that connects an agent. **Keep shell** has focus, and Escape keeps it too. **Programs running in a shell end with it.** It cannot be opened again. Use `tmux` in the instance for work that must go on.

| State | Meaning |
| --- | --- |
| No shell open | Ready. **Open shell** opens one. |
| No shell can open now | The reason is below it. |
| Opening a shell | Macus has been asked, once. |
| Shell open | The user is beside it. |
| The instance is paused | The shell is still there. What you type meanwhile is not kept. |
| The shell did not open | Macus is busy or did not confirm it, the image has no `sh` or no `su`, or the agent of a virtual machine does not answer |
| Shell ended | It ended by itself, the instance stopped or no longer exists, Macus reached its time limit or ended the connection, or the connection was lost. The last output stays, dimmed, and can be copied. |

Each state is announced once. What the terminal shows is never announced, logged or saved, and it is gone when you go back or open another shell. A screen reader can read the visible lines in the terminal.

**Macus ends every shell after a time limit**, also a busy one. See [how a shell works](macus.md#shell-connection). This was checked with invented shells only.

## Compare synthetic screens

Run the [interactive offline review](../README.md#offline-design-review) for the sample controls. To render just the shared workspace with a sample marker, run the following from the repository root with a fresh output directory.

```sh
cargo run --locked -p design-review --example overview -- target/overview
```

The example uses GPUI's headless renderer and the bundled icons and fonts. It writes 216 PNGs of the pages at 1280 × 820, 960 × 640 and 800 × 540 in Light and Dark. 126 of them show Now in each of the review's 19 scenarios, while it connects and with long names. Healthy, Interrupted, Upgrading, Closed, Empty, Many and the long names also show a project and History, and Many shows the project with the longest name. Another 150 show an instance: its details beside the tiles and beside the list, each state, a selected process with hidden and shown values, coding agents with one selected in both tables, a virtual machine, and long names. Another 78 show the details in each state, with a confirmation, and with the progress and results of an action. The last 150 show the Terminal tab: each state of an invented shell, the question before pasting several lines, the one before a shell ends, and the same one over the page that connects an agent. File names give the scenario, page, logical width and appearance. Pixel dimensions depend on the renderer scale. Compare the same scenario and size across appearances.

The frames use the solid sidebar fallback and exclude native window controls. Check blur, window dragging, screen readers and installed product behavior separately.

It writes 168 PNGs of the actions: each status and reason, question, result and force, and the line on the page of the project. Another 276 show how an instance is created: the button, the form with each reason, each step and each result.

It also writes 134 PNGs of Omacus: every situation at those three sizes and at 480 × 320, a loss on another day and a host ID of 128 characters. The time of loss is in your time zone. Another 142 show the first run in 23 situations, and two of them with all steps at 800 × 540. The last 180 show Connect in 8 situations, the page that connects an agent in 21, and the end of that page in three of them at 800 × 540. Add `Omacus`, `Instance`, `Panel`, `Action`, `Create`, `Shell`, `Setup`, `Agents` or the name of a Macus scenario after the directory to render only that part.

## Comparison at `88c66c8`

This compared the page Overview, which Macus had before [its present window](#the-window-of-macus).

The [native checks](https://github.com/upmaru/opsmaru-desktop/actions/runs/50366811054) cover locked workspace builds and tests, formatting, Clippy and isolation on Apple Silicon macOS and x86-64 Linux. The local macOS run passed 68 tests. The following comparison used GPUI's Metal renderer and the [reference layout](../openspec/changes/align-workspace-overview/design.md).

- Rendered Healthy, Interrupted, Missing and Denied at 960 × 640 and 800 × 540 in both appearances. All 16 frames reproduced byte for byte in a second render. Each retained the sample label, local context, selected row and footer. The initial footer divider stopped short and the ready explanation repeated the badge. The final frames use the full footer width and a single short summary.
- At standard width the readings, Workspace facts and two Inspect cards follow the reference without overlap. At compact width the cards stack below the facts and need vertical scrolling. The interrupted explanation wraps. The last known target and health remain labeled, while Missing and Denied show no target. The header can shorten a long target. Layout and accessibility tests retain its full value in Workspace, including after a resize or appearance change.
- GPUI interaction tests reached the last action by keyboard, scrolled focus into view, activated both destinations, recovered focus after loss of history and kept history inactive on Overview. Palette tests passed the 4.5:1 text and 3:1 focus and indicator thresholds. Chrome tests preserved native control space, continuous sidebar tint and opaque content. Binary checks kept the sample controls in the offline reviewer.
- These are synthetic layout, accessibility tree and palette checks. They do not qualify native compositor blur, screen reader speech, a live runtime, installed hardware or distribution.
