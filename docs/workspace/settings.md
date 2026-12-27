# Settings and the menus

On macOS, choose **Settings…** in the Macus menu or press Command-comma. Settings is a window of its own. There is one at most, so the command brings it forward if it is open. Overview and Connection in the main window still show the same facts.

| Tab | What it has |
| --- | --- |
| General | **Appearance**: System, Light or Dark for every window of Macus. The pages have no such choice. The app does not keep it, so the next launch starts in System, and so does setup, during which Settings does not open. |
| Agents | Claude Code, Codex and other MCP clients, each with its access and its end as Macus reported them last. **Manage…**, or **Connect…** for an agent without access, opens [the page that connects an agent](../overview.md#connect-an-agent) for that agent, in the main window. **Connect an Agent…** opens the same page. |
| This Mac | The state of Macus with its explanation and the phase of an upgrade, the health, the connection, whether the information is up to date, the selected installation, its target and what this app may see. Then the app's [access to workloads](../macus.md#connect-to-workloads) with **Connect to workloads**, and the location and registration of this copy with **Check installation**. A copy that should move has a warning at the top. |

Settings asks Macus for nothing by itself. **Agents** says that access is not known until the app has read it, which happens once after each start and whenever you open the page that connects an agent. **This Mac** follows the state of Macus while Settings shows, also with the main window hidden. The app reads your containers and virtual machines only while the main window shows. Without it, the page says that access to workloads is not read now.

A check of the installation goes on when you close Settings. Its result is there the next time.

## Closing

Settings goes with the main window. If Macus is in the menu bar, closing the main window hides both, and **Show Macus** brings both back. Without the menu, closing the main window closes Settings and quits, after a question if you have used a shell. Closing Settings changes nothing else. Command-W closes Settings only.

## Menus

| Menu | Items |
| --- | --- |
| Macus | **Settings…** Command-comma, **Quit Macus** Command-Q |
| View | **Overview** Command-1, **Access history** Command-3 |
| Help | **Connect an Agent…** |

The items work in both windows, and what they open shows in the main window. An item that can do nothing now is disabled. During setup and the pages after it, that is every item except **Quit Macus**.

## Keyboard and screen readers

The focus starts on the open tab. Left and Right change the tab, and Tab goes on to the controls below. Page Up, Page Down, Home and End scroll. A control that gets the focus from the keyboard comes into view.

With both windows open, a change of state is announced once, by the window in front. This was tested with the accessibility tree of the app. VoiceOver was not tried.

## Synthetic pictures

Run this from the repository root with a fresh output directory. It writes 224 PNGs: 14 scenes with invented facts, from the top and scrolled to the end, at 720 × 640 and 600 × 480, in Light and Dark with and without increased contrast.

```sh
cargo run --locked -p design-review --example settings_frames -- target/settings
```

The pictures use the solid title area. The three window buttons in them are drawn for comparison. In the interactive review, open **Settings** in the toolbar and choose **Next scenario**.
