# Game check

3 problems in 2 scripts: 1 Hackable, 1 Maybe, 1 Tidy up

- "Packages" from the project file isn't there or isn't understood

## Hackable

**The player decides the amount** (likely)  
The amount comes from the player's device. A hacker can change it and give themselves any amount they like. Let the server decide the amount. For example, have the player send the item's name, then look up its price on the server. If the player must send a number, check that it's between sensible limits and that math.isfinite\(number\) is true.

- `game/src/server/Shop.server.luau:5`: `player.leaderstats.Coins.Value += amount`

## Maybe

**Calls a function that doesn't exist** (look)  
Prices has no function called "cost", so this line stops the script with an error. Check the spelling, or add the function to the other script.

- `game/src/server/Shop.server.luau:8`: `print(Prices.cost("sword"))`

## Tidy up

**This can be written in a simpler way** (look)  
Nothing is wrong here. The shorter way does the same as far as I can check, and is easier to read. Change it if you like the shorter way better. Then playtest that part of your game.

- `game/src/shared/Prices.luau:4`: `if not (name == "sword") then` 'not \(name == "sword"\)' is the same as 'name \~= "sword"'
