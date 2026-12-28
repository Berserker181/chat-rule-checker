# Your own rules and settings

[Back to the guide](guide.md)

Each game can have its own settings: what to show where, what comes first, limits for long functions, and rules that you write yourself. Without them the checker works as always.

1. [In the panel](#in-the-panel)
2. [As text](#as-text)
3. [Rules of your own](#rules-of-your-own)
4. [Eight examples](#eight-examples)
5. [Libraries](#libraries)
6. [Without Studio, and on GitHub](#without-studio-and-on-github)

## In the panel

- **Settings > Rules for this game** has three profiles. **Beginner** shows certain problems first and leaves tidying up out. **Team** has limits for very long functions. **Strict** has lower limits, shows hints for tidying up, and puts security first. Below them you see each setting, and whether it is from the profile or from you.
- **Hide it only here** under a problem hides that kind of problem in one folder, or in this whole game.
- **Back to the start** takes all of it away. You can undo that, like every other change.

If you hide something about hacking, hidden code or broken scripts, the list always says so, with the number of hidden problems.

## As text

**Settings > Copy my settings** gives you one text. Change it in any editor, and paste it with **Paste settings**. You see first what would change. If something is wrong, you are told each mistake with its line, and nothing changes.

```json
{
	"chatRuleChecker": 2,
	"game": {
		"profile": "team",
		"hints": true,
		"rules": [
			{ "rule": "unfiltered-text", "in": "ServerStorage.Tests", "show": false },
			{ "label": "Check this", "runs": "client", "order": "last" },
			{ "label": "Hackable", "order": "first" }
		],
		"limits": {
			"functions": { "lines": 150, "parameters": 6 },
			"playtest": { "memory": 2000 }
		}
	}
}
```

**`rules`** go from top to bottom, and the last one that fits wins. Each says which problems it is about:

| Name | Meaning |
|---|---|
| `rule` | One kind of problem. Its name is under **Technical details** of a problem. `own-services` is your own rule called `services` |
| `label` | `Hackable`, `Hidden code`, `Bug`, `Fix this`, `Check this`, `February 2027`, `May 2027`, `Maybe`, `Tidy up` or `Your rule` |
| `sure` | How sure the checker is: `sure`, `likely` or `look` |
| `in` | A place in the game, or a list of places. Everything in it counts too. `*` stands for a part of one name: `ServerStorage.*.Tests` |
| `runs` | `server`, `client` or `module` |

and what happens with them: `"show": false` hides them, `"show": true` shows them again, and `"order"` is `first` or `last`. A problem always keeps its real label.

**`limits`** for `functions` can have `lines`, `levels` (blocks in blocks), `parameters`, `decisions` and `effort` (how hard it is to follow). A function above a limit is a problem with the label "Your rule".

## Rules of your own

A rule says which things it is about (`where`), and what has to be so (`must`). It goes into the list `own` under `game`:

```json
{
	"chatRuleChecker": 2,
	"game": {
		"own": [
			{
				"name": "services",
				"title": "A service needs Start",
				"why": "The loader calls Start in every service.",
				"todo": "Add a function Start.",
				"where": { "in": "ServerScriptService.Services", "class": "ModuleScript" },
				"must": { "exports": "Start" }
			}
		]
	}
}
```

What breaks the rule is on the list with the label **Your rule** and your own words. `title`, `why` and `todo` can be left out.

These are all the questions a rule can ask. Several in one pair of brackets have to be true together. Nearly everywhere a list means "one of these".

| Question | True if |
|---|---|
| `"in": "Workspace.Map"` | It is somewhere in this place |
| `"path": "Workspace.*.Door"` | It is exactly there |
| `"class": "Part"` | It has this class |
| `"isA": "BasePart"` | It has this class or one built on it |
| `"name": "*Button"` | Its name is like this. `*` stands for any letters |
| `"style": "PascalCase"` | Its name is written so. Also `camelCase`, `snake_case` and `UPPER_CASE` |
| `"attribute": "Price"` | It has the attribute. `{ "name": "Open", "is": true }` also looks at the value |
| `"tag": "Shop"` | It has the tag |
| `"runs": "server"` | It is a script that runs there: `server`, `client` or `module` |
| `"parent": { ... }` | What it is in is like this |
| `"child": { ... }` | Something right in it is like this |
| `"exports": "Start"` | The module gives it. `{ "name": "Start", "is": "function", "params": { "most": 1 } }` says more. `is` can be `function`, `number`, `text`, `table` or `yes or no`, and `Stats.Damage` is something in a table. In a list, all have to be there |
| `"everyExport": { "name": "On*", ... }` | Everything with such a name that the module gives is like this |
| `"requires": { ... }` | It requires a module that is like this |
| `"requiredBy": { ... }` | A script that is like this requires it |
| `"all": [ ... ]`, `"any": [ ... ]`, `"not": { ... }` | All, at least one, or not |

**A rule can't do anything but look.** It is no program, so a rule from somebody else can't change your game, run code or send anything. If nobody can tell whether a module keeps a rule, because its code is too clever, it isn't called wrong. The list says for how many things that is so. Up to 1,000 rules are possible, and one that takes too long is stopped and named.

## Eight examples

Each goes into the list `own`.

**Modules in a folder have certain functions**

```json
{ "name": "start", "where": { "in": "ServerScriptService.Services", "class": "ModuleScript" }, "must": { "exports": "Start" } }
```

**Everything called Service has Init and Start**

```json
{ "name": "services", "where": { "runs": "module", "name": "*Service" }, "must": { "exports": ["Init", "Start"] } }
```

**Each config has its values, of the right kind**

```json
{ "name": "config", "where": { "in": "ReplicatedStorage.Config" }, "must": { "exports": [
	{ "name": "Speed", "is": "number" }, { "name": "Name", "is": "text" }, { "name": "Stats.Damage", "is": "number" }
] } }
```

**Buttons are called something with Button**

```json
{ "name": "buttons", "where": { "isA": "GuiButton", "in": "StarterGui" }, "must": { "name": "*Button", "style": "PascalCase" } }
```

**A folder only has parts and folders, and no scripts**

```json
{ "name": "map", "where": { "in": "Workspace.Map" }, "must": { "isA": ["BasePart", "Folder"] } }
```

**Only the scripts in Core may use the modules in Data**

```json
{ "name": "layers", "where": { "requires": { "in": "ServerStorage.Data" } }, "must": { "in": "ServerScriptService.Core" } }
```

**Everything with the tag Shop has a price**

```json
{ "name": "price", "where": { "tag": "Shop" }, "must": { "attribute": "Price" } }
```

**Functions called On… take at most one value**

```json
{ "name": "handlers", "where": { "in": "ServerStorage" }, "must": { "everyExport": { "name": "On*", "is": "function", "params": { "most": 1 } } } }
```

## Libraries

The checker can't always see what a library gives, for example if its code is made in a clever way. Select its ModuleScript and press **Describe a library**. The checker writes down what it could find out, as types of Luau. You can correct that in the text of your settings:

```json
{
	"chatRuleChecker": 2,
	"game": {
		"libraries": [
			{
				"module": "ReplicatedStorage.Packages.Signal",
				"types": ["type Signal = { Connect: (self: Signal, listener: (...any) -> ()) -> () }"],
				"gives": "{ new: () -> Signal }"
			}
		]
	}
}
```

After that the checker tells you when a script calls something that the library doesn't have, or with the wrong kinds of values.

## Without Studio, and on GitHub

If your game is a [Rojo](https://rojo.space) project, `sharp-luau` checks it without Studio:

```
sharp-luau game --settings settings.json my-game
```

It reads the files and nothing else: it changes nothing and sends nothing. `settings.json` is the text from **Copy my settings**. Without `--settings` it checks with none. `--format` can be `json`, `markdown` or `sarif`.

Only what is in the files can be checked. Things that are only in Studio, such as the parts of your map, are missing, and the report says what it couldn't see.

This is an example for GitHub Actions. It checks each push, writes the result on the page of the run, and fails if there is something with the label "Hackable" or "Hidden code". Some checks for hackable code only say "Maybe", such as "The player decides the amount", because they were wrong too often in public projects. Add `--fail-on Maybe` if you want to look at each of them. Nothing is uploaded, but whoever can see your repository can see the result.

```yaml
name: Check the game
on: push
permissions:
  contents: read
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          path: game
      - uses: actions/checkout@v7
        with:
          repository: Berserker181/chat-rule-checker
          ref: v2.3.0
          path: checker
      - run: cargo build --release --manifest-path checker/sharp-luau/Cargo.toml
      - run: checker/sharp-luau/target/release/sharp-luau game --settings game/settings.json --format markdown --output report.md --fail-on Hackable --fail-on "Hidden code" game
      - run: cat report.md >> "$GITHUB_STEP_SUMMARY"
        if: always()
```

To fail only for what is new, keep a report of `--format json` in your repository and add `--older game/report.json`.
