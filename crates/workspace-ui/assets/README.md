# Design assets

The desktop embeds these committed files. Builds and running apps never fetch them, so the workspace builds without network access or access to the design repository.

## Design files

`upmaru.json`, `tokens.json` and `mark.svg` come from a version tag of the private `upmaru/design` repository. [`design.json`](design.json) records the tag, its commit, the source path of each file and its SHA-256. Someone with access updates them, and nothing else, with:

```sh
python3 scripts/copy-design.py v0.2.1
```

The script fetches and checks every file before writing any. An unknown tag leaves the files alone, and a second run with the same tag changes nothing.

## Fonts

| File | Project | Version | Source |
| --- | --- | --- | --- |
| `HostGrotesk-Regular.ttf`, `-Medium.ttf`, `-SemiBold.ttf` (400, 500, 600) | [Host Grotesk](https://github.com/Element-Type/HostGrotesk) | release 1.002 | `fonts/ttf/` in the release archive `HostGrotesk-1.002.zip` |
| `JetBrainsMono-Regular.ttf` (400) | [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) | tag v2.304 | `fonts/ttf/JetBrainsMono-Regular.ttf` |

[`fonts/fonts.json`](fonts/fonts.json) records the commit, source path and SHA-256 of each file. These are the full, unmodified files, so names and paths in other scripts still display. Both fonts are licensed under the SIL Open Font License 1.1. Products that ship the desktop must also ship [`fonts/HostGrotesk-OFL.txt`](fonts/HostGrotesk-OFL.txt) and [`fonts/JetBrainsMono-OFL.txt`](fonts/JetBrainsMono-OFL.txt).

The static Host Grotesk files name each weight as its own legacy family, such as `Host Grotesk SemiBold`, and give all three the typographic family `Host Grotesk`. The tests in `workspace-ui` check that each weight resolves under that one family on the build platform.

See [NOTICE](NOTICE) for the names and mark.
