# The terminal engine

A small binding to the C library [libghostty-vt](https://github.com/ghostty-org/ghostty/blob/vt-1.1.0/PACKAGING-LIBGHOSTTY.md) 1.1.0. **Nothing uses it yet.** `crates/terminal` still has its own engine.

## Build it once

```sh
python3 scripts/ghostty-vt.py fetch
python3 scripts/ghostty-vt.py build
```

`fetch` downloads about 68 MB: the source, its packages and Zig 0.17.1. Their addresses, sizes and SHA-256 are in [the script](../../scripts/ghostty-vt.py), and nothing is unpacked before it has been checked. `build` needs no network and takes a few minutes. It never uses a Zig that is already installed. Both keep their files in `.engine/`, which Git ignores.

Cargo only links the result. It stops and names these commands if the library is missing, has changed, or comes from another version of the script. `cargo run -p opsmaru-desktop` and design review do not need it. `--workspace` does.

## What it promises

- The library is built with its safety checks. A fault in it ends the app instead of writing to memory it does not own.
- Images, custom glyphs, saved sessions, search and input encoding are not in the library.
- Every type and number declared here is compared with the list that the linked library holds.
- Nothing is set up for the clipboard, titles, links or notifications, and the library's log stays off.
- **It is not a filter.** The library answers more questions of a program than the app allows. Whoever uses it has to decide which bytes it gets.

## Change the version

1. Get the owner's OK for the new files.
2. Check their signatures with the keys that Ghostty and Zig publish, then change the script.
3. Run `fetch`, `build` and `cargo test -p ghostty-vt`. The tests fail if a type changed. The build stops if a license text changed or another part is linked in.
4. Run `cargo test --release -p ghostty-vt --test speed`.

## Licenses

A product that ships the library must ship [these texts](licenses). They cover Ghostty, Highway, simdutf, uucode with its Unicode tables and UTF-8 decoder, and Zig's own library. The build compares them with the files it unpacked. Two come from [uucode's repository](https://github.com/jacobsandlund/uucode/tree/main/licenses), because its package names them but leaves them out.

## Checked on 26 December 2026

On x86-64 Linux:

- The signatures of the source, the packages and Zig are valid.
- The library was built in a sandbox without a network, in 4 minutes.
- In the tests, a debugger saw no call from the library that opens a connection, starts a program or a thread, or changes a signal. The checked build does contain such code. It belongs to Zig's debugging support.

In CI:

| | Build | Library before linking | System libraries that a program with it needs |
| --- | --- | --- | --- |
| Apple Silicon | 3 min 18 s and 3 min 32 s | 3.0 MB | `libSystem` |
| ARM64 Linux | 3 min 42 s and 3 min 52 s | 3.9 MB | `libc`, `libgcc_s` |
| x86-64 Linux | 2 min 16 s and 4 min 15 s | 6.0 MB | `libc`, `libgcc_s` and the loader |

Rust programs need these without the library too. The first build had nothing kept and the second had the downloads. Fetching them takes 4 to 6 seconds, so keeping them saves traffic and hardly any time.

The speed test, on x86-64 Linux, reads output on one thread while another copies the screen of 150 × 40 cells 60 times a second. Nothing is drawn.

| 1,000 MB of | Read in | The same without checks | Longest wait for a copy | Most memory for text |
| --- | --- | --- | --- | --- |
| Log lines | 4.7 s | 2.7 s | 1.0 ms | 12.5 MB |
| A new color for every cell | 11.1 s | 8.8 s | 1.6 ms | 2.1 MB |
| 21,000 different wide characters | 3.1 s | 2.1 s | 0.9 ms | 12.5 MB |
| Three accents on every character | 42.6 s | 30.0 s | 4.6 ms | 64.0 MB |

The view allows 16 ms for a whole update. Drawing comes on top, so the speed test of `crates/terminal` has to be repeated when it uses this engine.
