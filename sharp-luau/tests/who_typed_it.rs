//! A text of one player that others see has to be filtered. That is only said if somebody can type the text, if it gets
//! to others, and if no filter is on the way. Each kind of that has its own small game here, next to one that looks the
//! same and is fine.

use sharp_luau::game::side::Runs;
use sharp_luau::game::{check, Script};

/// Stands in front of each script, on its first line.
const START: &str = "local Remotes = game:GetService('ReplicatedStorage'):WaitForChild('Remotes') ";
const SERVER: &str = "ServerScriptService.Server";
const CLIENT: &str = "StarterPlayer.StarterPlayerScripts.Client";

fn script<'a>(path: &'a str, source: &'a str) -> Script<'a> {
    let class = match path {
        SERVER => "Script",
        CLIENT => "LocalScript",
        _ => "ModuleScript",
    };
    let runs = Runs::new(class, None, Some(true), path.split('.').next());
    Script { name: path.rsplit('.').next(), path: Some(path), source, runs }
}

/// The lines of the first script with text that isn't filtered.
fn unfiltered(scripts: &[(&str, &str)]) -> Vec<u32> {
    let sources: Vec<String> = scripts.iter().map(|(_, source)| format!("{START}{source}")).collect();
    let scripts: Vec<Script> = scripts.iter().zip(&sources).map(|((path, _), source)| script(path, source)).collect();
    let all = check(&scripts, &[]);
    let texts = all.iter().filter(|found| found.rule.name == "unfiltered-text" && found.place.script == 0);
    texts.map(|found| found.place.line).collect()
}

/// Everybody sees what this gets.
const SIGN: &str = "Remotes.Say.OnServerEvent:Connect(function(player, words)
	if typeof(words) ~= 'string' then return end
	workspace.Sign.Label.Text = words
end)";

/// Whether the sign is reported if the client does this.
fn is_typed(client: &str) -> bool {
    match unfiltered(&[(SERVER, SIGN), (CLIENT, client)])[..] {
        [] => false,
        [3] => true,
        ref other => panic!("{other:?}"),
    }
}

#[test]
fn the_text_of_a_box_is_typed() {
    for client in [
        "Remotes.Say:FireServer(script.Parent.Box.Text)",
        "local box = script.Parent.Box box.FocusLost:Connect(function() Remotes.Say:FireServer(box.Text) end)",
        "local words = script.Parent.Box.Text:gsub('%s+', ' ') Remotes.Say:FireServer(words)",
        "local say = Remotes:WaitForChild('Say') say:FireServer(string.sub(script.Parent.Box.Text, 1, 20))",
        "local text = '' script.Parent.Box.Changed:Connect(function() text = script.Parent.Box.Text end) Remotes.Say:FireServer(text)",
        "local function send(what) Remotes.Say:FireServer(what) end send(script.Parent.Box.Text)",
        "local function get() return script.Parent.Box.Text end Remotes.Say:FireServer(get())",
        "local UI = {} function UI.send(what) Remotes.Say:FireServer(what) end UI.send(script.Parent.Box.Text)",
        "local UI = {} function UI:send(what) Remotes.Say:FireServer(what) end UI:send(script.Parent.Box.Text)",
        "local Remote = {} function Remote:Ask(what) return Remotes.Say:FireServer(what) end Remote:Ask(script.Parent.Box.Text)",
        "Remotes.Say:FireServer('Rookie') script.Parent.Go.Activated:Connect(function() Remotes.Say:FireServer(script.Parent.Box.Text) end)",
    ] {
        assert!(is_typed(client), "{client}");
    }
}

#[test]
fn what_somebody_says_in_the_chat_is_typed() {
    let say = "game.Players.LocalPlayer.Chatted:Connect(function(line) Remotes.Say:FireServer(line) end)";
    assert!(is_typed(say));
}

#[test]
fn what_the_game_wrote_is_not() {
    for client in [
        "Remotes.Say:FireServer(script.Parent.Name)",
        "for _, pet in script.Pets:GetChildren() do pet.Activated:Connect(function() Remotes.Say:FireServer(pet.Name) end) end",
        "local ALL = { 'Rookie', 'Boss' } for _, one in ipairs(ALL) do script.Parent[one].Activated:Connect(function() Remotes.Say:FireServer(one) end) end",
        "local ALL = { red = 'Red', blue = 'Blue' } local function pick(is_red) Remotes.Say:FireServer(is_red and ALL.red or ALL.blue) end",
        "Remotes.Say:FireServer(tostring(math.random(1, 6)))",
        "Remotes.Say:FireServer(tonumber(script.Parent.Box.Text))",
        "Remotes.Say:FireServer(Enum.KeyCode.E.Name)",
    ] {
        assert!(!is_typed(client), "{client}");
    }
}

/// If nobody can say what the client sends, its names count.
#[test]
fn a_text_that_nobody_can_follow_goes_by_its_name() {
    let with = |module: &str, client: &str| {
        unfiltered(&[(SERVER, SIGN), ("ReplicatedStorage.Input", module), (CLIENT, client)]).len()
    };
    let module = "local Input = {} function Input.get() return Input.last end return Input";
    let client = |name: &str| {
        format!("local Input = require(game.ReplicatedStorage.Input) local {name} = Input.get() Remotes.Say:FireServer({name})")
    };
    assert_eq!(with(module, &client("message")), 1);
    assert_eq!(with(module, &client("selected")), 0);
}

/// Without a client, only the server can say what it is, and there it is called a text or typed as one.
#[test]
fn a_server_without_its_clients_is_checked_as_well() {
    assert_eq!(unfiltered(&[(SERVER, SIGN)]), [3]);
    let other = "Remotes.Buy:FireServer(1)";
    assert_eq!(unfiltered(&[(SERVER, SIGN), (CLIENT, other)]), [3]);
}

/// A remote that goes to a function of the client, so that nobody can say what it is sent.
#[test]
fn a_remote_that_somebody_else_sends_through_goes_by_the_names_of_the_server() {
    let client = "local send = require(game.ReplicatedStorage.Send) send(Remotes.Say, 5) Remotes.Buy:FireServer(1)";
    let server = |name: &str| SIGN.replace("words", name);
    assert_eq!(unfiltered(&[(SERVER, &server("message")), (CLIENT, client)]), [3]);
    assert_eq!(unfiltered(&[(SERVER, &server("given")), (CLIENT, client)]), []);
}

const CLAN: &str = "Remotes.Clan.OnServerEvent:Connect(function(player, action, data)
	if action == 'Create' then
		workspace.Board.Clan.Text = data.name
	elseif action == 'Join' then
		workspace.Board.Joined.Text = data.name
	end
end)";

#[test]
fn each_action_has_its_own_messages() {
    let client = "Remotes.Clan:FireServer('Create', { name = script.Parent.Box.Text })
	for _, clan in script.Clans:GetChildren() do Remotes.Clan:FireServer('Join', { name = clan.Name }) end";
    assert_eq!(unfiltered(&[(SERVER, CLAN), (CLIENT, client)]), [3]);
    let handlers = "local handlers = {}
	function handlers.Create(player, data)
		workspace.Board.Clan.Text = data.name
	end
	function handlers.Join(player, data)
		workspace.Board.Joined.Text = data.name
	end
	Remotes.Clan.OnServerEvent:Connect(function(player, action, data)
		local handler = handlers[action]
		if handler then handler(player, data) end
	end)";
    assert_eq!(unfiltered(&[(SERVER, handlers), (CLIENT, client)]), [3]);
}

#[test]
fn each_field_of_a_message_counts_for_itself() {
    let board = "local Board = {}
	function Board.show(data)
		workspace.Board.Kind.Text = data.kind_label
		workspace.Board.Title.Text = data.title
	end
	return Board";
    let server = "local Board = require(game.ServerStorage.Board)
	Remotes.Post.OnServerEvent:Connect(function(player, data)
		Board.show(data)
	end)";
    let sends =
        |title: &str| format!("Remotes.Post:FireServer({{ kind_label = script.Parent.Name, title = {title} }})");
    let found = |title: &str| unfiltered(&[(SERVER, server), ("ServerStorage.Board", board), (CLIENT, &sends(title))]);
    assert_eq!(found("script.Parent.Box.Text"), [3]);
    assert_eq!(found("script.Parent.Title.Name"), []);
}

/// The server keeps it, and another of its scripts shows it to everybody.
#[test]
fn what_the_server_keeps_is_followed_to_its_own_scripts() {
    let server = "local Data = require(game.ServerStorage.Data)
	Remotes.Set.OnServerEvent:Connect(function(player, text)
		Data.pets.motto = text
	end)";
    let data = "return { pets = {} }";
    let shows = "local Data = require(game.ServerStorage.Data)
	return function() workspace.Sign.Label.Text = Data.pets.motto end";
    let client = "Remotes.Set:FireServer(script.Parent.Box.Text)";
    let data = ("ServerStorage.Data", data);
    assert_eq!(unfiltered(&[(SERVER, server), data, ("ServerStorage.Signs", shows), (CLIENT, client)]), [3]);
    // The computer of a player doesn't have the table of the server.
    let client =
        format!("{client} local Data = require(game.ReplicatedStorage.Mine) script.Parent.Own.Text = Data.pets.motto");
    assert_eq!(unfiltered(&[(SERVER, server), data, (CLIENT, &client)]), []);
}

const NOTIFY: &str = "local IS_SERVER = game:GetService('RunService'):IsServer()
	local Notify = {}
	local function show(text) script.Label.Text = text end
	function Notify.one(...)
		if IS_SERVER then
			local player, text = ...
			Remotes.Show:FireClient(player, text)
			return
		end
		show(...)
	end
	function Notify.all(text)
		if IS_SERVER then
			Remotes.Show:FireAllClients(text)
			return
		end
		show(text)
	end
	return Notify";

/// A module for both sides has code that the server never gets to.
#[test]
fn only_the_half_of_the_server_counts() {
    let found = |call: &str| {
        let server = format!(
            "local Notify = require(game.ReplicatedStorage.Notify)
	Remotes.Talk.OnServerEvent:Connect(function(player, message)
		{call}
	end)"
        );
        unfiltered(&[(SERVER, &server), ("ReplicatedStorage.Notify", NOTIFY)])
    };
    assert_eq!(found("Notify.all(message)"), [3]);
    assert_eq!(found("Notify.one(player, message)"), []);
}

const FILTER: &str = "local Filter = {}
	function Filter.clean(player, text)
		return game:GetService('TextService'):FilterStringAsync(text, player.UserId):GetNonChatStringForBroadcastAsync()
	end
	function Filter.shorten(player, text)
		return string.sub(text, 1, 20)
	end
	return Filter";

#[test]
fn a_filter_that_pcall_runs_filters() {
    let found = |call: &str| {
        let server = format!(
            "local Filter = require(game.ServerStorage.Filter)
	Remotes.Say.OnServerEvent:Connect(function(player, message)
		local ok, shown = {call}
		if ok then workspace.Sign.Label.Text = shown end
	end)"
        );
        unfiltered(&[(SERVER, &server), ("ServerStorage.Filter", FILTER)])
    };
    assert_eq!(found("pcall(Filter.clean, player, message)"), []);
    assert_eq!(found("pcall(function() return Filter.clean(player, message) end)"), []);
    assert_eq!(found("pcall(Filter.shorten, player, message)"), [4]);
    assert_eq!(found("pcall(string.upper, message)"), [4]);
}

/// The table for a website isn't the one that a sign reads from, only because both have a field with the same name.
#[test]
fn a_table_for_a_website_stays_there() {
    let found = |keeps: &str| {
        let server = format!(
            "local Http = game:GetService('HttpService') local all = {{}}
	Remotes.Report.OnServerEvent:Connect(function(player, message)
		local body = {{ motto = message }}
		{keeps}
	end)
	game.Players.PlayerAdded:Connect(function(player) workspace.Sign.Label.Text = all[player].motto end)"
        );
        unfiltered(&[(SERVER, &server)])
    };
    assert_eq!(found("Http:PostAsync('https://example.com', Http:JSONEncode(body))"), []);
    assert_eq!(found("all[player] = body"), [3]);
}

/// Two functions can each have a list with the same name.
#[test]
fn a_list_of_one_function_is_not_the_one_of_another_script() {
    let texts = "local Texts = {} function Texts.join(all) local parts = {} for _, one in all do table.insert(parts, one) end return table.concat(parts) end return Texts";
    let server = "local Texts = require(game.ServerStorage.Texts)
	Remotes.Log.OnServerEvent:Connect(function(player, text)
		local parts = {} table.insert(parts, text) print(#parts)
	end)
	workspace.Sign.Label.Text = Texts.join({ 'a', 'b' })";
    assert_eq!(unfiltered(&[(SERVER, server), ("ServerStorage.Texts", texts)]), []);
}

/// `focus` is a part of the world here, and the text is only used to look for a player.
#[test]
fn an_object_is_no_text() {
    let server = |shown: &str| {
        format!(
            "Remotes.Focus.OnServerEvent:Connect(function(player, message)
		if typeof(message) == 'Instance' then
			Remotes.Show:FireAllClients({{ part = message }})
		else
			{shown}
		end
	end)"
        )
    };
    assert_eq!(unfiltered(&[(SERVER, &server("print(message)"))]), []);
    assert_eq!(unfiltered(&[(SERVER, &server("Remotes.Show:FireAllClients({ text = message })"))]), [5]);
}
