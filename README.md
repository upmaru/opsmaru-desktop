# Opsmaru Desktop

The shared Rust and [GPUI Kit](https://gpui-kit.com/) application for [Macus](https://github.com/upmaru/macus) and [Omacus](https://github.com/upmaru/omacus). Both products run locally without an Opsmaru account.

**Development build.** The local workspace and offline design review are available from source. The [Macus adapter](docs/macus.md) observes, and it can create, start, stop or restart an instance when you confirm. That part has been checked with synthetic data only. On a Mac without Macus, the app starts with [the first run](docs/overview.md#first-run), which can set it up, connect the app to workloads and [connect an agent](docs/overview.md#connect-an-agent) such as Claude Code. No real setup has been run from the app yet, and no agent has been connected with it. On Linux the app reads the target and health from the [Omacus owner socket](docs/omacus.md), which has not been checked against an installed service yet. Installable bundles are pending.

Start with the [first proposal](openspec/changes/add-shared-desktop/proposal.md), [design](openspec/changes/add-shared-desktop/design.md) and [verification tasks](openspec/changes/add-shared-desktop/tasks.md). The initial scope is read-only local status on both products and owner-authorized access history on Macus.

## What ships where

| Project | Responsibility |
| --- | --- |
| Opsmaru Desktop | Workspace, application state, platform adapters, client tests and versioned executable archives with resources |
| Macus | Apple Silicon runtime and gateway, app assembly, signing, notarization, DMG, Homebrew and updates |
| Omacus | Linux gateway, CLI, systemd units, Arch packages and optional Omarchy shell integration |

Users install their platform's product. Closing the desktop leaves the local service and its work running. Future access to an Opsmaru organization requires a separate managed session. Signing in never registers the local machine.

[Build and verify a desktop candidate](docs/candidates.md) before handing it to a product packager. Both Linux candidates, x86-64 and ARM64, read the Omacus owner socket, protocol version 1.

## Run the workspace

Use Rust 1.100.0 through rustup. The workspace pins GPUI Kit 1.0.0 on the standard backend and includes the lockfile. Use Apple Silicon macOS with Xcode and its command line tools, or x86-64 or ARM64 Linux with a native Wayland session. See [native CI](.github/workflows/desktop.yml) for Ubuntu build packages. The launch commands below use the repository toolchain. Unset any shell-wide `RUSTUP_TOOLCHAIN` override first.

```sh
cargo run --locked -p opsmaru-desktop
```

The production entry point opens Macus on macOS and Omacus on Linux. On macOS the client reads the selected local publication. See [selection, menu and access history](docs/macus.md). On Linux it reads the local Omacus service and says **Omacus isn't set up** if there is none. See [the checks and states](docs/omacus.md). The [workspace guide](docs/overview.md) explains [Now on Omacus](docs/overview.md#now-on-omacus), the window of Macus, its pages and synthetic screen comparisons. On macOS choose **Quit Macus** in the status menu or the app's menu, or press Command-Q, to quit. Without a menu, closing the window quits.

### Appearance

Both executables start in **System**, which follows the window's light or dark appearance, with a light fallback if unknown. On macOS the choice is in [Settings](docs/workspace/settings.md), under **General**, and holds for both windows. On Linux it is at the top right of the window. Choose **Light** or **Dark** to override it until you quit. Hiding and showing the window keeps the override. Choosing **System** picks up the current appearance immediately. Tab to the choice and press Enter or Space, or click it. A checkmark indicates the active one.

On macOS the frosted sidebar continues behind the native window buttons in both Light and Dark. Only the sidebar shows the blurred backdrop. Launch with Reduce Transparency or Increase Contrast enabled for a solid sidebar. Drag the empty part of the bar above the page to move the window. The window of Macus opens at 1280 × 820 or as large as the screen allows, and that of Omacus at 960 × 640. Double-clicking it follows the system title bar preference. Linux uses a solid sidebar and keeps its platform window decorations.

The workspace uses the built-in palettes and bundled icons offline. Appearance changes keep the open page and its observation bindings. No preference file, product state write or shell plugin is required.

Use **Tab** to move the focus and **Enter** or **Space** to use what has it. In the sidebar, Up and Down move without opening a page. In History, Up and Down select a request, and Escape closes its details, then clears the filter, then goes to Now. On the page of a project, arrows select an instance, Enter opens it, and Escape closes its details, then goes to Now. In an open instance, Escape or Command-[ goes back to its project. In its tables of agents and processes, the first Escape clears the selection. Enter on an agent moves to its process. The buttons that start, stop or restart it come before the tables, and none has a shortcut. See [all keys of these pages](docs/workspace/projects.md#keys). In the form that [creates an instance](docs/overview.md#create-an-instance), arrows choose, Enter in a field sends nothing and Escape leaves.

### Offline design review

```sh
cargo run --locked -p design-review
```

Look for **SAMPLE DATA** in the toolbar. Open **Gallery** to compare buttons, status tags, an empty result and a connection diagnostic. Hover over **Pin sample**, hold and release it, then try keyboard activation. Switch appearance with the sample pinned and check that the selection stays visible. **Unavailable** demonstrates a disabled action. Below them are the parts that the pages of Macus share: title bars, every state of Macus, notices, panels and icons. To write pictures of these parts to a folder, run `cargo run -p design-review --example parts_frames -- <folder>`.

Compare the same workspace in both appearances without a running service.

1. Return to **Status**. In **Healthy**, switch between **Light** and **Dark**. Check that **SAMPLE DATA** remains visible.
2. Choose **Next scenario** twice to pass through **Starting** to **Interrupted**. Compare both appearances again. The instances are last known since the time of the loss. **Recovered** restores current status after a new authenticated sample.
3. Continue through **Missing**, **Offline**, **Unavailable**, **Incompatible** and **Denied**. None shows an instance. In **Upgrading**, check that the service is ready while instance access is closed.
4. Continue from **Unenrolled** to **Closed**. Each step shows another state of the list. **Connect to workloads** moves to **Enrolling** and contacts nothing. **Many** has sixty projects, some with long names. The step after it returns to **Healthy**. See [the states of Now](docs/overview.md#now-on-macus).
5. Return to **Healthy**, open the project **default**, select a row and choose **Open**. **Next scenario** now goes through the states of the open instance, starting with **Live** and **ManyProcesses**. In **Live**, select `sample-backup` and try **Show hidden values**. In **Agents**, select an agent and press Enter to go to its process. **LastAgents** shows them after the reading is lost. The processes, folders and secrets are invented, and ages count to a fixed time. The way back in the bar returns to the list and its own scenario. See [an open instance](docs/overview.md#one-instance).
6. In **Live**, choose **Stop** or **Restart**, then **Cancel** or confirm. Nothing is contacted. The action stays under way until **Next scenario** ends it. Each confirmed action ends in another way: done, out of time with an offer to force, failed, unknown, refused and not sent. `sample-build` starts from saved memory, `sample-desktop` in **sample-project** is temporary and the instance with the long name cannot be checked. The last four scenarios of an open instance have statuses that offer no action. See [start, stop and restart](docs/overview.md#start-stop-and-restart).
7. Go back to **default** in **Healthy** and choose **Create instance**. **Next scenario** goes through what the form can show: ready, checking, not read, limits and additions of the profile, no virtual machines, too little space and no root disk. Choose **Create and start** in the first one. Now **Next scenario** goes from step to step, and each creation ends in another way. Nothing is downloaded or created. See [create an instance](docs/overview.md#create-an-instance).

Open **Omacus** in the toolbar for [Now](docs/overview.md#now-on-omacus), the only page of Omacus. **Next scenario** goes through every situation, from **Ready** to **NotChecked**, and ends with a long host ID. The hosts are invented and nothing on this computer is read. Make the window narrower than 640 px to fold the sidebar, if your window manager allows it. **Status** returns to Macus and its own scenario.

Open **Setup** in the toolbar for [the first run](docs/overview.md#first-run). **Next scenario** goes through 60 situations. There are 23 setup screens from **SetupWelcome** to **SetupReady**, 8 Connect screens and 29 Ready screens through **ReadyTerminal**. The last eight [show project access](docs/workspace/setup.md#ready-with-projects-in-the-review-app). The buttons work, but nothing is checked, downloaded or started, and no agent gets access. **Copy** puts an invented command on the clipboard. Some situations start on Welcome: choose **Set up this Mac**, then **Set Up** if there is one.

From **Status** in **Healthy**, open **History** for 50,000 synthetic requests in the shared table. Select a row, scroll down and type `sample` in the filter. Switch appearances and check that the selection, filter and visible rows stay in place. Try `POST` for 5,000 matches. **Next scenario** advances through catch-up, saved and live history. **Missing** simulates an unsafe history source and clears the table. See the [source labels and keyboard controls](docs/macus.md).

Open **Terminal** in the toolbar for an invented shell in the Terminal tab of an instance. **Next scenario** goes through 22 states: ready, opening, open, paused, unavailable, behind, a user name that is not valid and each way a shell can end. **Open shell** shows an open one with the focus in it. Nothing runs behind it, so what you type goes nowhere. Try selecting text, Command-C, scrolling and a paste of several lines, which asks first. Control-Tab leaves the terminal. After typing, use the way back in the bar to see the question before a shell ends. See [the Terminal tab](docs/overview.md#terminal).

Open **Settings** in the toolbar for the tabs of [Settings](docs/workspace/settings.md), and **Next scenario** for 14 of their states with invented facts.

Open **Requests** in the toolbar for the [card with a request of an agent](docs/workspace/requests.md), in every state. **Projects** has the [pages of projects and the cards that change them](docs/workspace/projects.md#cards-that-change-a-project). **Actions**, **Waiting** and **Menu bar** are for the pages that come with it. Each has one scene so far: the app as it is today.

Open **Artwork** in the toolbar for the pictures of the ring, of setup and of instance tiles. Only setup uses its pictures so far. **Next scenario** goes through 16 of them with invented instances and agents. See [how a page uses them](docs/pictures.md).

Select a node in **Graph** to inspect it. In **Logs**, filter 50,000 generated requests with **Errors only**. These are synthetic examples, including on a host with Macus installed. No account, endpoint, token or state directory is needed. Never package this executable with a product.

Both executables use the same views and observation model. Keep all fixture producers in `design-review`. Future service and credential readers belong in separate adapter crates reachable only from the production entry point. The observation schema version is internal to this workspace. It makes no assumption about a product wire version.

### Verify a clean native build

From a fresh checkout on each platform, run

```sh
rustup show active-toolchain
cargo fmt --all --check
python3 scripts/ghostty-vt.py fetch
python3 scripts/ghostty-vt.py build
cargo build --locked --workspace
python3 scripts/check-isolation.py
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

The two `ghostty-vt.py` commands build [the next terminal engine](crates/ghostty-vt/README.md) from checked files. They are needed once, and again when that script changes. The app itself does not use the engine yet and builds without it.

The isolation check audits the GPUI Kit features of each binary, workspace dependencies and markers in both debug executables. A separate test rasterizes the bundled checkmark offline. It does not sandbox the process. Tests inject observations and inspect the headless GPUI accessibility tree. Live connections, VoiceOver and Orca use, packaging and platform performance need separate verification.

See the [design verification results](docs/design-verification.md) for native builds, Orca observations, performance comparisons and the remaining VoiceOver check.

## Review a proposal

Browse [active changes](openspec/changes) or [open pull requests](https://github.com/upmaru/opsmaru-desktop/pulls). Each change includes a proposal, design, capability requirements and verification tasks. Accepted specs live under [openspec/specs](openspec/specs) after archival.

Use the Node.js and OpenSpec versions in [mise.toml](mise.toml). From the repository root run

```sh
mise install
mise exec -- openspec list
mise exec -- openspec validate --all --strict --no-interactive
```

Start a `feature/*` branch from `develop` and target `develop` for review. Keep planning and implementation in separate changes. See [project instructions](AGENTS.md).
