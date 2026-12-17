# Desktop design verification · 2026-12-17

These results cover the [offline review](../README.md#offline-design-review) and synthetic fixtures. Installed Macus, live Omacus, packaging and hardware qualification remain separate.

## Native builds

The [clean build of b020fd1](https://github.com/upmaru/opsmaru-desktop/actions/runs/50026835592) passed on Apple Silicon and x86-64 Linux. We repeated the [native checks](../README.md#verify-a-clean-native-build) with Rust 1.100.0 after the accessibility fixes in `8a5b434`. Formatting, locked build and tests, isolation and Clippy with warnings denied passed on both hosts.

| Target | b020fd1 | 8a5b434 |
| --- | ---: | ---: |
| Apple Silicon | 65 passed | 66 passed |
| x86-64 Linux | 64 passed | 65 passed |

Palette tests cover both appearances, including 4.5:1 text and 3:1 focus and indicator contrast. The native observations below complement those tests.

## Native Wayland and Orca

Tested `8a5b434` on x86-64 Omarchy in an isolated Sway 1.12 session with a headless output, Mesa software rendering, XWayland disabled and no shell plugin. Sway identified the window as `xdg_shell`. We compared compositor screenshots with Orca 51.2 speech events over AT-SPI 2.62.2. Speech Dispatcher used a silent output device. This checks the generated utterances only. AT-SPI logged unknown signatures for AddAccessible and RemoveAccessible during the run.

- Start at 1100 × 760 and repeat in a fresh 800 × 540 session. System opened light. Both explicit modes kept a solid sidebar and a visible sample banner. Fontconfig resolved sans-serif to Liberation Sans and monospace to JetBrainsMono Nerd Font. At 800 the stale explanation wrapped cleanly, the selected request summary used an ellipsis and the table clipped later columns to its viewport.
- Tab focused Connection and Return activated it. Advance twice to Interrupted, switch to Dark, then advance to Recovered. Orca announced starting, lost connection with stale health, then current health once each. Switching appearance did not repeat the warning.
- Open Access history, type `post`, press Down twice and switch to Light. Orca named the filter, counted 5,000 matches and announced positions 1 and 2. The focus ring, query and second selection persisted. In Healthy, typing `zzz` rapidly announced no matches. Escape restored 50,000 requests and a second Escape returned to Overview.
- From Recovered in history, step through Missing to Denied. Orca reported unsafe history, saved history, checking access, incompatible version and access denied in order. Graph announced each selected node and description. Logs announced the change from 50,000 to 5,000 samples with Errors only.

## Apple Silicon comparison

macOS 27.2.1 (26B131), 800 × 540, debug GPUI test windows with accessibility enabled. Timings in milliseconds show the first iteration followed by the median of 20 more, serially on the same machine. These include test harness work and exclude native speech and display latency.

| Revision | Match only | Type through updated tree | Three graph selections |
| --- | ---: | ---: | ---: |
| `d55c250` previous list | 6.79 / 4.45 | 9.84 / 9.83 | 10.77 / 9.47 |
| `b020fd1` structured table | 24.41 / 3.37 | 40.84 / 23.08 | 11.72 / 9.52 |
| `8a5b434` speech fixes | 25.14 / 3.37 | 40.16 / 22.94 | 11.63 / 9.78 |

Use 50,000 saved rows indexed from zero with time `10:00:00`, protocol `incus`, path `/sample-instances/{i}`, status 200 and outcome `ok`. Use POST when `i % 10 == 1` and GET otherwise. Time one filter call for `post` separately from simulating four keystrokes through reading the updated tree. Assert 5,000 matches including row 1 and clear with Escape outside the timing. For Graph, click Runtime, Workspace and Gateway, checking each description in the tree.

Warm matching improved, but the full input-to-tree median more than doubled from the previous list. Reversing the baseline run order reproduced the slowdown. Profile the structured table and accessibility updates before drawing conclusions about production latency. Graph medians stayed within 0.4 ms.

### VoiceOver remains open

On Apple Silicon record the tested commit and OS, then repeat the offline review with VoiceOver. Check control names and selected states, visible focus, contrast and announcements through theme changes, interruption, recovery, filtering, revocation and graph selection. Check the frosted sidebar over light and dark backgrounds and the solid fallback when launched with Reduce Transparency or Increase Contrast. Record any missed or repeated speech before closing task 4.2.
