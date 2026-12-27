# How fast it is

[Back to the front page](../README.md)

Measured on 2026-12-27 with version 2.3.0, on a cloud computer with 4 cores (Intel Xeon, 2.1 GHz) and Linux.

**In short:** Chat Rule Checker checks a project of 1,833 scripts and 285,000 lines in 1.2 seconds. After you edit one script, it checks the project again in 0.04 seconds. It isn't the quickest tool there is: selene, and Roblox's own `luau-analyze` with its older type checker, need less time for a first check.

## Compared with other tools

The tools do different work, so the time alone doesn't say which one is better:

| Tool | What it does |
|---|---|
| **Chat Rule Checker, whole game** | What happens when you click **Check my game**. It connects all scripts and follows values between them, to find hackable code, bugs and chat rule problems |
| **Chat Rule Checker, each script** | `sharp-luau check`. It looks for mistakes in each file on its own |
| **[selene](https://github.com/Kampfkarren/selene)** 0.33.0 | Looks for mistakes and bad style in each file on its own |
| **[luau-analyze](https://github.com/luau-lang/luau)** 0.751 | Roblox's own type checker for Luau. It has an older and a newer one, and uses the newer one if you don't choose |
| **[luau-lsp](https://github.com/JohnnyMorganz/luau-lsp)** 1.71.0 | The same type checker, with everything it knows about Roblox added |

Each time is the middle one of 7 runs.

### [Nevermore](https://github.com/Quenty/NevermoreEngine): 1,833 scripts, 284,845 lines

| Tool | Time | Fastest to slowest | Work for the processor | Most memory |
|---|---:|---:|---:|---:|
| selene | 0.49 s | 0.45 to 0.59 s | 1.94 s | 59 MB |
| luau-analyze, older type checker | 0.61 s | 0.57 to 0.73 s | 1.80 s | 196 MB |
| **Chat Rule Checker, whole game** | **1.16 s** | 1.12 to 1.26 s | 4.61 s | 308 MB |
| **Chat Rule Checker, each script** | **1.64 s** | 1.35 to 1.76 s | 1.63 s | 59 MB |
| luau-analyze | 2.10 s | 1.96 to 2.37 s | 7.64 s | 267 MB |
| luau-lsp, newest Luau features off | 4.30 s | 3.97 to 4.41 s | 4.30 s | 286 MB |
| luau-lsp | 8.77 s | 7.90 to 9.60 s | 8.76 s | 283 MB |

### [react-lua](https://github.com/jsdotlua/react-lua): 335 scripts, 120,772 lines

| Tool | Time | Fastest to slowest | Work for the processor | Most memory |
|---|---:|---:|---:|---:|
| selene | 0.22 s | 0.19 to 0.23 s | 0.84 s | 72 MB |
| luau-analyze, older type checker | 0.25 s | 0.23 to 0.29 s | 0.59 s | 73 MB |
| **Chat Rule Checker, whole game** | **0.38 s** | 0.37 to 0.40 s | 1.40 s | 103 MB |
| **Chat Rule Checker, each script** | **0.39 s** | 0.35 to 0.50 s | 0.38 s | 39 MB |
| luau-analyze | 0.60 s | 0.52 to 0.61 s | 1.95 s | 146 MB |
| luau-lsp, newest Luau features off | 2.54 s | 2.30 to 2.67 s | 2.54 s | 157 MB |
| luau-lsp | 2.81 s | 2.39 to 2.84 s | 2.81 s | 144 MB |

"Work for the processor" adds up all cores. `sharp-luau check` uses one core and selene uses all four. With one core, selene needs 1.95 s for Nevermore and 0.79 s for react-lua.

## After an edit

The checker keeps what it learned, and checks only the scripts that a change can matter to. We added a line at the top of 21 scripts, one after another, with a check after each, in every round:

| Project | First check | Again after an edit | Slowest of 147 edits |
|---|---:|---:|---:|
| Nevermore | 1.16 s | **0.035 s** | 0.062 s |
| react-lua | 0.38 s | **0.007 s** | 0.016 s |

An edit that many scripts depend on can take longer. The other tools were started anew each time, because that is how their command lines work. In an editor, luau-lsp also remembers what it knows, and we didn't measure that.

## What these numbers don't say

- **Studio isn't in them.** The scripts come from files, sent the same way as the plugin sends them. In Studio, reading the scripts and drawing the list take time too.
- **They don't say who finds more.** Some tools report thousands of lines here, because these projects weren't written for them, or because they don't get the project's own settings.
- **Another computer gives other times.** Compare tools on the same one. The Windows version also handles memory in another way, and we didn't measure it here.
- We left out tools that we didn't measure, such as [Plut](https://github.com/XopoIII/Plut), which also follows values between scripts.

## Do it yourself

You need Linux or a Mac, Python 3, Git and [Rust](https://rustup.rs). Get selene, luau-analyze (in the download of `luau`) and luau-lsp from their pages, linked above, and [`globalTypes.d.luau`](https://github.com/JohnnyMorganz/luau-lsp/blob/1.71.0/scripts/globalTypes.d.luau) for luau-lsp. Then, in the folder of this project:

```sh
cargo build --release --manifest-path sharp-luau/Cargo.toml

git clone https://github.com/Quenty/NevermoreEngine
git -C NevermoreEngine checkout 0a4956cb18d9bc6146f850bdf396c35a90d11c55
git clone https://github.com/jsdotlua/react-lua
git -C react-lua checkout df4b4072e3aa78fc64850f8ca8b696084f305d75

python3 tests/speed-comparison.py --code NevermoreEngine --ours sharp-luau/target/release/sharp-luau \
    --selene PATH/selene --analyze PATH/luau-analyze --lsp PATH/luau-lsp --types PATH/globalTypes.d.luau
```

Do the same with `--code react-lua`. Every tool gets the same files, without the project's own settings. They take turns, and the first round doesn't count. Tools that you leave out are skipped.

The script is [`tests/speed-comparison.py`](../tests/speed-comparison.py). Did we treat a tool unfairly? [Tell us](https://github.com/Berserker181/chat-rule-checker/issues).
