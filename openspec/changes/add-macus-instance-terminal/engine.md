# The engine: libghostty-vt

This supports [decision 2](design.md#2-the-terminal-engine). It says how the engine is built, what has to be downloaded, and how each guarantee of the present engine code is kept.

It was read on 26 December 2026 in the source and documents of [`vt-1.1.0`](https://github.com/ghostty-org/ghostty/tree/58deb5fb92503433c9da25047f9e7932b0ef1a2c). **It was written before anything was downloaded, built or run.** "Read" below means that the source or the library's documents say so. "Open" means that only a run can tell.

## Which libghostty-vt

There are two things with this name.

| | The C library | The Rust crate `libghostty-vt` |
| --- | --- | --- |
| Made by | The Ghostty project | [Others](https://github.com/uzaaft/libghostty-rs), as bindings to the C library |
| Latest release | [1.1.0](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/dist/doxygen/pages/release-notes.md) of 10 December 2026 | 0.2.2 of 28 September 2026 |
| Interface | [Stable since 1.0.0](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/dist/doxygen/pages/stability.md) of 6 November 2026. A 1.x release only adds. | Not stable. The code after 0.2.2 follows 1.1.0 and is not released. |
| Contains | Itself | Ghostty at `a887df4` of 11 July 2026, which is 2,573 commits older than 1.1.0 |
| Needs | Zig 0.17.x | Zig 0.15.x and Rust 1.90 |

1.0.0 to 1.1.0 also fixed crashes and an endless loop that output and resizing could cause. So the engine is the C library 1.1.0.

## The build

| | The crate 0.2.2 with its environment variables | **Our own small binding, built from the released source** | A library built once and pinned |
| --- | --- | --- | --- |
| Engine | The old one from July | 1.1.0 | 1.1.0 |
| Fetching | Its build script clones a Git repository. `GHOSTTY_SOURCE_DIR` and `GHOSTTY_ZIG_SYSTEM_DIR` together avoid that, but then we fetch and check the source ourselves. | Three files, each with a digest in this repository | One file for each platform |
| Zig on each computer | Yes. It takes any `zig` it finds. | Yes, the exact one | No |
| New crates | At least three: the binding, `libghostty-vt-sys` and `int-enum` with what it needs | None | None |
| Threads | Its types cannot move to another thread, and our reader has its own thread | We declare that the engine may move. The library [allows it](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/dist/doxygen/pages/conventions.md) if calls never overlap, and our lock ensures that. | The same |
| Who has to be trusted | The binding's authors and Ghostty | Ghostty and Zig | Also whoever built and hosts our file |
| Our work | Little code, but tied to an interface that changes | About 30 functions and their types | The same, and a release process for the library |

**Recommended: our own binding, built from the released source.** It is possible only because the C interface is now stable. The prebuilt library stays an easy later step, because the binding only needs a directory with the finished library. It would then save each computer the compiler. Ghostty publishes finished libraries itself, but only for Apple platforms, Windows and WebAssembly. The Apple one is built without safety checks and with images turned on, so we do not use it. Look at the crate again when it has a release for 1.x.

### How it works

1. `python3 scripts/ghostty-vt.py fetch` downloads the three files below into `.engine/`, which Git ignores. It checks size and SHA-256 before it unpacks anything. This is the only step that uses the network. The digests are in the script, so changing one is a reviewed change.
2. `python3 scripts/ghostty-vt.py build` builds the static library for this computer and never uses the network. It ends with a record of the digests, the Zig version, the options and the digest of the result.
3. `crates/ghostty-vt`, a new crate, has the declarations, a safe type around them and all `unsafe` code. Its build script starts no compiler and downloads nothing. It checks the record and links the library. Without the library it stops and names the two commands above.

```sh
ZIG_GLOBAL_CACHE_DIR=EMPTY zig build --prefix OUT --system DEPS \
  -Doptimize=ReleaseSafe -Dcpu=baseline -Dtarget=TARGET \
  -Dvt-features=-all,+render-state,+selection,+grid-introspection,+formatter
```

| Point | Choice and reason |
| --- | --- |
| Zig | **0.17.1**. The build accepts any 0.17.x from 0.17.0 on, and nothing else. The script uses only the Zig that it fetched, never one from `PATH`. |
| What Zig fetches | **Nothing.** The dependency file holds the five packages the library needs. With `--system`, Zig cannot fetch. |
| `ReleaseSafe` | A fault in the engine then ends the app instead of writing to memory it does not own. The library's own releases use `ReleaseFast`, which is faster and has no such checks. If `ReleaseSafe` misses the speed limits, the owner decides. |
| Features | Only what we use. Images, custom glyphs, saved sessions, search and input encoding are not in the library at all. |
| Targets | `aarch64-macos`, `x86_64-linux-gnu.2.39` and `aarch64-linux-gnu.2.39`. The last two fix the glibc version of the [candidate baseline](../../../docs/candidates.md). |
| Linking | Static. The library needs only the C library, not a C++ one. The candidate builder already rejects any other shared library. |
| CI | The same two commands before `cargo build`, in the three native jobs for Apple Silicon, x86-64 Linux and ARM64 Linux. The three downloaded files may be kept between runs, because `fetch` checks their digests every time, whether they were downloaded or kept. The finished library is never kept: every run builds it. |
| Checking our declarations | The source file contains a machine-readable list of its types for `aarch64-macos` and `x86_64-linux-gnu`. A test compares sizes and offsets with ours. ARM64 Linux has the same sizes, which the test also checks against constants. |

Design review and the tests use the terminal on Linux too, so `cargo build --workspace` needs the library there. `cargo run -p opsmaru-desktop` on Linux does not.

## Downloads

SHA-256 and size come from the publishers. The two Ghostty digests were checked: their list is [signed](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/PACKAGING-LIBGHOSTTY.md#source-tarballs) with Ghostty's release key, and the signature is valid. The Zig digests come from [Zig's own index](https://ziglang.org/download/index.json) over HTTPS. Zig also signs each file. That can be checked only after the download, and OpenSSL can do it.

| File | For | Bytes | SHA-256 |
| --- | --- | --- | --- |
| [`libghostty-vt-1.1.0.tar.gz`](https://release.files.ghostty.org/libghostty-vt/1.1.0/libghostty-vt-1.1.0.tar.gz) | Every computer | 4,648,103 | `e6bc7f1299b57c74c61fbf8d8a05cc102974d0a848731dae568bb7a362eee570` |
| [`libghostty-vt-1.1.0-deps.tar.gz`](https://release.files.ghostty.org/libghostty-vt/1.1.0/libghostty-vt-1.1.0-deps.tar.gz) | Every computer | 5,865,320 | `a4165a3ad16193a0740eb77d1b1379d43cfd90f42d42a89bf74ce21794eb5ac8` |
| [`zig-x86_64-linux-0.17.1.tar.xz`](https://ziglang.org/download/0.17.1/zig-x86_64-linux-0.17.1.tar.xz) | x86-64 Linux | 57,411,036 | `3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a` |
| [`zig-aarch64-linux-0.17.1.tar.xz`](https://ziglang.org/download/0.17.1/zig-aarch64-linux-0.17.1.tar.xz) | ARM64 Linux | 52,977,364 | `a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795` |
| [`zig-aarch64-macos-0.17.1.tar.xz`](https://ziglang.org/download/0.17.1/zig-aarch64-macos-0.17.1.tar.xz) | Apple Silicon | 54,001,240 | `75f1bc7a1e9852f17ec9a0c1895f767c4ec56d46bc8a834920eece1d0359dd8d` |

So one x86-64 Linux computer downloads 67.9 MB, one ARM64 Linux computer 63.5 MB and one Mac 64.5 MB. CI does this when it has not kept the files from an earlier run. No crate, system package or signature tool is added.

**The owner approved these files on 26 December 2026**, for the development computers and CI. Any other file, version or source needs a new approval.

The dependency file contains these packages. They are not fetched on their own.

| Package | License | In the finished library, according to [Ghostty's list](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/deps/libghostty-vt-third-party.json) |
| --- | --- | --- |
| `highway` 1.2.0 | Apache-2.0 or BSD-3-Clause | Yes |
| `uucode` 0.2.0 | MIT and Unicode-3.0 | Yes |
| `wuffs` 0.4.0-alpha.10 | Apache-2.0 or MIT | Yes with every feature. It decodes images, so it is probably absent from ours. |
| `translate_c` 2.0.0 | MIT | Yes |
| `aro` 0.0.0 | MIT and Unicode-3.0 | No, only used while building |

`simdutf` 9.0.0, Apache-2.0 or MIT, is part of the source file and is in the library. Ghostty itself is MIT. A product must ship these texts. `zig build lib-vt-packages` gives the final list for our options.

The lock file loses eight packages: `alacritty_terminal`, `cursor-icon`, `home`, `miow`, `rustix-openpty`, `signal-hook`, `vte` and `windows-sys` 0.59.0.

## The guard decides, not the engine

As soon as the library may write answers, it answers more than we allow, and it does so by itself: its name and version, the settings of the text and the margins, the keyboard mode, terminal capabilities, colors that the program chose, and whether the window is visible. **1.1.0, a minor release, added about ten answers.** Our list of answers is a guarantee, so it cannot depend on the engine.

Today the guard stands between the parser and the engine. This library has no such place, because its parser is inside. So the guard reads the bytes first. It passes on text and complete sequences from a fixed list, and drops everything else. Three rules follow.

- **The engine never sees an unfinished sequence.** The guard keeps at most 4 KiB of one, and after that drops it to its end. So it does not matter how much the engine would keep, which is up to 8 MiB for some commands and 1 MiB for others.
- **The guard and the engine cannot read a sequence differently.** The guard passes on only the plain form of each sequence, with printable ASCII in it. Bytes of a single-byte control code never get into a sequence.
- **A new version adds nothing by itself.** What is not on the list does not reach the engine.

The list is today's: moving, erasing, inserting, scrolling, tabs, margins, colors and styles, character sets, the cursor's shape, saving and restoring, the keypad, the bell, reset, and the modes 1, 6, 7, 12, 25, 1000, 1002 to 1007, 1042, 1049, 2004, 2026, 4 and 20. The guard answers these itself, in order with the rest: the kind of terminal, the status, the size, colors, and modes that are not on the list. The engine answers only for the cursor's position and the listed modes.

## Point by point

### `engine.rs`

| What our code does or promises | libghostty-vt 1.1.0 | What our code still does | State |
| --- | --- | --- | --- |
| 5,000 lines above the screen | A limit in lines and one in bytes. Both are approximate, because it removes whole pages of about 400 KB. **The default is one page, so both must be set.** | Set 5,000 lines and 64 MB. Ordinary output keeps at least 5,000 lines and usually up to a few hundred more. Output with a lot of accents reaches 64 MB first and keeps fewer. | Read. Open: how far one page can grow past the limit |
| Rewrap on resize | Yes, not on the alternate screen | Pass the size, at least 1 × 1 and at most 65,535 | Read |
| Size stays what we set | Modes 40 and 3 can change the number of columns | The guard drops both modes | Read |
| Alternate screen, cursor keys, bracketed paste | Readable at any time | Three small functions | Read |
| Scroll by lines, to the start and end, and stay in place when output arrives | Yes | Turn the sign around | Read |
| Clear the scrollback | A sequence that programs use too | Send it between two sequences, then clear the selection | Read |
| Answers up to 64 KB, colors only from the theme | One function gets each answer. A color question would get the program's color. | The guard answers colors, and the outbox keeps its limit | Read |
| Bell | One function | Set the flag as today | Read |
| Hold back drawing (mode 2026) | **It does not hold bytes.** It reads on and calls us when the program starts and ends holding. It has no time limit. | Take a copy of the screen at the start, show the copy until the end, and end it after 150 ms as today. The limit of 128 KiB is no longer needed, because nothing is kept. | Read |
| A question in held output | Answered at once, not after the hold | Nothing | Read |
| 16 KiB for each lock | Reading can be split anywhere | As today | Open: time for 16 KiB |
| A copy of the screen | A render state with rows, cells, styles, extra characters, the final palette and the cursor | Turn it into our `Screen`. Take the first 8 extra characters of a cell. A cell can have only a background color, without a style. | Read. Open: time for a full screen |
| Cursor: place, shape, hidden, scrolled away | Yes, with four shapes | Draw the hollow block as a block, as today | Read |
| Select by character, word and line, forward and back | Selections are whole cells, both ends included. It finds words, lines and everything. | Turn halves of cells into whole ones, so a click alone selects nothing. When dragging by words, join the word at the start and the one at the end. | Read. Open: every case of the tests |
| What a word is | `-`, `/` and `.` belong to a word, `:` does not. Now `;` and `$` end one too. | Nothing | Read. `a;b` changes from one word to two. |
| The selection stays with its text | Yes, the terminal follows it | Clear it when the scrollback is cleared | Read. Open: after a program erases that text |
| Copy without empty line ends, and a wrapped line as one | The formatter does both | Drop the last line break | Read. Open: a wide character that did not fit |
| No text in debug output | The library writes nothing unless we ask for its log. A fault prints one fixed line with numbers. | Never ask for the log. Keep our own debug texts. | Read. Open: `private.rs` |
| Another thread reads | No threads of its own. A handle may be used from any thread, one call at a time. | Declare it movable but not shareable, and keep the lock | Read |
| Drop the text with the view | One function frees everything | Call it when the engine is dropped | Read |
| A panic in our functions | It must not cross into the library | Our functions only copy into the outbox. A panic there ends the app. | |

`Session`, `Output`, the queue and the reader thread know nothing about the engine and stay as they are.

### `guard.rs`

| Today | Then |
| --- | --- |
| An operating system command is cut at 4 KiB | It is dropped if it is longer. No allowed one is near that. |
| Titles, the title stack, links, the clipboard, notifications and images do nothing | The guard drops them. The engine has no function for them from us, and image support is not built in. Behind the guard it would store a title of up to 1,024 bytes and a folder of up to 4,096. |
| 8 zero-width characters in a cell | The engine keeps [64](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/src/terminal/page.zig) and ignores the rest. The view gets 8. Copied text can contain 64. `unicode-width` is no longer needed. |
| A sequence that repeats a character | At most 65,535 times. The same limits apply. |
| Device control, application and privacy strings are read and dropped | The guard drops them |
| Everything new does nothing until it is listed | The same, now for sequences |

### `colors.rs`

The themes, the palette and the contrast tests stay. The file loses the engine's color types and gets a small one of ours: none, a number, or a color.

| Today | Then |
| --- | --- |
| The theme's palette, with the program's changes on top | Give the theme to the engine as its defaults. The render state returns the result, so `resolve` needs no list of changes. |
| Bold makes the first 8 colors bright | Still our code. **One difference:** the engine does not keep whether a program wrote color 1 as `31` or as `38;5;1`, so both get brighter. |
| Dim is halfway to the background | Still our code |
| Inverse, hidden, underline, strike | Flags of each cell. Still our code. |

### Tests

| Test | Change |
| --- | --- |
| `combining_characters_stay_limited` | 64 kept and 8 drawn. Drop the comparison with the bare engine. |
| `unfinished_strings_stay_limited` | The same sequences and the same 64 KB, plus unfinished `ESC [` |
| `strings_pass_unchanged` | Becomes a test of the guard: every allowed sequence, cut at every place, reaches the engine whole and in order, and every other one not at all |
| `a_full_scrollback_stays_limited` | At least 5,000 plain lines and at most a set number more. The worst case stays under the memory limit. |
| `clipboard_titles_and_links_do_nothing`, `answers_are_fixed` | Unchanged. Add the questions the library would answer itself: its version, its third kind of terminal, the printer, keyboard and memory questions, the visible window, and Kitty's keyboard, colors and clipboard. |
| `random_bytes_do_no_harm` | Unchanged forms. Add modes 3 and 40, and single-byte control codes. |
| `held_back_output_is_shown`, `a_question_in_held_output_is_answered` | The part about 128 KiB goes. The screen before the hold stays visible, not an empty one. |
| `the_reader_answers_and_ends_with_the_view`, `the_last_output_is_shown_when_the_connection_ends`, `a_closed_terminal_ends_its_reader` | Unchanged |
| Drawing, selection, style, cursor and scrollback tests | Unchanged. A difference is a finding, not a reason to change the test. |
| `colors_tests.rs` | The type names. Contrast is unchanged. |
| `view_tests.rs`, `native.rs`, `private.rs`, `speed.rs` | Unchanged except for how memory is measured |

**Memory needs a new measurement.** The tests count what Rust allocates. The library takes its pages directly from the system, so these tests would pass and prove nothing. Use the library's own figure for pages, a counting allocator for the rest, and the process as a whole in `speed.rs`.

### The paste check

[#70](https://github.com/upmaru/opsmaru-desktop/pull/70) extended which marks count as hidden in the question before a paste, and an emoji keeps the mark that gives it its color. `paste.rs` does not know the engine. **The switch keeps that file and its tests as they are**, and does not use the library's own check for pastes. Only the mode for bracketed paste comes from the engine.

## Seen differences

- Clearing the screen (`CSI 2 J`) no longer moves the old screen into the scrollback. The present engine does that.
- Mode 3, which also cleared the screen, does nothing.
- A style with more than 24 numbers in one sequence is ignored.
- Printed output that is not valid text can give a different number of replacement characters.
- Some characters can have another width, because the engine has its own Unicode tables.

## Shown again

The [prototype's results](../../../docs/macus.md#terminal-prototype) and those of the [component](../../../docs/macus.md#terminal-component) were measured with the present engine.

| Result | Again? | Why |
| --- | --- | --- |
| 100 MB of output, longest update, Control-C, memory | **Yes, on the same Mac, with 100 MB and 1,000 MB** | Another parser, another copy of the screen, checks turned on |
| A full scrollback, plain and at its worst | **Yes** | Other memory, and a new limit |
| Endless zero-width characters | **Yes** | Now the engine's own limit |
| Unfinished and very long sequences | **Yes** | The guard is new |
| Clipboard, titles, links and notifications | **Yes** | The guard is new |
| Fixed answers | **Yes, with the longer list** | The engine answers by itself |
| Random bytes | **Yes, and longer than before** | The reading code is new to us |
| No content in output, errors and files | **Yes** | A new library that could write |
| App size, packages and licenses | **Yes** | Other parts |
| Screens full of new characters | **Yes** | The same view, but part of the speed test |
| Keys, key repeat, Control-Tab, input method, dead keys, VoiceOver, paste, contrast | Run the tests. Nothing to measure again. | None of this code knows the engine. The six [checks by a person](../../../docs/macus.md#checks-that-need-a-person) stay open and count for either engine. |

## Open question: colors from the desktop theme

**Once Omacus has a terminal, should its default background, text and cursor come from the desktop theme?** Omacus has none today, so neither the build nor the switch has to answer this. The owner decides it with the plan for that terminal.

On Omarchy the page around the terminal follows the desktop theme. The terminal knows only its own light and dark colors and takes one of them. In [design review with a desktop theme](https://github.com/upmaru/opsmaru-desktop/pull/72) the text is readable, but the terminal looks like a white or blue-black box on the page.

What the library offers, tested with the binding in step 2:

| Need | Library |
| --- | --- |
| Default text, background and cursor | One option for each, which can change at any time. Without a cursor color it reports none, and we choose. |
| The 256 numbered colors | One option for all of them together |
| Colors that a program chose | They stay on top when the defaults change. When the program resets one, the new default shows. |
| Text that is already on the screen | It follows, because a cell keeps "default" or a number and not the color |
| The selection, dim and bold | Nothing. Our view draws them. |

So the engine does not limit the choice. Open is what we want:

- **The 16 colors.** The app reads only `background`, `foreground`, `accent` and light or dark from the theme. The 16 colors would stay ours, and they were checked only on our two backgrounds. Each must stay readable on any background, or move toward the text color as the status colors do.
- **Dim text and the selection** are also mixed with or checked against our backgrounds.
- **A theme change while a shell is open.** The guard answers color questions, so its answers must change at the same moment. A program that asked earlier keeps the old colors, because we do not report changes.

## Landing without stopping other work

| Step | Touches | Meets |
| --- | --- | --- |
| 1. This plan | This change only | Nothing open |
| 2. The build: script, `crates/ghostty-vt` and CI. The terminal does not use it yet. | `scripts/`, the new crate, `desktop.yml`, the isolation check, README | Pull requests of the first-run setup in the isolation check and the lock file. Whoever is second merges `develop` in. |
| 3. The switch, one pull request | `engine.rs`, `guard.rs`, `colors.rs`, their tests, `Cargo.toml`, the lock file, the isolation check, the license list in `docs/candidates.md` | It starts after step 2. Nobody else should change these files meanwhile. |
| 4. The results | `docs/macus.md` | Nothing |

The Mac app links the present engine since #70. That added `Alacritty-LICENSE.txt`, a row for it in `docs/candidates.md`, and a check that only the Mac links `alacritty_terminal`. The switch replaces all three in the same pull request, so that the list always names the engine that is linked: the texts in `crates/ghostty-vt/licenses`, for macOS only, and the same check for the new engine.

There is no separate step that hides the engine behind an interface, because only those three files and their tests know it today. The names and types that other crates use from `terminal` stay the same, so the connection, the tab and design review do not change. Section 4 is merged with the present engine and works the same with either. If the switch fails a check, step 3 is not merged and the app keeps the present engine. The order matters in one place: the measurements in sections 6 to 8 and the pin in Macus should use the engine that ships.
