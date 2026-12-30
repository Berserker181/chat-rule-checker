<p align="center">
  <img src="docs/logo.svg" width="140" alt="Chat Rule Checker logo">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Finds bugs, broken scripts, hackable code, hidden code and chat rule problems in your Roblox game,<br>
  and explains them in plain English. Right inside Roblox Studio, and free.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/checks-57-e2441b?style=for-the-badge" alt="57 checks">
  <img src="https://img.shields.io/badge/made%20with-Rust-b7410e?style=for-the-badge&amp;logo=rust" alt="Made with Rust">
  <img src="https://img.shields.io/badge/plugin-Luau-2563eb?style=for-the-badge&amp;logo=lua" alt="Plugin in Luau">
  <img src="https://img.shields.io/badge/license-MIT%20or%20Apache%202.0-16a34a?style=for-the-badge" alt="License: MIT or Apache 2.0">
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest"><img src="https://img.shields.io/github/v/release/Berserker181/chat-rule-checker?style=flat&amp;label=version" alt="Newest version"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml"><img src="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml/badge.svg?branch=main" alt="Automatic tests"></a>
  <img src="https://img.shields.io/badge/for-Windows%20%7C%20Mac%20%7C%20Linux-0078d4?style=flat" alt="For Windows, Mac and Linux">
  <img src="https://img.shields.io/badge/price-free-16a34a?style=flat" alt="Free">
  <a href="https://github.com/Berserker181/chat-rule-checker/stargazers"><img src="https://img.shields.io/github/stars/Berserker181/chat-rule-checker?style=flat&amp;logo=github" alt="Stars on GitHub"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/commits/main"><img src="https://img.shields.io/github/last-commit/Berserker181/chat-rule-checker?style=flat" alt="Last update"></a>
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Download for Windows</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip"><b>Mac</b></a> · <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz"><b>Linux</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">What's new, and all files</a>
</p>

<p align="center"><!-- languages -->
  <a href="docs/languages/README.zh.md">中文</a> · <a href="docs/languages/README.ja.md">日本語</a> · <a href="docs/languages/README.ko.md">한국어</a> · <a href="docs/languages/README.es.md">Español</a> · <a href="docs/languages/README.fr.md">Français</a> · <a href="docs/languages/README.pt-BR.md">Português</a> · <a href="docs/languages/README.tr.md">Türkçe</a> · <a href="docs/languages/README.ru.md">Русский</a> · <a href="docs/languages/README.uk.md">Українська</a> · <a href="docs/languages/README.de.md">Deutsch</a> · <a href="docs/languages/README.id.md">Bahasa Indonesia</a> · <a href="docs/languages/README.ar.md">العربية</a>
</p>

<p align="center"><img src="docs/pictures/hero.webp" width="100%" alt="Chat Rule Checker: find what breaks your Roblox game. Two pictures of its panel in Roblox Studio, with a list of problems"></p>

<p align="center">
  <a href="#what-it-does">What it does</a> · <a href="#new-in-230">New</a> · <a href="#install">Install</a> · <a href="docs/guide.md">Guide</a> · <a href="#how-it-works">How it works</a> · <a href="#on-a-mac">Mac and Linux</a> · <a href="#help">Help</a>
</p>

For each problem you see where it is, why it matters and what to do.

- **It checks the whole game,** and follows a value from script to script.
- **It never changes anything without asking.** You see each fix first, and you can undo it.
- **Your code stays on your computer.** The checker doesn't use AI.

## What it does

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/route-dark.webp"><img src="docs/pictures/route-light.webp" width="100%" alt="A problem in the panel: the player decides the amount. It shows the line in ShopRemote and then the line in Wallet"></picture>
<h3>Finds what hackers can abuse</h3>
Coins, damage or prices that the player decides, free items, and remotes that let anyone delete things. You see the route from the player to the damage, through every script on the way.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/warning-dark.webp"><img src="docs/pictures/warning-light.webp" width="100%" alt="A warning in the panel: Free Car, which you just added, may not be safe. Buttons: Show me, Remove it, Keep it"></picture>
<h3>Warns about free models</h3>
When you add a model with hidden code, a warning appears right away. You can look at the code, remove the model or keep it.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/fix-dark.webp"><img src="docs/pictures/fix-light.webp" width="100%" alt="A problem with the button Fix it. Below it are the lines that the fix would add, with the buttons Apply this fix and Cancel"></picture>
<h3>Shows the fix before it changes anything</h3>
Simple problems have a <b>Fix it</b> button. For the others, <b>Ask your AI</b> writes a question that you can paste into any AI.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/filters-dark.webp"><img src="docs/pictures/filters-light.webp" width="100%" alt="The search box and filters of the panel, with Security chosen"></picture>
<h3>Keeps a long list easy to use</h3>
Search, filter and save your searches. The list updates by itself while you work, and errors from your playtests are added to it.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/causes-dark.webp"><img src="docs/pictures/causes-light.webp" width="100%" alt="The panel: 15 problems from 8 causes"></picture>
<h3>One cause, one entry</h3>
If 20 scripts call the same wrong function, the list says so once, with a link to each place.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/gaps-dark.webp"><img src="docs/pictures/gaps-light.webp" width="100%" alt="The panel lists what it could not check, such as code that is made while the game runs"></picture>
<h3>What wasn't checked</h3>
The checker tells you where it couldn't look, so a quiet list doesn't promise too much.</td>
</tr>
</table>

<sub>The pictures show the plugin's real panel with a small test game. They are drawn from its code, outside Studio.</sub>

### Everything it looks for

| It finds | For example |
|---|---|
| **Chat rules** | player text shown without a filter, missing or short one-minute limits, the old chat system, admin tools that can send messages, and every box where players can type |
| **Hackable code** | coins, damage or prices decided by the player, fake items, free items, hitting or kicking anyone, deleting anything, and paid items given out in the wrong place |
| **Hidden code** | scripts that load other code (even when it's disguised), scripts that copy themselves, code pushed out of sight, scrambled code, and scripts with blank or known virus names |
| **Broken scripts** | code that Roblox can't read, so nothing in it runs, and lines that always stop with an error, such as a misspelled name |
| **Bugs** | progress lost when saving or loading fails or a server closes, loops that freeze the game or pile up, stats changed on the wrong side, and an old text filter that now returns nothing |
| **Broken connections** | functions that don't exist in the module they're called from, `.` and `:` mixed up, modules that wait for each other forever, remotes that nobody listens to, and the player sent twice |
| **Spawns and tools** | spawns that are blocked, loose, outside the world or that nobody can use, tools that can't be held, and scripts in a place where they never run |
| **Playtests** | errors that stop a script while you test, and players who appear in the wrong place, fall or die right away. If you turn it on, also what keeps growing and when the game was slow |
| **2027 changes** | chat code and avatar code that Roblox says will stop working |

<details>
<summary><b>What the labels mean</b></summary>

| Label | Meaning |
|---|---|
| **Fix this** | Looks like something Roblox's written chat rules don't allow |
| **Hackable** | A cheater could probably abuse this |
| **Hidden code** | Code that is hard to see or loads from somewhere else, which back doors often do |
| **Bug** | Likely to break your game or lose players' progress |
| **Check this** | Might be a problem. You need to look |
| **February 2027** | May break when Roblox changes R15 avatars on February 18, 2027 |
| **May 2027** | Roblox lists it as unsupported in the new chat system |
| **Maybe** | Only a hint. In public projects, the checks behind it were wrong too often to be sure |

</details>

<details>
<summary><b>See a whole report</b></summary>

These are real results for a small example game, shortened to fit. In Studio you get them as a list you can click.

```text
+--------------------------------------------------------------------------+
|  TARGET: Small example game - CHECK REPORT                               |
|  Checked 7 scripts. 1 to fix, 1 hackable, 1 with hidden code,            |
|  2 likely to cause bugs.                                                 |
+--------------------------------------------------------------------------+
|                                                                          |
|  FIX THIS: Player text is shown without a filter                         |
|     Where:  ServerScriptService.PetNames, line 3                         |
|     Code:   pet.Label.Text = petName                                     |
|     To do:  Run the text through TextService:FilterStringAsync,          |
|             then show the filtered result.                               |
|     Button: Fix it                                                       |
|                                                                          |
|  HACKABLE: The player decides the amount                                 |
|     Where:  ServerScriptService.ShopRemote, line 4                       |
|             then ServerScriptService.ShopService, line 5                 |
|             then ServerScriptService.Wallet, line 4                      |
|     Code:   player.leaderstats.Coins.Value += amount                     |
|     To do:  Let the server decide the amount.                            |
|                                                                          |
|  HIDDEN CODE: Runs code you can't see here                               |
|     Where:  Workspace.Sword.Setup, line 2                                |
|     Code:   require(1234567890)()                                        |
|     To do:  If you didn't add this yourself, remove the script           |
|             or the model it came with. Then test your game.              |
|                                                                          |
|  BUG: This script is broken                                              |
|     Where:  Workspace.Door.Lock, line 4                                  |
|     Why:    Expected 'end' (to close 'if' at line 2)                     |
|     To do:  Fix the line, then check again.                              |
|                                                                          |
|  BUG: Loop that never pauses                                             |
|     Where:  Workspace.Fan.Spin, line 1                                   |
|     Code:   while true do                                                |
|     To do:  Add task.wait() inside the loop.                             |
|     Button: Fix it                                                       |
|                                                                          |
|  BEFORE YOU PUBLISH YOUR GAME:                                           |
|     [ ] Every "Fix this" and "Hackable" is solved                        |
|     [ ] You know who made every script under "Hidden code"               |
|     [ ] You looked at each "Check this" yourself                         |
|     [ ] You playtested after every fix                                   |
|     [ ] You checked the game one last time                               |
+--------------------------------------------------------------------------+
```

</details>

## New in 2.3.0

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/breaks-dark.webp"><img src="docs/pictures/breaks-light.webp" width="100%" alt="The page Project: taking out the function Wallet.add would make three scripts fail"></picture>
<h3>See what a change would break</h3>
The new page <b>Project</b> shows where something is used. Try a change on a copy first, and see what would fail. Nothing in your game changes.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/hide-dark.webp"><img src="docs/pictures/hide-light.webp" width="100%" alt="A problem with the choices This game and ServerScriptService under Hide it only here"></picture>
<h3>Hide it only here</h3>
Hide a kind of problem in one folder or in the whole game. If something about hacking or hidden code is hidden, the list still says so.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/measured-dark.webp"><img src="docs/pictures/measured-light.webp" width="100%" alt="The numbers of a playtest: sound keeps growing, everything else is steady"></picture>
<h3>Measures your playtests</h3>
If you turn it on, the panel says after a playtest what keeps growing, what is left behind and when the game was slow.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/tidy-dark.webp"><img src="docs/pictures/tidy-light.webp" width="100%" alt="A hint in the panel: nothing uses the variable old"></picture>
<h3>Shows what you can tidy up</h3>
If you turn it on, you also see code that nobody uses or that can be written in a simpler way. Problems still come first.</td>
</tr>
</table>

- **For Mac and Linux too:** there is a download for each of them.
- **A new name in all scripts at once,** if you turn it on. You see every place first, and it is one step to undo.
- **Your own rules for a game,** such as "every module in this folder has a function Start". [This page](docs/rules.md) has eight examples.
- **Fewer false alarms,** after a look at hundreds of public projects, and quicker checks.

The full list is in [What's new](https://github.com/Berserker181/chat-rule-checker/blob/main/CHANGELOG.md).

## Install

1. **Download** it for [Windows](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe), [Mac](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-mac.zip) or [Linux](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker-linux.tar.gz) and open it. It puts the plugin into Roblox Studio for you. A [Mac](#on-a-mac) and [Linux](#on-linux) need a few more steps.
2. **Click OK** in the message, or **Keep running** on a Mac. The checker keeps running in the background, without a window.
3. **Open your game** in Studio. If Studio was already open, restart it first.
4. **Click Check game** in the **Plugins** tab, then **Check my game**. If Studio asks whether the plugin may connect to `localhost`, allow it: that is your own computer.

Windows may warn that it doesn't know who made the program, because it isn't signed. [The release page](https://github.com/Berserker181/chat-rule-checker/releases/latest) shows how to see whether your file is the real one. If a warning names a virus or a threat, don't run the file, and [tell us](https://github.com/Berserker181/chat-rule-checker/issues).

**New to this?** [The guide](docs/guide.md) goes through your first check step by step. It also has tips for big games, and examples with code.

### On a Mac

1. **Unpack** ChatRuleChecker-mac.zip and open the app inside. The first time, your Mac says that it can't check the app, because we don't pay for Apple's signature. Click **Done**.
2. **Open System Settings > Privacy & Security,** scroll down and click **Open Anyway**.
3. **Allow it to use your Documents folder,** because Studio keeps its plugins there. Then click **Keep running**.

The app is built for both kinds of Mac, but so far it was only tried on one with an Intel chip, not on one with an Apple chip, and never with the real Studio. If it doesn't work on yours, please [tell us](https://github.com/Berserker181/chat-rule-checker/issues).

### On Linux

You need Roblox Studio in [Vinegar](https://vinegarhq.org). Unpack ChatRuleChecker-linux.tar.gz and start `./ChatRuleChecker` in a terminal. Keep the terminal open while you use the plugin, and press Ctrl+C to stop. We haven't tried this download with the real Studio yet either.

## How it works

In a big game, the mistake is often in a different script from the damage. Each script looks fine when you read it alone. So the checker first learns how all your scripts are connected, then follows what players send until something bad happens.

<p align="center"><img src="docs/checker-trace.svg" alt="A hacker sends a made-up price through three scripts. Chat Rule Checker finds the whole route and says what to do"></p>

It understands many ways of building a game: modules and classes, classes that extend other classes, signals, action tables, Knit, commands, stores with reducers and middleware, tags, components, attributes, value objects, queues and shared tables. When several problems come from the same function, it tells you where they meet, so one fix can solve them all.

### What we built

The plugin is the part you see. The checking is done by our own program, written in Rust.

<p align="center"><img src="docs/checker-map.svg" alt="The plugin in Roblox Studio, the checker program in Rust, and what it knows about your game and Roblox"></p>

| What | In numbers and facts |
|---|---|
| **Speed** | 1,833 scripts with 285,000 lines in 1.2 seconds, and again in 0.04 seconds after an edit. [Measured, and compared with other tools](docs/benchmarks.md) |
| **Our own Luau engine** | It reads and runs Luau, the language of Roblox scripts. A few parts, such as sorting and pattern matching, [follow Luau's open source](sharp-luau/NOTICE) |
| **Safe Rust** | No `unsafe` code. The compiler refuses any |
| **Tests** | 346 tests of the plugin in a simulated Studio, and 18,900 damaged scripts that must not crash the checker. The tests run on Windows, Linux and Mac after every change |

The engine also works without Studio. [`sharp-luau`](sharp-luau) finds mistakes in Luau files and runs them from the command line:

<p align="center"><img src="docs/pictures/terminal.webp" width="760" alt="sharp-luau check finds three misspelled names in shop.luau and suggests the right ones. sharp-luau run prints the result of price.luau"></p>

## What it can't do

- **It can't promise that your game won't be taken down or hacked.** Roblox doesn't publish how its detection works.
- It can miss things. Every big game is built differently, and some code passes data around in ways it can't follow. In 14 made-up games that we keep sealed for testing, it finds 39 of 48 planted problems, and 3 of its 42 reports are false alarms. Real games are messier: in public projects that we had never looked at before, about 7 of 10 warnings were right.
- It isn't a virus scanner. A well-hidden back door can get past it.
- It can't see code that loads while the game is running, or other places in the same game.
- It can be wrong. Read the code before you change it.
- It only changes the text of scripts, and a name if you ask for a new one. It doesn't move or build things in your game.
- After you close Studio, it can't undo older fixes any more.

Based on Roblox's own docs: [Chat system guidelines](https://create.roblox.com/docs/chat/guidelines), [Text filtering](https://create.roblox.com/docs/ui/text-filtering), [Security](https://create.roblox.com/docs/scripting/security/security-tactics) and the [May 2027 change](https://devforum.roblox.com/t/4948433).

This is a community project. It isn't made or approved by Roblox.

## Help

### If the button doesn't appear

- Make sure that a game is open, not only Studio's start page.
- Look in the **Plugins** tab, not in **Manage Plugins**. That window only lists plugins from Roblox's store.
- Restart Studio after you opened Chat Rule Checker.
- Still missing? Download [`ChatRuleChecker.rbxmx`](dist/ChatRuleChecker.rbxmx), click **Plugins Folder** in Studio's Plugins tab, put the file in that folder, and restart Studio.

### If it says that the checker program isn't running

Open Chat Rule Checker again. The list then updates by itself. If it can't start, an old `sharp-luau` window may still be open. Close that first.

### If something else goes wrong

Open **Help** in the panel, click **Copy details for help**, and paste the text in [a new issue](https://github.com/Berserker181/chat-rule-checker/issues). It has no code and no names from your game.

### Update, stop or remove it

- **Update:** download and open the newer version. It takes over from the old one and updates the plugin.
- **Stop:** open the program again and click **Cancel**, or **Stop** on a Mac.
- **Remove:** stop it, delete it, and delete `ChatRuleChecker.rbxmx` from Studio's plugins folder.

## For developers

You need [Node.js](https://nodejs.org) and [Rust](https://rustup.rs).

```sh
node build.mjs         # builds dist/ChatRuleChecker.rbxmx
node tests/run-all.mjs # builds, then runs every test
```

| Folder | What's in it |
|---|---|
| [`src`](src) | The Studio plugin, in Luau |
| [`sharp-luau`](sharp-luau) | The checker and the Luau engine, in Rust |
| [`tests`](tests) | Tests of the plugin, also in the real Studio |
| [`dist`](dist) | The finished program and plugin |
| [`docs/design.md`](docs/design.md) | How it works, why, and how to add to it |
| [`docs/testing.md`](docs/testing.md) | The kinds of tests, and how to run them |
| [`CHANGELOG.md`](CHANGELOG.md) | What's new in each version |

Found a false alarm, or want to help? [CONTRIBUTING.md](CONTRIBUTING.md) says how.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), whichever you prefer (`MIT OR Apache-2.0`).
