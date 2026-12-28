# The accuracy lab

    node tests/run.mjs accuracy

measures how often each rule is right and how much it finds. It writes `test-results/accuracy.md`, a table with every
rule, and `test-results/accuracy.json`. The part with public projects downloads them once (about 8,900 scripts) into
`sharp-luau/target/projects`. `node tests/run.mjs full` runs only the part that needs no download.

## What is measured against what

| Folder or file | What it is | May I look while changing a rule? |
|---|---|---|
| `examples.json` | Development: short examples, made while reading the rules. `now` marks a gap that we know about | Yes |
| `rules/` | For each rule a script with the problem, and the same one with each check that makes it right | Yes |
| `regressions/` | False alarms and misses that really happened. They have to stay solved | Yes |
| `clean/` | Good games. Everything has to stay quiet | Yes |
| `unclear/` | Places where careful people disagree. Both answers are accepted, and counted | Yes |
| `validation/` | 14 made-up games of 14 kinds, labelled before anybody tried the checks on them | Yes, to see if a change helps in general. Don't write a check for one of its lines |
| `holdout/` | 14 more games of the same kinds | **No.** The run only prints totals. Measure at the end of a piece of work |
| `projects.json`, `set: open` | 55 public projects, fixed to a commit and a checksum | Yes |
| `projects.json`, `set: reserved` | 5 more | **No.** At the end of a phase, once. Then they become open, and new ones take their place |

The 14 kinds: beginner, screens (GUI), characters, inventory and shop, data persistence, NPCs and quests, procedural
worlds, promises, object-oriented, event-driven, components, a framework, a library of shared modules, and a large
project in modules.

`holdout/SHA256SUMS` seals the holdout. A changed file fails the tests, so nobody corrects a label there quietly.

## Labels in a game

    --@ family: inventory and shop
    --@ about: What this game is, in one line.
    --@@ ServerScriptService.Shop (Script)
    remote.OnServerEvent:Connect(function(player, price)
    	player.leaderstats.Coins.Value -= price --! client-amount: confirmed | the player says the price

A label is `rule: truth`, with a note after ` | ` and more labels after `; `. The checks never see it.

- `confirmed`: a defect, whatever the rest of the game does.
- `probable`: very likely a defect, but it depends on something that isn't in the scripts.
- `unclear`: careful people would disagree. Speaking up and staying quiet are both right.
- `fine`: looks like a problem and is none.
- `uncovered: what`: a problem that no rule is about. This is what the checks can't do at all.
- `rule #name: truth`: labels with the same name are one problem that can be shown at several places.

A finding on a line without a label is a false alarm. So good code needs no label.

## Labels for public projects

Each script of a project gets the place in the game that the project's `*.project.json` files say. Without them, or for a
script outside of them, it has only its folder on the disk, and then nothing is said about modules that can't be found.

`labels.tsv` explains its columns. Nothing of these projects is stored here except names and line numbers. Most labels are
for a pattern, such as "every `setfenv(1` in the project", after looking at samples of it. `judged.tsv` lists the
findings that existed then. A new one fails the run until somebody looked at it:

1. Read the code at that line, and decide.
2. Add a label if none fits. A false alarm needs a cause: check not seen, name guess, wrong side, wrong module, value
   replaced, library, or other.
3. `node tests/run.mjs accuracy --save-judged`

## Reading the table

- **Precision**: of what a rule shows, how much is right. From the validation games and the public projects. "Unsure" ones
  don't count.
- **Recall**: of the problems that are there, how many the rule shows. Only from the validation games: in a public
  project nobody knows what was missed.
- **95% range**: 5 of 5 right means "57% to 100%", not "always". One project can have the same line many times, so the
  true range is wider.
- **Promise**: what `sure`, `likely` and `look` in `game/rules.rs` stand for: right in 90%, in 70%, or "a person has to
  look".
- **Promise is**: `proven` if even the worst case keeps it, `not proven` if there are too few labels, and `broken` if even the
  best case doesn't. `broken` fails the run.

The rules were corrected while looking at the open projects. So their precision there is better than in a project nobody
has seen. The holdout and the reserved projects are for that question.

## A new rule

It starts with `on: false` in `game/rules.rs`. Then only the lab sees it. It needs a file in `rules/`, 30 labels, and has to keep its promise in the
worst case before it can be on: the run fails otherwise.

## Files that hold what the checks say now

`unseen.tsv` counts, for each rule, what people said about warnings that were picked by chance in projects nobody had
looked at. The numbers stay as they were measured, also after the causes are corrected: a new measurement needs new
projects, starts with a line `== when` at the end of the file, and is the one that counts from then on. The first one
found 123 of 179 right (69%, likely 62 to 75%) in 208 projects, the second 118 of 166 (71%, likely 64 to 77%) in 177
others. The third is from the version where four weak checks only say "Maybe": 155 of 204 (76%, likely 70 to 81%) in 213
others. The warnings that don't say "Maybe" were right 145 of 183 times (79%, likely 73 to 85%), the others 10 of 21. With
the same split the second measurement had 80%, so nothing is proven to be better: what helps is that the weak checks say so.

The fourth asks another question. The first three took every script of a repository, also build scripts, tests for other
programs and samples that no game ever gets, and that Studio never shows to the plugin. The fourth takes only games that a
project file builds, checked with `sharp-luau game`: 93 of 123 (76%), and 88 of the 107 (82%, likely 74 to 88%) that don't
say "Maybe", in 186 games. So it can't be compared with the first three. In the second and third together, files in a game
had 110 of 129 (85%), the others 35 of 53 (66%). A new measurement should use this way.

The fifth asks the same as the fourth, after `getfenv` and `setfenv` got a rule of their own: 97 of the 115 that don't say "Maybe"
(84%, likely 77 to 90%) in 113 other games, and 100 of all 125 (80%). `hidden-code` had 10 of 11, before 10 of 16. Both are too few to
prove that anything is better.

One of the 18 that counted as wrong there was right, as a second look showed: two modules had the same name, and the person judging
had read the other one. The numbers stay as they were noted, because only the `failing-line` warnings were looked at again. So
follow `require` to its module before calling such a warning wrong.

The sixth asks the same of 177 games from a new search on GitHub: 82 of the 103 that don't say "Maybe" are right (80%, likely 71 to 86%),
and 87 of all 118 (74%). Everything called wrong was looked at twice, and as many of those called right. That changed five verdicts,
all about "Maybe" warnings. The three together: 267 of 325 (82%, likely 78 to 86%). So the share stayed the same three times.
Seven of the 21 wrong ones are `feb-2027`, for models that the game built itself.

`node tests/run.mjs accuracy` compares them with the targets (98% right, 95% found) in `accuracy.md`. A target
is only met if the worst case of the 95% range reaches it, and a rule with too few judged warnings is "not measured".

`picture.tsv` has every finding in the games, and `gaps.tsv` every place where checks and labels differ. After a change,
the test shows each line that is new or gone. If all of it is right:

    cd sharp-luau
    CRC_SAVE=1 cargo test --release --test accuracy

The same question for public projects, between two versions:

    node tests/compare.mjs OLD_COMMIT

The seventh judged only the rules that say whether code works. Rules about security are measured with our own games alone, not with
other people's. In 93 other games with an open licence, 13 of the 15 decided warnings that don't say "Maybe" were right (87%,
likely 62 to 96%), 8 of 13 of the others, 21 of all 28 (75%, likely 57 to 87%). With up to three warnings for each rule and game it is 29 of 31,
but warnings of one game belong together, so the first number counts. For comparison: the same rules, with today's
"Maybe", had 156 of 172 (91%, likely 85 to 94%) in the fourth, fifth and sixth together. So nothing is proven to be better or worse.

## What is missed in real projects

`fixed.tsv` counts mistakes that people corrected in public projects. That shows what developers noticed themselves, not everything that
is wrong in a game. How it is done:

1. Take projects with an open licence that nobody here has looked at, and read their history: commits that speak of a fix, with
   a small change.
2. Decide from the difference alone whether the old version always fails there or can't start, and which rule should say so.
   What only the running game knows (a missing part, an unlucky moment, another idea of the game) doesn't count. Write the list down.
3. Only then run the checker on the version before the correction. Found means: it shows that mistake, not only another one close by.

The first one went through 38,276 commits of 520 projects. 19 corrections counted, and 12 were found (63%, likely 41 to 81%): all 6
scripts that couldn't start, and 6 of 13 lines that always fail. After the measurement three of the seven missed ones were
corrected, so these projects are not new any more. The other four: a function of another module that is called at once
instead of handed on, a buffer where a number belongs, a list of another module read by a wrong name, and a wrong name in a script
that had a second mistake and couldn't start.

The second one went through 16,280 commits of 433 other projects. 14 corrections in 11 projects counted, and 6 were found (43%, likely 21 to 67%):
6 of 7 scripts that couldn't start, and none of 7 lines that always fail. Four of those scripts belong to one project. The version before
the work of that day and the one after it found the same. Two of the missed ones were corrected afterwards: a function that only calls itself, and a web request with `url` instead of
`Url`. Still missed: a "." for a ":" on something that anybody can hand in, a wrapped function of Roblox called with too little, a method for a table that is made
further down, a name that no script sets (only `sharp-luau check` can tell), another such name given to a function, and an invisible sign at the
start of a file.

## Mistakes that are put in on purpose

Two programs make mistakes themselves, so that nobody has to judge them. What is wrong is known before the checker runs:

- `pairs.mjs` makes small games of 24 kinds, each once right and once with one mistake. Official Luau runs both first. Only pairs where the
  right one runs through and the wrong one stops at the expected line count. A warning in a right one fails the test.
- `planted.mjs` puts a mistake at a known place of the open public projects, such as a misspelled function. Nothing of them is run.

Both say how much of those kinds of mistakes is found. They say nothing about how often real games have them, so they are kept apart from
the numbers above.
