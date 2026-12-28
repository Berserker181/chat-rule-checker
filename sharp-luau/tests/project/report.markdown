# Game check

3 problems in 2 scripts: 1 Hackable, 1 Maybe, 1 Tidy up

- "Packages" from the project file isn't there or isn't understood

## Hackable

**Players may be able to hit anyone, anywhere** (likely)  
The player's device chooses who gets hurt, and no distance check was found. A hacker can hit everyone in the server at once. On the server, check that the target is close enough and that the player isn't attacking too fast.

- `game/src/server/Shop.server.luau:5`: `target.Humanoid:TakeDamage(10)`

## Maybe

**Calls a function that doesn't exist** (look)  
Prices has no function called "cost", so this line stops the script with an error. Check the spelling, or add the function to the other script.

- `game/src/server/Shop.server.luau:8`: `print(Prices.cost("sword"))`

## Tidy up

**This can be written in a simpler way** (look)  
Nothing is wrong here. The shorter way does the same as far as I can check, and is easier to read. Change it if you like the shorter way better. Then playtest that part of your game.

- `game/src/shared/Prices.luau:4`: `if not (name == "sword") then` 'not \(name == "sword"\)' is the same as 'name \~= "sword"'
