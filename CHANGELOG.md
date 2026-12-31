# What's new

The version is in the plugin under **Help > Copy details for help**. Everything before 2.1.0 called itself 2.0.

## 2.4.0-dev (next version, not released yet)

- **Four checks now only say "Maybe":** player text without a filter, scrambled code, functions that don't exist, and "." mixed up with ":". In public projects they were wrong more often than right. They are counted apart: "3 problems, 2 maybe".
- **Finds more:** fields and functions that nothing in the whole game ever gives, as in `self._changed:Disconnect()` and `graph:GetNodes()`, a module that calls a function it doesn't have itself, and `self.draw()` where `draw` needs the object.
- **Much faster in some games:** scripts with thousands of fields on one line, very many `if`s or very many tables took far longer than their length. Of the slowest games, one now takes 1.2 seconds instead of 29, and one 1.8 instead of 13.
- **Finds modules that aren't there,** in projects on a disk: `require(Shared.ClientNetwork)` where the folder only has a `Network`, a module that is in another folder now, or a name with other capital letters. It says which name is meant, or where the module is. The same for a `require` of a folder, and for `Groups:IsInGroup()` if nobody loaded the module `Groups`. Packages, ignored files and what a script puts there itself are left out.
- **Finds more modules that aren't there:** one `Parent` too many or too few, as in `require(script.Parent.Parent.Config)`, also in folders to which other things may be added, if the way with one more or one less leads straight to a module. And packages: the checker reads which ones `wally.toml`, `pesde.toml` or `rotriever.toml` lists. So it tells you if a script looks for a package in the wrong place, as in `require(script.Janitor)`, or under a wrong name, as in `Packages.janitor` for `Packages.Janitor`.
- **Finds ways that only work in your own place:** a package that you make for others and that looks for itself or for what it needs at a fixed place, as in `require(ReplicatedStorage.Packages.Signal)`. In a game that gets it with Wally it is somewhere else. The checker tells you the way that works everywhere, such as `script.Parent.Signal`.
- **Finds more in scripts with `getfenv`, `setfenv` or `loadstring`,** as in many admin systems: names that only exist in another part of the script, a function with one letter wrong, as in `prit("Hi")`, and what text, table and math functions need. Names that somebody else can have put there are still left alone.
- **Finds more about things in the game:** calling, adding or looping over something that a folder holds, as in `for _, step in folder:GetChildren() do step() end`, and `remote:Connect(...)` on a remote that a script keeps in a variable.
- **Finds wrong properties for React, Roact, Fusion and Vide,** as in `createElement("TextLabel", { Color3 = red })`, and values that the property doesn't take.
- **New hint:** a value after `or` that is never used, as in `(count + 1) or 1` and `"Reason: " .. reason or "none"`. If `reason` is nil, the line stops before.
- **The same for a choice between fixed values,** as in `part.Name == ("Head" or "Torso")`, which only compares with `"Head"`, and `gui:FindFirstChild("Shop" and gui.Shop.Visible)`.
- **The same for other things,** in projects on a disk: `Assets.WeaponSounds.Fire:Clone()` where the folder is called `ItemSounds`, or `script.Parent.Events` where the events are in the script itself. It also finds a missing module now if its name stands as a text somewhere.
- **Finds more:** names that nothing makes, in a sum, a key, a loop or a call, as in `count += 1` without a `count`, and functions such as `string.trim` that a text doesn't have.
- **Finds more in modules:** a module that gives nothing back, a normal script that others try to `require`, a field that the module calculates with but nothing ever fills, and a class used as if it were one of its objects.
- **Finds more on the wrong side:** `OnClientInvoke` set by the server, or `LocalPlayer` used by it, if the script surely runs there.
- **Finds more:** a method handed over without its object, as in `event:Once(self.Destroy)`, methods called on plain lists, and properties that the things from `GetDescendants` don't have.
- **Finds more between functions:** a function that calls itself forever, as in `local function print(...) print(...) end`, `door.open(5)` instead of `door:open(5)`, the result of a method that never gives one, and functions that the things in a table don't have.
- **Fewer wrong text warnings:** the checker follows whom a text reaches. It says nothing if only the sender sees it, or if it is only used to look something up.
- **Fewer wrong errors:** functions that a framework outside the project gives to a module, libraries that a script only uses if they are there, objects of test libraries, functions tried inside a `pcall`, and loops over empty lists are no longer reported.
- **Corrected:** listeners of remotes that a script keeps in a table are heard.
- The program is about 1 MB larger, because the checker knows more.
- **Finds more:** fields that a class certainly doesn't have, if its own script makes all of its objects, names that a script itself sets as a global, and values that Luau's own functions can't take.
- **New hint:** a condition about a name that only exists in another place of the script, or that is spelled in another way there, as in `if humanoid then` outside of the function that gets the `humanoid`, or `if freemouse then` where the variable is called `freeMouse`. Such a name is always nil. The message about a name that a function uses inside of its own `local ... =` now says so.
- **Fewer wrong hints:** the fields of a class that is built on another one are no longer taken for misspelled ones, and neither are names such as `self.tileX` next to `self.tileY`.
- **New hints under "This line may not do what you meant":** `self._inital` where the script only sets `self._initial`, `self.__routes` where it is called `self._routes`, `self:UpdateKey()` where the function is called `updateKey`, and conditions with Enum items that are always true, as in `kind ~= Enum.KeyCode.A or kind ~= Enum.KeyCode.B`.
- **Fewer wrong errors:** functions that a script only uses after asking whether they are there, and scripts for other programs that run Luau.
- **Corrected:** a function that saves isn't taken for a save where it is only made, and a save that keeps the higher number is no longer reported as one that can wipe data.
- **Finds more names with one wrong letter:** in the fields of other modules, in the objects of other scripts' classes, and in Roblox's events, as in `remote.OnClientEvents:Connect(...)`. It also proposes the right one.
- **Unfiltered text is only reported if a player can have typed it and others can see it.**
- **Corrected:** joints, limits, amounts and messages that belong to the game itself are no longer reported, and a call behind a text of several lines no longer counts as a broken script.
- **Without a project file:** `sharp-luau check FOLDER` reads the scripts of a small folder together, so it also finds what is wrong between them. It also finds a `require` of a module that isn't in the folder, if one with nearly that name is there, or if the module is in another place of the folder. It only does so if the other ones lead somewhere, because many folders keep single scripts.
- **Corrected:** the panel still tells you if your settings hide a check about cheating that now only says "Maybe".
- **Finds more in lists:** the checker goes through a loop with up to 64 rounds one by one. So it knows what a list has after `for i = 1, 10 do list[i] = i end`, what `table.remove` leaves, and that a search such as `find(items, "moon")` gives nothing.
- **Finds more across scripts:** what is missing because a switch in another script is off, as in `if Config.Extra then sizes = Config.Sizes end` and then `sizes[1]`.
- **Finds more:** wrong values for Roblox's own properties and methods, such as a camera where `Raycast` needs RaycastParams, `event:FireClient(player.Name)`, or a text as the parent. This comes from Roblox's own list of 1,360 methods.
- **Finds more:** a text as the second value of `error`, as in `error("No such setting:", name)`, and `print` or `math.floor` without its brackets in a text or a calculation.
- **Corrected:** a list that a function gives back together with functions that fill it later, as in `return entries, function(entry) table.insert(entries, entry) end`, is no longer taken for an empty one.
- **Corrected:** a module's own `Connect`, as in `Net:Connect("opened", handler)`, is no longer taken for the one of an event.
- **Corrected:** `event -= handler` is no longer reported if the object could have a metatable that says what happens.
- **Corrected:** `by[k]={}end` without a space before `end` no longer leads to a wrong "This is nil".
- **Corrected:** in scripts close to Luau's limit of 200 locals, values such as `lshift(1, 19)` are no longer counted, because Luau works them out beforehand.
- **Corrected:** `function DataStore:GetAsync()` is no longer taken for a call that saves something.
- **Corrected:** a number such as `sound.start` is no longer taken for the script's own function `start`.
- **Corrected:** an own thing or table entry called `Chatted` is no longer taken for the chat event, a loop variable called `script` no longer for the script itself, and a module in a folder no longer for an asset number that has the same name.
- **Fewer wrong "Hidden code" warnings:** `getfenv` and `setfenv` only count as hidden code if a script really takes a function out without showing which one, or one that loads code. Unclear uses now say "Maybe": "Unclear which functions this uses". Reading a plain name with a type beside it, as in `(getfenv() :: any).task`, is no longer reported.
- **Corrected:** scrambled code is also shown in scripts with the name of a test, such as `Vaccine.spec`.
- **Corrected:** when a NumberValue or something like it changes, `Changed` gives its new value. The checker took it for a text if it didn't know what kind of thing it was, and said that comparing it with a number fails.
- **Corrected:** an own function called `loadstring`, as in `function Actions.loadstring()`, is no longer taken for hidden code.
- **Corrected:** the advice for an unknown name that several of Luau's libraries have, such as `create`, was a different one each time. Now it names them all.
- **Fewer wrong "February 2027" warnings:** code that already handles the new joints, the parts of a weapon or its handle, and the neck of an R6 avatar are no longer reported.
- **Eight more checks now only say "Maybe":** the player decides the amount, players can delete anything, players can take any item, avatars that change in February 2027, no one-minute limit, code pushed out of sight, nothing listens to this message, and a failed load that looks like a new player. In three measurements with new public games they were wrong too often. Nothing is hidden: they still say the same, further down in the list.
- **Corrected:** a remote that a script keeps under another name, as in `self.buyRemote = Events.Buy`, is no longer reported as one that nobody listens to.
- **Corrected:** an amount that can only be a few fixed numbers, as after `if amount ~= 1 and amount ~= 10 then return end`, no longer counts as decided by the player.
- **Corrected:** a loop that only the first call starts, as in `if not started then started = true ... end`, is no longer reported as one that piles up.
- **Corrected:** the checker also sees that a helper has a pcall if a script gives it a name of its own first: `local Try = Tools.Try`.
- **Corrected:** what the server tells a player's device through `OnClientEvent` no longer counts as something that a player sent.
- **Finds more:** the checker follows remotes, data stores, modules and the player through tables, functions, objects and other scripts, as in `Shared.Stores.Coins:GetAsync(id)` and `self.store:SetAsync(id, 1)`. Before, it only knew them under their own name.
- **Corrected:** a save inside a promise, as in `Promise.defer(function(resolve) ... end)`, is no longer reported as unprotected, because the promise catches the error.
- **Corrected:** a loop that waits with `coroutine.yield` under two other names is no longer reported as one that freezes the game.
- **Corrected:** the one-minute limit is for text that stays, such as names and signs. An own chat no longer needs it.
- **Corrected:** `xpcall` with a second function that says what counts after a failure is no longer reported as a load whose error is ignored.
- **Fewer wrong "February 2027" and "May 2027" warnings:** code that looks for bones next to joints is about the game's own creatures, and `self.PrefixText` is a field of the script's own.
- **Finds more:** functions, properties and Enum items that Roblox doesn't have, as in `RunService:GetPlayers()`, `part:GetPivot().CFrame` and `Enum.HttpMethod`, are now shown as "The script stops with an error here". They were found before, but only `sharp-luau check` told about them. Names that only Roblox's own scripts can use are still only shown there.
- **Finds more:** a failed load that gives the player the same start values as a new player, without anything that remembers the failure, is reported even if the script writes a message or looks at the result.
- **Finds more:** the checker knows a data store that a script gets inside a `pcall`, as in `local ok, store = pcall(function() return service:GetDataStore("Coins") end)`.
- **Corrected:** after `local target = ...` the checker lost what the player sent, because it read the next line as a part of the same value.
- **Finds more:** "Players can delete anything" also sees `data.model:Destroy()` and `local thing = sent`, if nothing asks who owns it.
- **Corrected:** if something from another script gets into a part or a camera, as in `camera.FieldOfView = Config.View`, the checker still knows what Roblox says about its other properties. Before, it lost sight of a mistake such as `mouse - camera.ViewportSize.X`.
- **Corrected:** when a module gets another name while it and others wait for each other to load, the warning about that no longer disappears until the next complete check.
- **Finds more:** a script with a dot in its name, such as `Shop.client.old` or `Shop.spec`, finds the modules next to it, and packages find each other over a folder such as `react@17.2.1`. In 396 public games about 2,000 more `require` lines lead to their module.
- **Corrected:** a module that another script fills, as in `Config[name] = one`, can have any function, so nothing says any more that one is missing.
- **Corrected:** `Set.forEach(self.waiting, tell)` is no longer reported as a "." that should be a ":", because the object is named in front.
- **More mistakes are found**, all of them corrected by developers in public projects: an item that an enum doesn't have, also when the enum is in a variable; a `Font` in a property that takes an `Enum.Font`; and `table.insert(list, string.gsub(...))`, which always fails.
- **Fewer wrong warnings:** names of keys and functions count as a choice, not as typed text.
- **Corrected in our interpreter:** a zero byte in the first text of `string.pack` ends it, as in Luau. Also corrected: too many calls inside the handler of an earlier "stack overflow", and the message of `string.packsize` for a letter with more than one byte.
- **Finds more:** calls of functions that nothing in the whole game has: misspelt ones such as `door:FindFirstChil("Lock")`, a dot instead of a colon as in `door.GetChildren()`, `Tools.sharpen()` and `self:sharpen()` when no script has a "sharpen", and the same for an object after `local door = Door.new()`.
- **Finds more:** the checker knows more about what other scripts give: that a function gives nothing, although it can't be run beforehand; that a value is a plain table, so calling, joining, comparing or calculating with it fails; and that `table.freeze` made a table that nobody can change.
- **Finds more:** a minus in front of a text that is no number, a text or a number where `table.insert`, `ipairs` and others need a table, and unknown properties of `Instance.new(kind)` with a class that is only known later.
- **Fewer wrong warnings:** names of states, menus, tabs, options and vehicles count as a choice, not as typed text. A remote that the caller of a function picks is no longer reported as one that nobody listens to. Code that also looks for a `WeldConstraint` is about models, not about the joints of avatars.
- **Finds more:** a function that starts by calling itself, as in `function Section:Destroy() Section:Destroy() end`, and a web request without its address, such as `RequestAsync({ url = link })` instead of `Url`.
- **Finds more:** the checker follows values further inside a script: into lists that a loop fills, tables that are copied, made with `table.create` or changed at a certain place, objects of a class and of the class behind it, and what a function gives for exactly these arguments.
- **Finds more:** it also follows them through several modules: a function that gives a part of another module's table, tables in tables that a function makes, objects of a class in another script, and two results that belong together.
- **Finds more:** a call that gives a function something it can't use, as in `Trees.new()` if `new` reads `area.left`. The checker reads what each function does with its values in every run, also in another script, and names the line of the call.
- **Finds more:** a method of Roblox that a script keeps in a variable and calls without its object, calculations with something that is never a number, and calling a table.
- **Corrected:** a service or class that is newer than the checker's list, such as `ProcessService`, can have any function.
- **Fewer wrong "February 2027" warnings:** the neck in a part called "Torso", which only the old avatars have, is also known if a variable stands for that part.
- **Fewer wrong "February 2027" warnings:** the checker follows where a body comes from. The figures of the game itself, copies of things in its storage, what has a tag of its own, and the parts that these get later are no longer taken for avatars, and neither is the part for R6 behind `else`. Scripts that do something else if there is no Motor6D, or that set the `Transform` of either kind of joint, are left alone too.
- **Fewer wrong "Uses an old chat feature" warnings:** a call that only runs in games with the old chat, also after an early `return` for the new one, or only if the new chat couldn't show the message.
- **Fewer wrong warnings about saving:** a failed load wipes nothing if the script only saves with `UpdateAsync` and goes on from what is there, and progress that is saved with every change needs no `BindToClose`.
- **Better advice:** a name whose declaration comes later in the same block is told so, even if another function has one with that name. The checker no longer proposes the script itself as the thing that it looks for, or a function such as `vector.angle` for `angle:map()`, and says "needs a module" where it said "needs a number".
- **Corrected:** `service.threadTask(function() remote:InvokeClient(player) end)` runs in a thread of its own, so nothing waits for the player.
- **Corrected:** in a module that both sides can use, one function with `LocalPlayer` no longer makes the others look as if they ran on the player's device.
- **Fewer wrong errors:** functions that only programs for running scripts in the games of others have, such as `writefile` and `game:HttpGet()`, are left alone if any script of the game asks whether one of them is there. And so is a script for the Lua of a computer, with `package.path`, that is switched off.
- **Fewer wrong errors in tests:** what only runs if something isn't what Roblox gives, as in `if typeof(signal) ~= "RBXScriptSignal" then signal:Fire() end`, is about a stand-in. And where a type says `any`, only a slip is told, not a method that Roblox's list doesn't have.
- **Corrected:** `(if isHidden then hidden else shown)[name] = door` fills one of two tables. The checker still took both for empty, and said that what comes from them is always nil.
- **Corrected:** in projects of Argon, a folder with a `.src.luau` or `.source.lua` is a module and no folder.
- **Corrected:** if several packages are in one repository, each one finds what its `wally.toml` lists beside its module.
- **Corrected:** a script inside a remote hears it with `script.Parent.OnServerEvent`.
- **Corrected:** `function Door.greet(self: Guest.Guest)` gets an object of another class, so the checker no longer looks for its fields in `Door`.
- **Finds more about what a script keeps:** `self.ready:Connect(...)` where the class always puts a `BindableEvent` there, which needs `.Event`, and a part used like a `CFrame` in a sum if the variable is only filled in another function. It also finds a property that gets the result of `table.insert`, which gives nothing. And `self.loop:Destroy()` where `loop` is a connection, which only has `Disconnect`.
- **New hint:** a comparison of items from two different Enums, as in `humanoid.RigType == Enum.RigType.R15`, which is always false. The right one is `Enum.HumanoidRigType.R15`.
- **Fewer wrong errors:** `Package.API / "name"` if the package isn't there to look at, and objects of the game's own that have a part inside and answer `IsA` for it.
- **Finds settings that a game may not change,** as in `workspace.StreamingEnabled = true` or `Lighting.Technology = ...`. Only Studio may, so the line stops the script. Scripts that try it inside a `pcall`, and plugins, are left alone.
- **Finds more wrong brackets,** as in `type(x == "table")`, `"now " .. (a or b and "on" or "off")`, `os.time - start`, and `tool and tool:IsA("Tool") or tool:IsA("Hat")` where the tool was searched for and can be missing.
- **Finds more mixed up calls:** `SetAttribute` where the result shows that `GetAttribute` is meant, `math.clamp(0, 1, value)`, a tween of `bar.Size` instead of `bar`, `door.FindFirstChild("Handle")` with a "." and `player:WaitForChild("Character")`, which waits forever.

## 2.3.0 (December 2026)

In short:

- There is an app for the Mac and a download for Linux.
- A new page, Project, shows where something is used and what a change would break. It can rename something in all scripts at once.
- You can hide or move a kind of problem in one part of a game, and write your own rules.
- It can measure a playtest and point out simpler ways to write code.
- Fewer false alarms, and quicker checks, above all on Windows.

Everything new that changes your scripts or measures your game is off at first. You find it in Settings.

### Downloads for Mac and Linux

- **There is an app for the Mac,** for both kinds of Mac. Open it, and it puts the plugin into Studio and goes on in the background, as on Windows. The first time, you have to allow it in System Settings > Privacy & Security, because it doesn't have Apple's signature. So far it was only tried on a Mac with an Intel chip, not on one with an Apple chip.
- **There is a download for Linux,** for Studio in Vinegar. It finds Studio's folder there and puts the plugin into it. The checker for the command line is in it too.

### Playtests (experimental, off at first)

- **Settings > Measure playtests** looks once per second at memory, objects, drawing, physics and traffic while you playtest. Afterwards the panel says what keeps growing, what is left behind and when it was slow, each with how it was measured, possible reasons, what to try and which tool of Roblox shows more. Studio's own memory grows by itself, so the memory of Studio and your game together is only shown and never called a problem, unless you set a limit for it.
- **What each new character, player or round leaves behind** is found by comparing after each of them: "1 more Sound after each new character". For rounds, press **Mark**, or name an attribute of Workspace that changes with each round.
- **If your code explains it, both are one entry.** A line that connects or creates something again and again is shown together with what the playtest saw.
- **Your own limits:** time per frame, memory, objects and draw calls. Without them nothing is called too much, because no number fits every game.
- **Your last playtest is compared with the one before:** what is new, solved or changed, or why the two can't be compared. Up to 8 summaries stay on your computer, without names of players or your code. "Forget my earlier playtests" deletes them.
- **Two buttons for a closer look** during a playtest: which script still holds objects that are no longer in the game, and which functions take the most time in 5 seconds. Each can make the game slower for a moment, so they only run when you press them.
- It says "keeps growing", not "leak": a store that fills up on purpose looks the same. A number that Studio doesn't give is shown as "not measured", never as 0.
- **Errors that didn't fit are counted.** A playtest with thousands of errors says how many were left out, and nothing is shown twice. This works without the setting.

### Rules for one game (all off at first)

- **Hide or move a kind of problem in one place:** "Hide it only here" under a problem works for one folder or for the whole game. The label stays the real one, and the list always says if something about hacking, hidden code or broken scripts is hidden.
- **Your own rules:** "every module in this folder has a function Start", "everything with the tag Shop has a price", "only Core may use the modules in Data". You write them as text, and [a page with eight examples](docs/rules.md) shows how. A rule can only look: it can't run or change anything.
- **Three profiles:** Beginner, Team and Strict. You see what each sets, and what you set yourself.
- **Limits for functions:** lines, blocks in blocks, parameters, and how hard they are to follow.
- **Describe a library** once, and the checker tells you when a script uses it in a wrong way.
- **Settings as text say what is wrong and in which line,** and show what would change before anything does. All of it can be undone. Settings copied from older versions still work.
- **For programmers: `sharp-luau game FOLDER` checks a whole Rojo project without Studio,** with the same settings. It writes text, JSON, Markdown or SARIF, can fail on the labels that you choose, and can leave out what an older report has already. It sends nothing anywhere.

### Look around your project

- **A new page, Project.** Search for a script, a function in a module, a folder, an attribute or a tag. The page shows what a script needs, what needs it, and every place where something is used. A click leads on, and another opens the script.
- **It says how sure it is:** used for certain, worked out from other lines, only possible, or can't be followed. Text that only looks alike is never listed.
- **What would a change break?** Delete something, move it, take a function out of a module or change its parameters: the checker tries it on a copy and lists what would fail. Nothing in your game changes.
- **Give something another name in all scripts at once** (off at first: **Settings > Offer to rename things in all scripts**). You see every place first. It is only offered if each place is certain. Otherwise the panel says why not. It is one step, for the panel's undo and for Studio's.
- **What nobody needs any more:** scripts without code, and modules that nothing we can see uses. If your scripts load modules by names that are only known while the game runs, it says that instead of guessing.
- **How your game develops** (off at first): a short summary of each day, with how many problems there were and which came, went or came back. It stays on your computer, and one button deletes it.
- **"This is wrong"** under a problem hides it, and remembers it. You can copy all of these as text to tell us. Nothing is sent by itself.
- **For programmers:** `sharp-luau uses PROJECT WHAT` and `sharp-luau tidy PROJECT` answer the same for a Rojo project without Studio.

### Simpler code (off at first)

- **With Settings > "Also show what I could tidy up", the panel also points out code that can be written in a simpler way:** `yes == true`, `not (a == b)`, an `if` with nothing in it but another `if`, both branches the same, `tostring` of a text, and `if a == b then return true end return false`.
- **Most of them can be changed for you.** You see the new text first, and undo works as for a fix. It is only offered if it does the same as far as the checker can tell. If not, the hint says why.
- **It never mixes with real problems:** it has its own buttons, and "Fix all" leaves it out. `--!nolint SimplerCode` at the top of a script turns it off there.
- For programmers: `sharp-luau check --tidy` shows the same, and `sharp-luau measure` lists the functions that are hardest to follow, with what was counted.

### Speed

- **On Windows, checks are faster:** about 18% for four public projects, and an edit in a game with 2,000 scripts takes 2.2 instead of 3.9 thousandths of a second in the checker. It uses Microsoft's memory allocator mimalloc now, which makes the program 0.3 MB larger.

### Checks

- **A first check of a large game takes about a tenth less time.** Values are still followed twice, once in each script and once in the whole game, but what was found out on the way isn't asked again.
- **A false alarm is gone:** after `local price, item = make()` and `item.name = "Sword"`, the checker could say that `item.name` is nil.
- **Fewer false alarms, after another look at 346 public projects:**
  - A player's value that goes through several functions before it is used is no longer reported: of 23 such warnings, only 1 was right.
  - `loadstring("return true")` hides nothing, and the bytes of a picture are not called scrambled code.
  - Joints of R6 avatars, and joints with names of your own, don't change in February 2027. `Chatted` is fine where the script asks for the old chat first.
  - `InvokeClient` in a thread of its own holds up nobody, also if its answer is used there.
  - Saves of made-up stores in tests, and saves that a request queue runs, need no `pcall` of their own.
  - `if not AUTHORIZED[player.UserId] then return end` counts as a check for staff, and `if PRICES[name] == nil then return end` as a list of names, also through a variable.
- **And after a look at 177 others:** `local Parts, Windows = Kit.Parts, Kit.Windows` gives the second name the second value, `{ ["pack"] = pack }` is a function called `pack`, and `if type(Kit.start) == "function" then` asks for it. `loadstring` that only looks whether a text is a program, and `getfenv` that only compares names, hide nothing. `pcall(gethui) and gethui()` is safe, and `...` may stand in the types of a function.
- **Three kinds of scripts no longer stop the checker:** encryption that is written out line by line used up all of the memory, and functions that call each other twice or a script with thousands of functions could take forever. They now take seconds.
- **Remotes in a table with names of their own** (`block = Remotes.get("BlockRequest")`) are no longer called remotes that nobody listens to.
- **The checker follows more code.** It now knows what a function does to variables around it, to tables it is given, and what it passes on to other functions. So it sees that `count` is nil after `reset()`.
- **`local ok, data = load()`:** after `if ok then` the checker knows which `data` belongs to it.
- **Functions of a class that is built on another class:** `wagon:sel()` is found if neither of the two classes has it, and also `self:sel()` in the class itself, if you probably meant `self:sell()`.
- One mistake in a function is one entry, no longer a second one for the line that calls it.
- **For programmers, `sharp-luau check` reads more of the types you write:** values that can be nil, missing fields, a wrong number of values, texts such as `"easy" | "hard"`, and types whose names are nearly right. These are warnings.
- **Fewer false alarms, checked on public projects:** nothing about joints that stay (doors, machines, R6 characters), files that only test something, lists of types, functions that only sound like Roblox's own, or modules from outside the game such as `@lune/fs`. Remotes that only staff can use, and names that pick one of the game's own things (`weaponName`, `slot`), are no longer called dangerous.
- **And fewer still:** functions that a script sets several at once (`Shop.buy, Shop.sell = buy, sell`), tools of an executor that a script first asks for, a picture kept as text, texts that only go back to the player who wrote them, text that was checked to be text where an amount is meant, the remotes of the library Red, and files with types for an editor.
- **Long scripts are no longer called broken by mistake.** Luau has room for 200 names at once in a function, but names with a fixed value and names that nothing uses any more take no room. The checker now counts like Luau does.
- **Quiet about more correct code:** a table that several modules fill with functions, objects that become another class after `Base.new()`, `super.constructor(self)`, a loop that waits with `local pause = task.wait`, and `task.wait` in a game with a module called `task`.
- **More mistakes are found:** calls that an object of a class doesn't have (`cart:sell()` after `local cart = Cart.new()`), a dot instead of a colon there, an endless loop that starts with every new character, a list joined to text, a failed load that only writes a message, a team named by a player, and a filter that writes down the time but never looks at it.
- **A script that joins very many texts in one line no longer keeps the checker busy for minutes.**

## 2.2.0 (2026-12-27)

The biggest update so far. In short:

- It finds more real mistakes and gives fewer false alarms, because it works out values and follows every path through the code.
- One cause is one entry in the list, and the list says what is new, what came back and what you solved.
- It tells you what it couldn't check.
- After an edit it checks only the scripts that the change can matter to, and large games need less time and memory.

Everything that changed:

- A script without its last `end` is told as "but the script ends here" instead of "got <eof>".
- **The list stays calm while you type.** A half written line no longer makes a "script is broken" entry flash up.
- **"Fix it" always shows the fix for the script as it is now**, and Cancel stops a check at once, also in the middle of it.
- **"What wasn't checked"** says in one line what the checker couldn't look into, such as code that is made while the game runs, modules from Roblox's website, or a module that isn't in the game. Press it to see the places. A game without problems but with such gaps says "No problems found in what could be checked".
- **Settings > Tidy up** also shows unused code, code that never runs, old functions and lines that look like a small mistake. It is off at first. These come last and don't count as problems.
- **Each kind of problem says how sure the checker is.** Its technical name is under "Technical details", and a long way through many scripts is folded.
- **Many places with one cause are one entry.** If the name `Config` is missing in 128 lines, or 20 scripts call the same wrong function, the list says so once, with a link to each place. "Show each one" opens them up. The headline counts causes too, such as "470 problems from 33 causes" in one public project.
- **A broken script comes first.** Problems that nobody can judge until it can be read again are held back, and its entry says how many. Hidden code is always shown.
- **The list says what happened since your last check:** 2 new, 1 came back, 3 solved, 1 changed. A problem that you solved and that returns, for example with Undo, says CAME BACK. A line that you only wrote differently says CHANGED. Renaming a script no longer makes its old problems new.
- **Two equal lines in one script are two problems.** Ignoring one no longer hides the other, and "Fix it" fixes the one that you pressed. What you ignored with an older version stays hidden.
- **"Fix it" can't trade one problem for another.** A fix is tried on the whole game first. If it would cause anything new, in its own script or in another one, nothing is changed and the plugin says what it would have caused and where.
- **A name leads to the right module.** With two modules called `Config`, the checker goes by the way that the script writes: `script.Parent.Config`, `game.ReplicatedStorage.Shared.Config`, `WaitForChild`, `FindFirstChild`, a name for a folder, or `require("./Config")`. If a script of that name is only somewhere else, it isn't taken for this one. If two are in the same place, nothing certain is said.
- **Modules inside of modules are followed:** `All.Shop.buy()` after `return { Shop = require(script.Shop) }`, functions that one module takes from another, what a `new` function makes, and simple classes that inherit from a class of another script.
- **"Players can delete anything in your game" stays quiet** when a function of another script has just made the thing that is deleted (`Instance.new`, `:Clone()`).
- **One script that listens to unknown remotes no longer silences the rest.** A loop over the remotes in `Remotes.Shop` can hear these, and no others. So a message that nobody hears is found in more games.
- **Types of other scripts count.** `amount: Types.Amount` is a number if the script `Types` exports it as one.
- **New, and off at first: names that aren't in the game.** `workspace.Door.Handel` is shown while the door has no `Handel`, with "Did you mean "Handle"?". Turn it on in **Settings > Find more mistakes**.
- **`export local`, `export const` and `export function`,** new in a beta of Studio, are understood. A script with them was called broken.
- **Wrong types are found** that Studio refuses too, such as `{ number, string }`, `A & B | C` without brackets, or a comma after the last type in `Map<string,>`.
- **A check has to be on every path.** A check that only runs in one branch, or before the value changes, no longer counts for the dangerous line below.
- **Frozen loops are judged by what can really happen.** A loop is only called a freeze if it never waits and never ends. If it calls something the checker can't see, nothing is claimed.
- **More certain mistakes:** a value that is nil on every path to the line that uses it.
- **Fewer false alarms about unfiltered text.** A name that the game looked up first (`if not Items[id] then return end`) is no longer called text that a player typed, also when a function of another script does the check. What a function gives back only counts as the player's text if the text can come out of it. In 50 public projects 6 of 18 reports are left.
- **What the server knows about a player is no longer taken for something the player sent.** After `local state = states[player]`, the first value in `actions[name](state, amount)` is the server's own. The amount still counts as the player's.
- **"Players can delete anything in your game" now asks you to look** instead of calling it likely: in public games it was mostly about things that the server had just made.
- **No warning about the new avatar joints** if the same function already looks for AnimationConstraint too, or if the joint has a name that only R6 avatars know, such as "Right Shoulder". The warning now says "likely" instead of "sure", because a game's own models also have such joints.
- **The checker knows more about Roblox's own objects:** who is in the list that `GetPlayers` gives, what an event passes on, what a property holds, and the class after `if part:IsA("BasePart") then`. So `player:Kik()` in such a loop is found.
- **Fewer false hints about new things.** The names now come from two official lists of Roblox that are compared. Things that its documentation leaves out, such as `Enum.FontWeight`, are no longer called unknown.
- **Types that you write are used.** `sharp-luau check` compares a script with its own types, such as `price: number`, and gives hints. It is no complete type checker: Studio's script analysis has that. And in a game check a type is no longer taken for code.
- **Mistakes show their reasons.** Below a line that can't work, the panel lists the lines that lead to it: "because of line 3: 'price' is nil from here on". Each one opens the script there, and they are in the report and the question for an AI too.
- **The checker works out values:** numbers, texts, what is in a table, and what a function gets and returns. That finds mistakes such as `Items.Bow.Name` where a bow has no name, and ends false alarms in code that never runs.
- **New, and still an experiment: the checker works out safe calculations.** Small pieces such as `string.upper("axe")`, or a function that only calculates, run in the checker's own Luau interpreter, closed off from everything. Your scripts never run.
- **Values from other scripts count.** If `Config.Items` has no `Bow`, then `Config.Items.Bow.Price` is shown in every script that uses it, and goes away as soon as you correct one of the two.
- **Settings > Find more mistakes** turns this off, or chooses between Fast, Balanced and Deep.
- **Fixed:** in a module whose table contains itself (`M.Me = M`), a change through `M.Me.Speed` now counts as a change of `M.Speed`.
- **Joints with a name of your own** no longer give the warning about the new avatars of 2027. Neither do scripts that go by the names of R6 joints, which stay as they are.
- **A load that is checked in another function** no longer counts as never checked.
- **Two new hints for `sharp-luau check`:** `ImplicitReturn` (a function returns something on one path and nothing on another) and `ImpossibleCondition` (the answer is always the same).
- **Two variables with the same name** are no longer mixed up. A parameter called `shop` isn't the module of that name, and of two functions called `give` the right one is followed. That finds problems that were missed, and ends some false alarms.
- **Much quicker after an edit.** The program remembers what it learned, and checks only the scripts that a change can matter to.
- **Large games are checked quicker, with less memory.** Scripts with thousands of event handlers no longer take many times as long, and a game of 10,000 scripts takes 40% less memory.
- **Fixed:** whoever went on typing during the very first check of a large game could get an error instead of findings.
- **Fixed:** in the very largest games every edit led to a complete check, which took seconds.
- **Fixed:** on Linux the program could crash, very rarely, when a check ended.
- **`sharp-luau serve --timings`** shows where the time and the memory of each check go. For whoever works on the checker, or has a game that takes long.
- **Our Luau interpreter is closer to Luau** (`sharp-luau run`, and the safe calculations). A new test runs random programs in both. It led to corrections for functions that change a variable in the middle of a calculation, line numbers of errors in code over several lines, `coroutine.finally`, `ipairs` with `__index`, and some error messages.
- **An option for whoever builds the program:** `--features ulua` adds the parser of Ulua as a second opinion on broken scripts. The download doesn't have it.
- **For the tests only:** the crate `cap` 0.1.2 (MIT OR Apache-2.0) counts what the program asks for, because our own code has no `unsafe` to do that. It isn't in the program.
- **A script that stops in the middle** is shown where its code ends. An empty line or a comment below no longer makes it a new problem.
- **Several Studio windows at once** no longer mix, and neither do their playtests.
- **Two scripts with the same name** in one place stay two scripts.
- **The checker knows when a script runs:** its kind, where it is, and whether it's switched off.

## 2.1.0 (2026-12-25)

The first release with a number of its own. Compared with the first version on GitHub:

- **A new panel** in Studio's own light or dark colours, with pages for problems, settings and help.
- **The list updates by itself** while you work, and warns you when a model you add has hidden code.
- **Playtests count too:** errors and wrong spawns from a playtest are added to the list.
- **Search and filters,** and you can save a search.
- **Fix all** problems that have a simple fix. Undo takes everything back, also with Ctrl+Z in Studio.
- **Each fix is checked first.** It isn't offered if it would leave the problem, cause another one or break the script.
- **Newer Luau** such as `if local` is understood.
- **A real version number,** so a bug report says which version you have.
