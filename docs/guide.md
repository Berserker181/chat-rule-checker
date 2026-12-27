# Guide

[Back to the front page](../README.md)

1. [Check your first game](#check-your-first-game)
2. [Work faster in a big game](#work-faster-in-a-big-game)
3. [Examples](#examples)

## Check your first game

<p align="center"><img src="checker-steps.svg" alt="Seven steps: click, read, send, check, read the list, fix, then playtest and check again"></p>

**1. Open your game.** If Studio was open while you installed, close it and open it again first. The plugin only appears once a game is open, not on Studio's start page.

**2. Click Check game.** It is in the **Plugins** tab, in the row with Home and Model. A panel opens.

**3. Click Check my game.** If Studio asks whether the plugin may connect to `localhost`, allow it. That is your own computer: it's how the plugin reaches the checker.

<p align="center"><img src="panel.png" alt="The plugin's panel with a list of problems in a test game"></p>

**4. Read the list.** Each problem has a label, the reason it matters, and what to do. Click a place to open the script at the right line.

**5. Fix it.** Under each problem you'll find:

- **Fix it:** shows the change, then applies it if you agree. It only appears when the fix is simple enough to make reliably.
- **Ask your AI:** writes a message about the problem that you can paste into any AI. It includes about 30 lines of your code.
- **Ignore:** hides something you've looked at and know is fine. You can show ignored items again at any time.

**6. Playtest.** Do this after every fix. When you stop the playtest, errors and wrong spawns from it are added to the list. After you restart your computer, open `ChatRuleChecker.exe` again first.

## Work faster in a big game

| You want to | Do this |
|---|---|
| See only some problems | Click **Security**, **Roblox rules** or **Broken things**, a label, **New**, **Can be fixed** or **Open script** |
| Search | Type words from a problem, a script's name or code. `-shop` leaves out everything with "shop", and `"wait for"` keeps words together |
| Keep a search | Click **Save this search**. You find it again under **More filters** |
| Check a part of the game | Select it in the Explorer, then tick **Only what is selected in the Explorer** |
| Fix many problems at once | Click **Fix all**. You can stop halfway, and undo everything in one step |
| Take a fix back | Click **Undo last fix**, or press Ctrl+Z in Studio |
| Stop seeing a kind of problem | Click **Turn this check off** under it. **Settings** has a link to turn it on again |
| Make the text bigger | **Settings > Text size**. The panel's colours follow Studio's own light or dark theme |
| Find more mistakes, or save time | **Settings > Find more mistakes** (an experiment). It works out safe calculations, and never runs your scripts |
| Find names that aren't there | **Settings > Look for names that aren't in the game**. It tells you about `workspace.Door.Handel` while the door only has a `Handle` |
| Know what a button does | Rest the mouse on it. **Help** explains the labels and the search |
| Work with keys | Choose your own in **File > Customize Shortcuts**: check, search, next and previous problem, undo and redo |
| Use the same settings on another computer | **Settings > Copy my settings**, then paste them there. You see first what would change |
| Hide a kind of problem in one folder only | Click **Hide it only here** under it, and choose the folder |
| See where something is used | Open the page **Project** and search for it, or click on a name in a script and press **What my cursor is on** |
| Know what breaks before you change something | Open it on the page **Project**, and choose under **What would a change do?**. It is tried on a copy |
| Give something another name in all scripts | Turn on **Settings > Offer to rename things in all scripts**, then choose **Another name** on the page **Project** |
| Tell us that a problem is none | Click **This is wrong** under it. The page **Project** copies all of these as text |
| Set limits, or write rules of your own for a game | **Settings > Rules for this game**, and [this page](rules.md) with examples |

If the checker program stops, nothing in your game is lost: undo still works, and the list catches up when the program is back.

## Examples

These are real results for small scripts.

### Free money for hackers

```lua
-- ShopRemote
game.ReplicatedStorage.Reward.OnServerEvent:Connect(function(player, amount)
	ShopService.reward(player, amount)
end)

-- ShopService
function ShopService.reward(player, amount)
	player.leaderstats.Coins.Value += amount
end
```

> **Hackable: The player decides the amount**<br>
> The amount comes from the player's device. A hacker can change it and give themselves any amount they like.<br>
> **What to do:** Let the server decide the amount. For example, have the player send the item's name, then look up its price on the server.

It also shows the route from the player to the damage, through both scripts.

### A free model with hidden code

```lua
local handle = script.Parent.Handle
require(1234567890)()
```

> **Hidden code: Runs code you can't see here**<br>
> This line can load or run code that isn't in your game's scripts. Free models use this to hide back doors. Some admin tools also do it on purpose.<br>
> **What to do:** If you didn't add this yourself, or don't know who made it, remove the script or the model it came with. Then test your game.

### A broken script

```lua
local door = script.Parent
if door.Locked.Value then
	print("locked")
```

> **Bug: This script is broken**<br>
> Roblox can't read this script, so none of it runs.<br>
> Expected 'end' (to close 'if' at line 2)

### Text that breaks Roblox's rules

```lua
game.ReplicatedStorage.NamePet.OnServerEvent:Connect(function(player, petName)
	local pet = workspace.Pets[player.Name]
	pet.Label.Text = petName
end)
```

> **Fix this: Player text is shown without a filter**<br>
> Text a player typed reaches other players here, and this code doesn't filter it first. Roblox's rules require a filter.<br>
> **Fix it** can add the filter for you.

### A loop that freezes the game

```lua
while true do
	script.Parent.CFrame *= CFrame.Angles(0, 1, 0)
end
```

> **Bug: Loop that never pauses**<br>
> This loop runs forever and no pause was found in it, so it can freeze the game or be stopped by Roblox.<br>
> **Fix it** can add the pause for you.
