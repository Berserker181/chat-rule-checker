--- a number that is a text
local price: number = "five"
return price
--- a text that is a number
local name: string = 5
return name
--- a yes or no
local open: boolean = "yes"
return open
--- a value that fits
local price: number, name: string, open: boolean = 5, "five", true
return price, name, open
--- an optional value that is there
local function show(name: string?)
	if name then
		return name:upper()
	end
	return "nobody"
end
return show("a"), show(nil), show()
--- an optional value that may be missing
local function show(name: string?)
	return name:upper()
end
return show
--- an optional value of another type
local function show(name: string?)
	return name
end
return show(5)
--- a union that fits
local function show(id: number | string)
	return id
end
return show(5), show("five")
--- a union that doesn't fit
local function show(id: number | string)
	return id
end
return show(true)
--- a union after a question
local function show(id: number | string)
	if type(id) == "number" then
		return id + 1
	end
	return id:upper()
end
return show(5)
--- a union before a question
local function show(id: number | string)
	return id:upper()
end
return show(5)
--- a field with a mistake in its name
type Item = { Name: string, Price: number }
local function cost(item: Item)
	return item.Prise
end
return cost
--- a field that isn't there
type Item = { Name: string, Price: number }
local function cost(item: Item)
	return item.Weight
end
return cost
--- a field that can be missing
type Item = { Name: string, Price: number? }
local function cost(item: Item)
	return item.Price or 0
end
return cost({ Name = "Bow" })
--- a table without a field
type Item = { Name: string, Price: number }
local bow: Item = { Name = "Bow" }
return bow
--- a table with a wrong field
type Item = { Name: string, Price: number }
local bow: Item = { Name = "Bow", Price = "five" }
return bow
--- a field that gets a wrong value
type Item = { Name: string, Price: number }
local function change(item: Item)
	item.Price = "five"
end
return change
--- a list
local prices: { number } = { 1, 2, 3 }
for _, price in prices do
	print(price + 1)
end
return prices
--- a list with something else
local prices: { number } = { 1, "two", 3 }
return prices
--- what a loop gives
local names: { string } = { "a", "b" }
for _, name in names do
	print(name.Price.Value)
end
return names
--- a table by names
type Prices = { [string]: number }
local prices: Prices = {}
prices.Bow = 5
return prices.Sword + 1
--- a function that gets a wrong value
local function double(n: number): number
	return n * 2
end
return double(true)
--- a function that gets a text with a number
local function double(n: number): number
	return n * 2
end
return double("5")
--- a function that gets too few values
local function add(a: number, b: number): number
	return a + b
end
return add(1)
--- a function that gets too many values
local function add(a: number, b: number): number
	return a + b
end
return add(1, 2, 3)
--- a function that gives back something else
local function name(): string
	return 5
end
return name
--- a function that gives back nothing at the end
local function name(is: boolean): string
	if is then
		return "yes"
	end
end
return name
--- several values
local function both(): (number, string)
	return 1, "one"
end
local n, s = both()
return n + 1, s:upper()
--- the second of several values
local function both(): (number, boolean)
	return 1, true
end
local n, s = both()
return n, s:upper()
--- too few of several values
local function both(): (number, string)
	return 1
end
return both
--- a function as a value
local function twice(f: (number) -> number, n: number)
	return f(f(n))
end
return twice(function(n) return n + 1 end, 5)
--- a function that isn't one
local function twice(f: (number) -> number, n: number)
	return f(f(n))
end
return twice(5, 5)
--- what a function type gives back
local function use(get: () -> boolean)
	return get() + 1
end
return use
--- any number of values
local function sum(...: number): number
	local all = 0
	for _, n in { ... } do
		all += n
	end
	return all
end
return sum(1, 2, "three" :: any)
--- any number of values with a wrong one
local function sum(...: number): number
	return select("#", ...)
end
return sum(1, 2, true)
--- a generic list
local function first<T>(list: { T }): T
	return list[1]
end
local n = first({ 1, 2 })
return n + 1
--- a generic table
type Box<T> = { Value: T }
local function open(box: Box<boolean>)
	return box.Value + 1
end
return open
--- a table that is two types at once
type Named = { Name: string }
type Priced = { Price: number }
local function show(item: Named & Priced)
	return item.Name:upper(), item.Price + 1
end
return show
--- a wrong use of two types at once
type Named = { Name: string }
type Priced = { Price: boolean }
local function show(item: Named & Priced)
	return item.Price + 1
end
return show
--- one of a few texts
type Mode = "easy" | "hard"
local mode: Mode = "easy"
return mode
--- none of a few texts
type Mode = "easy" | "hard"
local mode: Mode = "middle"
return mode
--- a cast to anything
local n = ("5" :: any) :: number
return n + 1
--- a cast that can't be
local n = "5" :: number
return n
--- a value of any type
local function use(x: any)
	return x.Anything:Goes() + 1
end
return use
--- a value of an unknown type
local function use(x: unknown)
	return x.Anything
end
return use
--- an exported type
export type Item = { Name: string }
local Items = {}
function Items.new(name: string): Item
	return { Name = name }
end
return Items.new("Bow").Name:upper()
--- an exported function that is used wrongly
local Items = {}
function Items.new(name: string, price: number)
	return { Name = name, Price = price }
end
return Items.new("Bow", true)
--- a method that is used wrongly
local Items = {}
Items.__index = Items
function Items:take(count: number)
	return count
end
return Items:take(true)
--- an object with methods
local Bow = {}
Bow.__index = Bow
type Bow = typeof(setmetatable({} :: { Arrows: number }, Bow))
function Bow.new(): Bow
	return setmetatable({ Arrows = 5 }, Bow)
end
function Bow.shoot(self: Bow)
	self.Arrows -= 1
end
local bow = Bow.new()
bow:shoot()
return bow.Arrows + 1
--- a comparison that is never true
local function use(n: number)
	return n == "five"
end
return use
--- a yes or no in a calculation
local function use(is: boolean)
	return is + 1
end
return use
--- nil in a calculation
local function use(n: number?)
	return n + 1
end
return use
--- nil that is replaced first
local function use(n: number?)
	return (n or 0) + 1
end
return use
--- nil that leaves first
local function use(n: number?)
	if n == nil then
		return 0
	end
	return n + 1
end
return use
--- a type that doesn't exist
local n: Nunber = 5
return n
--- a library that has no such function
return math.flor(1.5)
--- a variable that doesn't exist
return undefinedName
--- text that is joined with a yes or no
local function use(is: boolean)
	return "open: " .. is
end
return use
--- a call of a number
local function use(n: number)
	return n()
end
return use
--- an optional field that may be missing
type Item = { Name: string, Price: number? }
local function cost(item: Item)
	return item.Price + 1
end
return cost
--- an optional field after a question
type Item = { Name: string, Price: number? }
local function cost(item: Item)
	if item.Price then
		return item.Price + 1
	end
	return 0
end
return cost
--- an optional field that is set first
type Item = { Name: string, Price: number? }
local function cost(item: Item)
	item.Price = 5
	return item.Price + 1
end
return cost
--- an optional field that leaves first
type Item = { Name: string, Price: number? }
local function cost(item: Item)
	if not item.Price then
		return 0
	end
	return item.Price + 1
end
return cost
--- an optional field with and
type Item = { Name: string, Price: number? }
local function cost(item: Item)
	return item.Price and item.Price + 1
end
return cost
--- a field of an optional table
type Item = { Name: string, Price: number }
local function cost(item: Item?)
	return item.Price
end
return cost
--- an optional function that is called
local function run(done: (() -> ())?)
	done()
end
return run
--- an optional function that is asked about
local function run(done: (() -> ())?)
	if done then
		done()
	end
end
return run
--- an optional value with assert
local function show(name: string?)
	assert(name, "no name")
	return name:upper()
end
return show
--- an optional value that gets another one
local function show(name: string?)
	name = name or "nobody"
	return name:upper()
end
return show
--- an optional value in a loop
local function show(name: string?)
	while not name do
		name = "x"
	end
	return name:upper()
end
return show
--- an optional value that is joined
local function show(name: string?)
	return "Hello " .. name
end
return show
--- an optional value that is compared
local function big(size: number?)
	return size > 5
end
return big
--- an optional value inside another function
local function show(name: string?)
	if not name then
		return
	end
	return function()
		return name:upper()
	end
end
return show
--- an optional result
local function find(id: number): string?
	return if id > 5 then "x" else nil
end
return find(1):upper()
--- a function that takes something else
local change: (number) -> number = function(text: string): number
	return #text
end
return change
--- a function that gives back something else than its type
local change: (number) -> number = function(n: number): string
	return "x"
end
return change
--- a function without types that gives back something else
local change: (number) -> number = function(n)
	return "x"
end
return change
--- a function that takes more than its type
local change: (number) -> number = function(a: number, b: number): number
	return a + b
end
return change
--- a function that takes less than its type
local change: (number, number) -> number = function(a: number): number
	return a
end
return change
--- a function that fits its type
local change: (number, string?) -> number = function(a: number, b: string?): number
	return a
end
return change
--- a function given to another one that doesn't fit
local function twice(f: (number) -> number)
	return f(f(5))
end
local function name(text: string): string
	return text
end
return twice(name)
--- a function in a table that doesn't fit
type Rule = { Name: string, Check: (string) -> boolean }
local rule: Rule = {
	Name = "a",
	Check = function(text: string): number
		return 5
	end,
}
return rule
--- a text for a parameter of a few texts
type Mode = "easy" | "hard"
local function start(mode: Mode)
	return mode
end
return start("eazy"), start("easy")
--- a text in a list of a few texts
type Mode = "easy" | "hard"
local modes: { Mode } = { "easy", "midle" }
return modes
--- a field of a few texts
type Item = { Kind: "bow" | "sword" }
local item: Item = { Kind = "bwo" }
return item
--- a comparison with a text that isn't one of them
type Mode = "easy" | "hard"
local function is(mode: Mode)
	return mode == "eazy"
end
return is
--- a few texts or a number
type Mode = "easy" | number
local a: Mode, b: Mode, c: Mode = "easy", 5, "hard"
return a, b, c
--- a function that gives back one of a few texts
local function mode(): "easy" | "hard"
	return "middle"
end
return mode
--- a list of any types
local function run<A...>(f: (A...) -> (), ...: A...)
	f(...)
end
run(function(a: number, b: string)
	print(a, b)
end, 5, "x")
return run
--- a list of any types with a wrong one
local function run<A...>(f: (A...) -> (), ...: A...)
	f(...)
end
run(function(a: number, b: string)
	print(a, b)
end, 5, 6)
return run
--- a list of results
type Load<T...> = (string) -> (boolean, T...)
local function use(load: Load<number, string>)
	local ok, n, s = load("a")
	return ok, n + 1, s:upper()
end
return use
--- a list of results used wrongly
type Load<T...> = (string) -> (boolean, T...)
local function use(load: Load<number, string>)
	local ok, n, s = load("a")
	return ok, n:upper(), s
end
return use
--- a function with two forms
type Get = ((number) -> number) & ((string) -> string)
local function use(get: Get)
	return get(5) + 1, get("x"):upper()
end
return use
--- a function with two forms and neither fits
type Get = ((number) -> number) & ((string) -> string)
local function use(get: Get)
	return get(true)
end
return use
--- a function with two forms and the wrong result
type Get = ((number) -> boolean) & ((string) -> string)
local function use(get: Get)
	return get(5) + 1
end
return use
--- a table with a field that can be missing
type Item = { Name: string, Price: number? }
local bow: Item = { Name = "Bow" }
return bow
--- a table that gets a field later
type Item = { Name: string, Price: number }
local bow = {} :: Item
bow.Name = "Bow"
return bow
--- a table given without a field
type Item = { Name: string, Price: number }
local function add(item: Item)
	return item
end
return add({ Name = "Bow" })
--- a result without a field
type Item = { Name: string, Price: number }
local function make(): Item
	return { Name = "Bow" }
end
return make
--- nothing instead of a value
local function name(is: boolean): string
	if is then
		return
	end
	return "a"
end
return name
--- too many results
local function name(): string
	return "a", 5
end
return name
--- a result that can be missing
local function both(): (number, string?)
	return 1
end
return both
--- a cast to a wider type
local a = (5 :: number?) :: any
local b = ("x" :: string) :: string?
return a, b
--- a cast of a table
local a = {} :: { Name: string }
local b = { 1, 2 } :: { number }
return a, b
--- a cast of a table to a number
local a = {} :: number
return a
--- a type that a library has
local list: { [string]: { any } } = {}
local run: thread = coroutine.create(function() end)
local x: buffer, y: never?, z: unknown = buffer.create(5), nil, 5
return list, run, x, y, z
--- a type with a mistake in its name
type Items = { Name: string }
local function use(all: { Itms }, name: strng)
	return all, name
end
return use
