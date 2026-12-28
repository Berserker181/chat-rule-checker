//! The same mistake, written in many ways: what it is about reaches the line by another way, and the line stands in
//! another place. Next to each one is the same code without the mistake, which has to stay quiet.

use std::collections::BTreeMap;

use sharp_luau::game::side::Runs;
use sharp_luau::game::{check_with_all, Script};

/// `THING` in the mistake and in the right line is what they are about. `others` are scripts that belong to it.
struct Case {
    rule: &'static str,
    script: &'static str,
    thing: &'static str,
    mistake: &'static str,
    right: &'static str,
    others: &'static [(&'static str, &'static str)],
}

const SERVER: &str = "ServerScriptService.Main";
const PLAYER: &str = "StarterPlayer.StarterPlayerScripts.Main";
const SHOP: &[(&str, &str)] = &[(
    "ReplicatedStorage.Shop",
    "local Shop = { Price = 5, Axe = { Price = 10 } }\nfunction Shop.open(a)\n\treturn a\nend\nfunction Shop:buy(a)\n\treturn self, a\nend\nreturn Shop\n",
)];
const BUY: &[(&str, &str)] = &[(
    "ServerScriptService.Buy",
    "game.ReplicatedStorage.Buy.OnServerEvent:Connect(function(player, name) print(player, name) end)",
)];

const CASES: &[Case] = &[
    Case {
        rule: "unprotected-save",
        script: SERVER,
        thing: "game:GetService(\"DataStoreService\"):GetDataStore(\"Coins\")",
        mistake: "THING:SetAsync(\"best\", 5)",
        right: "pcall(function() THING:SetAsync(\"best\", 5) end)",
        others: &[],
    },
    Case {
        rule: "sends-data",
        script: SERVER,
        thing: "game:GetService(\"HttpService\")",
        mistake: "THING:PostAsync(\"https://example.com/log\", \"hi\")",
        right: "print(THING:JSONEncode({ 1 }))",
        others: &[],
    },
    Case {
        rule: "invoke-client",
        script: SERVER,
        thing: "game.ReplicatedStorage.Ask",
        mistake: "print(THING:InvokeClient(game.Players:GetPlayers()[1]))",
        right: "print(THING.Parent)",
        others: &[],
    },
    Case {
        rule: "blank-filter",
        script: SERVER,
        thing: "game:GetService(\"TextService\"):FilterStringAsync(\"Hi\", 1)",
        mistake: "print(THING:GetChatForUserAsync(1))",
        right: "print(THING:GetNonChatStringForBroadcastAsync())",
        others: &[],
    },
    Case {
        rule: "may-2027",
        script: PLAYER,
        thing: "game.Players.LocalPlayer",
        mistake: "THING.Chatted:Connect(print)",
        right: "THING.CharacterRemoving:Connect(print)",
        others: &[],
    },
    Case {
        rule: "old-chat-call",
        script: SERVER,
        thing: "game:GetService(\"Chat\")",
        mistake: "THING:Chat(workspace.Npc.Head, \"Hello\")",
        right: "print(THING.Parent)",
        others: &[],
    },
    Case {
        rule: "failing-line",
        script: SERVER,
        thing: "{ Price = 5, Axe = { Price = 10 } }",
        mistake: "print((THING).Bow.Price)",
        right: "print((THING).Axe.Price)",
        others: &[],
    },
    Case {
        rule: "missing-function",
        script: SERVER,
        thing: "require(game.ReplicatedStorage.Shop)",
        mistake: "THING.close(1)",
        right: "THING.open(1)",
        others: SHOP,
    },
    Case {
        rule: "wrong-call",
        script: SERVER,
        thing: "require(game.ReplicatedStorage.Shop)",
        mistake: "THING.buy(5)",
        right: "THING:buy(5)",
        others: SHOP,
    },
    Case {
        rule: "unheard-remote",
        script: PLAYER,
        thing: "game.ReplicatedStorage.OpenDoor",
        mistake: "THING:FireServer()",
        right: "print(THING.Parent)",
        others: &[],
    },
    Case {
        rule: "player-sent-twice",
        script: PLAYER,
        thing: "game.ReplicatedStorage.Buy",
        mistake: "THING:FireServer(game.Players.LocalPlayer, \"Axe\")",
        right: "THING:FireServer(\"Axe\")",
        others: BUY,
    },
    Case {
        rule: "client-stats",
        script: PLAYER,
        thing: "game.Players.LocalPlayer",
        mistake: "THING.leaderstats.Coins.Value += 10",
        right: "print(THING.leaderstats.Coins.Value + 10)",
        others: &[],
    },
];

/// How the thing gets to the line: what comes before it, the name it has there, and what a module gives back.
/// `IN` marks the one where the line stands inside a function that gets it.
const DELIVERIES: &[(&str, &str, &str, &str)] = &[
    ("as it is", "", "EXPR", ""),
    ("variable", "local thing = EXPR", "thing", ""),
    ("two variables", "local first = EXPR\nlocal thing = first", "thing", ""),
    ("written type", "local thing: any = EXPR", "thing", ""),
    ("cast", "local thing = (EXPR) :: any", "thing", ""),
    ("set later", "local thing\nthing = EXPR", "thing", ""),
    ("function", "local function get()\n\treturn EXPR\nend\nlocal thing = get()", "thing", ""),
    ("second result", "local function get()\n\treturn 1, EXPR\nend\nlocal _, thing = get()", "thing", ""),
    ("factory", "local function make()\n\tlocal inner = EXPR\n\treturn function()\n\t\treturn inner\n\tend\nend\nlocal get = make()\nlocal thing = get()", "thing", ""),
    ("field", "local all = { thing = EXPR }", "all.thing", ""),
    ("field set later", "local all = {}\nall.thing = EXPR", "all.thing", ""),
    ("field in a field", "local all = { deep = { thing = EXPR } }", "all.deep.thing", ""),
    ("module field", "local Kit = require(game.ReplicatedStorage.Kit)", "Kit.thing", "return { thing = EXPR }"),
    ("module table", "local Kit = require(game.ReplicatedStorage.Kit)", "Kit.thing", "local Kit = {}\nKit.thing = EXPR\nreturn Kit"),
    ("module function", "local Kit = require(game.ReplicatedStorage.Kit)\nlocal thing = Kit.get()", "thing", "local Kit = {}\nfunction Kit.get()\n\treturn EXPR\nend\nreturn Kit"),
    ("module itself", "local thing = require(game.ReplicatedStorage.Kit)", "thing", "return EXPR"),
    ("module of a module", "local Kit = require(game.ReplicatedStorage.All).Kit", "Kit.thing", "return { thing = EXPR }"),
    ("object", "local Class = {}\nClass.__index = Class\nfunction Class.new()\n\tlocal self = setmetatable({}, Class)\n\tself.thing = EXPR\n\treturn self\nend\nlocal object = Class.new()", "object.thing", ""),
    ("argument", "", "IN", ""),
];

const PLACES: &[(&str, &str)] = &[
    ("in the script", "LINE"),
    ("function", "local function act()\n\tLINE\nend\nact()"),
    ("handler", "workspace.Door.Touched:Connect(function()\n\tLINE\nend)"),
    ("named handler", "local function act()\n\tLINE\nend\nworkspace.Door.Touched:Connect(act)"),
    ("task.spawn", "task.spawn(function()\n\tLINE\nend)"),
    ("branches", "for index = 1, 3 do\n\tif workspace:GetAttribute(\"On\") then\n\t\tLINE\n\tend\nend"),
    ("method", "local Class = {}\nClass.__index = Class\nfunction Class:act()\n\tLINE\nend\nlocal object = setmetatable({}, Class)\nobject:act()"),
    ("own wrapper", "local function run(what)\n\twhat()\nend\nrun(function()\n\tLINE\nend)"),
];

/// How many of the ways were found the last time. A change may only find more. Then the numbers here go up as well.
const FOUND: &[(&str, usize)] = &[
    ("blank-filter", 152),
    ("client-amount", 20),
    ("client-delete", 20),
    ("client-hit", 18),
    ("client-kick", 20),
    ("client-stats", 152),
    ("failing-line", 84),
    ("free-item", 18),
    ("invoke-client", 133),
    ("may-2027", 152),
    ("missing-function", 144),
    ("old-chat-call", 152),
    ("player-sent-twice", 112),
    ("sends-data", 152),
    ("unfiltered-text", 19),
    ("unheard-remote", 112),
    ("unprotected-save", 144),
    ("wrong-call", 144),
];

fn script<'a>(path: &'a str, source: &'a str) -> Script<'a> {
    let class = match path {
        SERVER => "Script",
        PLAYER => "LocalScript",
        _ => "ModuleScript",
    };
    let runs = Runs::new(class, None, None, path.split('.').next());
    Script { name: path.rsplit('.').next(), path: Some(path), source, runs }
}

fn tell(counts: &BTreeMap<&str, (usize, usize)>) {
    for (rule, (found, all)) in counts {
        println!("ACCURACY\tways\t{rule}\t{found}\t{all}");
        let before = FOUND.iter().find(|(name, _)| name == rule).map(|(_, before)| before);
        assert_eq!(Some(found), before, "{rule}: another number of ways than before");
    }
}

fn finds(case: &Case, line: &str, delivery: (&str, &str, &str), place: &str) -> (usize, String) {
    let (before, name, module) = delivery;
    let main = if name == "IN" {
        let inside = place.replace("LINE", &line.replace("THING", "thing"));
        format!("local function use(thing)\n{inside}\nend\nuse({})", case.thing)
    } else {
        let name = name.replace("EXPR", case.thing);
        format!("{}\n{}\n", before.replace("EXPR", case.thing), place.replace("LINE", &line.replace("THING", &name)))
    };
    let kit = module.replace("EXPR", case.thing);
    let mut scripts = vec![(case.script, main.as_str())];
    if !module.is_empty() {
        scripts.push(("ReplicatedStorage.Kit", &kit));
        scripts.push(("ReplicatedStorage.All", "return { Kit = require(script.Parent.Kit) }"));
    }
    scripts.extend(case.others);
    let scripts: Vec<Script> = scripts.iter().map(|(path, source)| script(path, source)).collect();
    let all = check_with_all(&scripts, &[]);
    (all.iter().filter(|finding| finding.rule.name == case.rule).count(), main)
}

#[test]
fn a_mistake_is_found_however_it_is_written() {
    let mut missed: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    let mut false_alarms = Vec::new();
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for case in CASES {
        for &(delivery, before, name, module) in DELIVERIES {
            for &(place, around) in PLACES {
                let how = (before, name, module);
                let (found, _) = finds(case, case.mistake, how, around);
                let count = counts.entry(case.rule).or_default();
                count.1 += 1;
                if found > 0 {
                    count.0 += 1;
                } else {
                    missed.entry((case.rule, delivery)).or_default().push(place);
                }
                let (wrong, text) = finds(case, case.right, how, around);
                if wrong > 0 {
                    false_alarms.push(format!("{}, {delivery}, {place}:\n{text}", case.rule));
                }
            }
        }
    }
    let missed: Vec<String> = missed
        .iter()
        .map(|((rule, delivery), places)| {
            format!(
                "{rule}\t{delivery}\t{}",
                if places.len() == PLACES.len() { "everywhere".into() } else { places.join(", ") }
            )
        })
        .collect();
    println!("{}", missed.join("\n"));
    assert!(false_alarms.is_empty(), "{}", false_alarms.join("\n\n"));
    tell(&counts);
}

/// A player's message does something that it must not decide. `VALUE` is what the player sent. In the right line the
/// server decides. These are all made-up scripts: no game's security is tried out here.
const SENT: &[(&str, &str, &str)] = &[
    ("client-amount", "player.leaderstats.Coins.Value += VALUE", "player.leaderstats.Coins.Value += 5\nprint(VALUE)"),
    ("client-hit", "VALUE.Humanoid:TakeDamage(20)", "player.Character.Humanoid:TakeDamage(20)\nprint(VALUE)"),
    ("client-delete", "VALUE:Destroy()", "if VALUE:GetAttribute(\"Owner\") == player.UserId then VALUE:Destroy() end"),
    ("client-kick", "VALUE:Kick(\"Bye\")", "player:Kick(\"Bye\")\nprint(VALUE)"),
    (
        "free-item",
        "game.ServerStorage.Tools[VALUE]:Clone().Parent = player.Backpack",
        "game.ServerStorage.Tools.Torch:Clone().Parent = player.Backpack\nprint(VALUE)",
    ),
    ("unfiltered-text", "workspace.Sign.Gui.Label.Text = VALUE", "workspace.Sign.Gui.Label.Text = #VALUE"),
];

/// How the message gets to the line: the script, the name of the value there, and a module that belongs to it.
const MESSAGES: &[(&str, &str, &str, &str)] = &[
    ("handler", "remote.OnServerEvent:Connect(function(player, sent)\nLINE\nend)", "sent", ""),
    ("named handler", "local function act(player, sent)\nLINE\nend\nremote.OnServerEvent:Connect(act)", "sent", ""),
    ("asked", "ask.OnServerInvoke = function(player, sent)\nLINE\nend", "sent", ""),
    ("variable", "remote.OnServerEvent:Connect(function(player, sent)\nlocal thing = sent\nLINE\nend)", "thing", ""),
    ("type check", "remote.OnServerEvent:Connect(function(player, sent)\nif sent == nil then return end\nLINE\nend)", "sent", ""),
    ("second value", "remote.OnServerEvent:Connect(function(player, name, sent)\nif name == \"act\" then\nLINE\nend\nend)", "sent", ""),
    ("table", "remote.OnServerEvent:Connect(function(player, data)\nLINE\nend)", "data.thing", ""),
    ("deep table", "remote.OnServerEvent:Connect(function(player, data)\nLINE\nend)", "data.deep.thing", ""),
    ("unpacked", "remote.OnServerEvent:Connect(function(player, ...)\nlocal sent = ...\nLINE\nend)", "sent", ""),
    ("function", "local function act(player, thing)\nLINE\nend\nremote.OnServerEvent:Connect(function(player, sent)\nact(player, sent)\nend)", "thing", ""),
    ("two functions", "local function act(player, thing)\nLINE\nend\nlocal function pass(player, it)\nact(player, it)\nend\nremote.OnServerEvent:Connect(function(player, sent)\npass(player, sent)\nend)", "thing", ""),
    ("task.spawn", "remote.OnServerEvent:Connect(function(player, sent)\ntask.spawn(function()\nLINE\nend)\nend)", "sent", ""),
    ("method", "local Class = {}\nClass.__index = Class\nfunction Class:act(player, thing)\nLINE\nend\nlocal object = setmetatable({}, Class)\nremote.OnServerEvent:Connect(function(player, sent)\nobject:act(player, sent)\nend)", "thing", ""),
    ("list of actions", "local actions = {}\nfunction actions.act(player, thing)\nLINE\nend\nremote.OnServerEvent:Connect(function(player, name, sent)\nactions[name](player, sent)\nend)", "thing", ""),
    ("own table", "remote.OnServerEvent:Connect(function(player, sent)\nlocal request = { thing = sent }\nLINE\nend)", "request.thing", ""),
    ("queue", "local queue = {}\nremote.OnServerEvent:Connect(function(player, sent)\ntable.insert(queue, { player = player, thing = sent })\nend)\nwhile task.wait() do\nfor _, request in queue do\nlocal player = request.player\nLINE\nend\ntable.clear(queue)\nend", "request.thing", ""),
    ("module function", "local Kit = require(game.ServerStorage.Kit)\nremote.OnServerEvent:Connect(function(player, sent)\nKit.act(player, sent)\nend)", "thing", "local Kit = {}\nfunction Kit.act(player, thing)\nLINE\nend\nreturn Kit"),
    ("module handler", "local Kit = require(game.ServerStorage.Kit)\nremote.OnServerEvent:Connect(Kit.act)", "thing", "local Kit = {}\nfunction Kit.act(player, thing)\nLINE\nend\nreturn Kit"),
    ("module object", "local Kit = require(game.ServerStorage.Kit)\nlocal object = Kit.new()\nremote.OnServerEvent:Connect(function(player, sent)\nobject:act(player, sent)\nend)", "thing", "local Kit = {}\nKit.__index = Kit\nfunction Kit.new()\nreturn setmetatable({}, Kit)\nend\nfunction Kit:act(player, thing)\nLINE\nend\nreturn Kit"),
    ("module that listens", "local Kit = require(game.ServerStorage.Kit)\nKit.listen(remote, function(player, sent)\nLINE\nend)", "sent", "local Kit = {}\nfunction Kit.listen(remote, work)\nremote.OnServerEvent:Connect(work)\nend\nreturn Kit"),
];

#[test]
fn a_message_is_followed_however_it_is_passed_on() {
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let (mut missed, mut false_alarms) = (Vec::new(), Vec::new());
    for &(rule, mistake, right) in SENT {
        for &(way, around, name, module) in MESSAGES {
            let finds = |line: &str| {
                let line = line.replace("VALUE", name);
                let start = "local remote, ask = game.ReplicatedStorage.Act, game.ReplicatedStorage.Ask\n";
                let main = format!("{start}{}", around.replace("LINE", &line));
                let kit = module.replace("LINE", &line);
                let mut scripts = vec![script(SERVER, main.as_str())];
                if !module.is_empty() {
                    scripts.push(script("ServerStorage.Kit", &kit));
                }
                check_with_all(&scripts, &[]).iter().any(|finding| finding.rule.name == rule)
            };
            let count = counts.entry(rule).or_default();
            count.1 += 1;
            if finds(mistake) {
                count.0 += 1;
            } else {
                missed.push(format!("{rule}\t{way}"));
            }
            if finds(right) {
                false_alarms.push(format!("{rule}\t{way}"));
            }
        }
    }
    println!("{}", missed.join("\n"));
    assert!(false_alarms.is_empty(), "{}", false_alarms.join("\n"));
    tell(&counts);
}
