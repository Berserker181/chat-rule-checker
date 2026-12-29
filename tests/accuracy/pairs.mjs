// Pairs of small made-up games: one that works, and the same with one mistake at a known line. Official Luau runs both and says
// what is right: only a pair where the good one runs to its end, and the bad one stops at exactly that line, counts. That is
// written down before the checker sees any of them. Then the checker has to show the line in the bad one, and nothing that
// stops a script in the good one.
//
// Usage: node tests/accuracy/pairs.mjs --luau LUAU --program FINDINGS [--rounds 5000] [--seed 1] [--kind NAME] [--failures FILE] [--report FILE]
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { interval, percent } from "./measure.mjs";

/** The rules that say that a line stops the script. */
const STOPS = new Set(["failing-line", "missing-function", "wrong-call", "broken-script"]);

class Dice {
	constructor(seed) {
		this.state = Math.imul(seed ^ 0x9e3779b9, 0x85ebca6b) >>> 0;
	}
	next() {
		this.state = (this.state + 0x6d2b79f5) >>> 0;
		let value = this.state;
		value = Math.imul(value ^ (value >>> 15), value | 1);
		value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
		return ((value ^ (value >>> 14)) >>> 0) / 2 ** 32;
	}
	below(most) {
		return Math.floor(this.next() * most);
	}
	pick(list) {
		return list[this.below(list.length)];
	}
	chance(part) {
		return this.next() < part;
	}
}

const NOUNS = "apple boat cart door engine flag gate hammer island jar kite lamp mirror needle oven pearl quill rope sword tower".split(" ");
const VERBS = "open close build count find give hold lift move paint read send take turn weigh".split(" ");

/** Different names for one pair. */
function namer(dice) {
	const used = new Set();
	return (words, ...parts) => {
		for (;;) {
			const name = [dice.pick(words), ...parts.map((part) => dice.pick(part))].map((word, at) => (at ? word[0].toUpperCase() + word.slice(1) : word)).join("");
			const all = used.has(name) ? `${name}${used.size}` : name;
			if (!used.has(all)) {
				used.add(all);
				return all;
			}
		}
	};
}

/**
 * The kinds of mistakes. Each gives lines for the module and for the script, and one line that is right or wrong. "S" stands for the
 * module in the module, and "M" for it in the script.
 */
const KINDS = {
	"a list that isn't there": (d, name) => {
		const [list, inner, key] = [name(NOUNS), name(NOUNS), name(VERBS, NOUNS)];
		return { module: [`S.${list} = { ${inner} = { ${key} = ${d.below(90)} } }`], good: `print(M.${list}.${inner}.${key})`, bad: `print(M.${list}.${name(NOUNS)}.${key})` };
	},
	"a function that isn't there": (d, name) => {
		const [one, other] = [name(VERBS, NOUNS), name(VERBS, NOUNS)];
		return { module: [`function S.${one}(value)`, "\treturn value", "end"], good: `print(M.${one}(${d.below(9)}))`, bad: `print(M.${other}(${d.below(9)}))` };
	},
	"calling a value": (d, name) => {
		const [value, call] = [name(NOUNS), name(VERBS, NOUNS)];
		const is = d.pick([`${d.below(90)}`, `"${d.pick(NOUNS)}"`, "true", "{}"]);
		return { module: [`S.${value} = ${is}`, `function S.${call}()`, `\treturn S.${value}`, "end"], good: `print(M.${call}())`, bad: d.chance(0.5) ? `print(M.${value}())` : `print(M.${call}()())` };
	},
	"calculating with something else": (d, name) => {
		const [number, other] = [name(NOUNS), name(NOUNS)];
		const is = d.pick([`"${d.pick(NOUNS)}"`, "true", "{ 1 }", "function() end"]);
		const [sign, right] = [d.pick(["+", "-", "*", "/", "%", "//"]), 1 + d.below(9)];
		const say = (what) => (d.chance(0.5) ? `print(${what} ${sign} ${right})` : `print(-${what})`);
		return { module: [`S.${number} = ${d.below(90)}`, `S.${other} = ${is}`], good: say(`M.${number}`), bad: say(`M.${other}`) };
	},
	"what a function gives": (d, name) => {
		const [gives, none, key] = [name(VERBS, NOUNS), name(VERBS, NOUNS), name(NOUNS)];
		const body = d.pick([["\tprint(value)"], ["\tif value then", "\t\tprint(value)", "\tend"], ["\treturn"], ["\treturn nil"]]);
		const [own, use] = [name(NOUNS), d.pick([(x) => `print(${x}.${key})`, (x) => `for _, one in ${x} do print(one) end`, (x) => `print(#${x})`])];
		return {
			module: [`function S.${gives}(value)`, `\treturn { ${key} = value }`, "end", `function S.${none}(value)`, ...body, "end"],
			before: [`local ${own} = M.${gives}(1)`],
			beforeBad: [`local ${own} = M.${none}(1)`],
			good: use(own),
			bad: use(own),
		};
	},
	"the second value of a function": (d, name) => {
		const [two, one, a, b] = [name(VERBS, NOUNS), name(VERBS, NOUNS), name(NOUNS), name(NOUNS)];
		const use = d.pick([(x) => `print(${x} + 1)`, (x) => `print(${x} * 2 > 3)`, (x) => `print("n" .. ${x})`, (x) => `print(${x} < 7)`]);
		return {
			module: [`function S.${two}()`, `\treturn ${d.below(9)}, ${d.below(9)}`, "end", `function S.${one}()`, `\treturn ${d.below(9)}`, "end"],
			before: [`local ${a}, ${b} = M.${two}()`, `print(${a})`],
			beforeBad: [`local ${a}, ${b} = M.${one}()`, `print(${a})`],
			good: use(b),
			bad: use(b),
		};
	},
	"what a library wants": (d, name) => {
		const [right, wrong] = [name(NOUNS), name(NOUNS)];
		const [use, good, bad] = d.pick([
			[(x) => `print(math.floor(${x}))`, "2.5", d.pick(['"high"', "true", "{}", "nil"])],
			[(x) => `print(string.rep("ab", ${x}))`, "3", d.pick(['"often"', "{}", "nil"])],
			[(x) => `print(string.upper(${x}))`, '"ab"', d.pick(["true", "{}", "nil"])],
			[(x) => `print(table.concat(${x}, ", "))`, "{ 1, 2 }", d.pick(['"ab"', "7", "{ true }", "{ {} }"])],
			[(x) => `table.insert(${x}, 1)`, "{}", d.pick(['"ab"', "7", "nil"])],
			[(x) => `print(math.max(1, ${x}))`, "2", d.pick(['"much"', "true", "{}"])],
			[(x) => `print(string.format("%d", ${x}))`, "2", d.pick(['"much"', "true", "nil"])],
			[(x) => `for _, one in ipairs(${x}) do print(one) end`, "{ 1 }", d.pick(['"ab"', "7", "nil"])],
			[(x) => `print(string.char(${x}))`, "65", d.pick(["-3", "900", '"x"'])],
		]);
		return { module: [`S.${right} = ${good}`, `S.${wrong} = ${bad}`], good: use(`M.${right}`), bad: use(`M.${wrong}`) };
	},
	"comparing different things": (d, name) => {
		const [right, wrong] = [name(NOUNS), name(NOUNS)];
		const sign = d.pick(["<", ">", "<=", ">="]);
		const is = d.pick([`"${d.below(9)}"`, "nil", "true", "{}"]);
		const say = (what) => d.pick([`print(${what} ${sign} ${d.below(9)})`, `if ${what} ${sign} ${d.below(9)} then print("yes") end`]);
		return { module: [`S.${right} = ${d.below(90)}`, `S.${wrong} = ${is}`], good: say(`M.${right}`), bad: say(`M.${wrong}`) };
	},
	"text with something else": (d, name) => {
		const [right, wrong] = [name(NOUNS), name(NOUNS)];
		const is = d.pick(["nil", "true", "{}", "print"]);
		return { module: [`S.${right} = ${d.pick(["5", '"ab"'])}`, `S.${wrong} = ${is}`], good: `print("It is " .. M.${right})`, bad: `print("It is " .. M.${wrong})` };
	},
	"a function of an object": (d, name) => {
		const [Class, make, method, field, own, other] = [name(NOUNS), name(["new", "create", "make"]), name(VERBS, NOUNS), name(NOUNS), name(NOUNS), name(VERBS, NOUNS)];
		return {
			module: [
				`local ${Class} = {}`,
				`${Class}.__index = ${Class}`,
				`function ${Class}:${method}(by)`,
				`\tself.${field} += by`,
				`\treturn self.${field}`,
				"end",
				`function S.${make}()`,
				`\treturn setmetatable({ ${field} = ${d.below(9)} }, ${Class})`,
				"end",
			],
			before: [`local ${own} = M.${make}()`],
			good: `print(${own}:${method}(2))`,
			bad: d.pick([`print(${own}:${other}(2))`, `print(${own}.${method}(2))`, `print(${own}:${method}())`, `print(${own}.${field}:${method}(2))`]),
		};
	},
	"a switch in the other script": (d, name) => {
		const [flag, set, own] = [name(NOUNS), name(VERBS, NOUNS), name(NOUNS)];
		const [on, off] = d.pick([["true", "false"], ["3", "nil"], ['"on"', '"off"']]);
		const is = on === "true" ? `M.${flag}` : on === "3" ? `M.${flag} ~= nil` : `M.${flag} == "on"`;
		return {
			module: [`S.${flag} = ${on}`, `S.${set} = { 1 }`],
			moduleBad: [`S.${flag} = ${off}`, `S.${set} = { 1 }`],
			before: [`local ${own}`, `if ${is} then`, `\t${own} = M.${set}`, "end"],
			good: `print(${own}[1])`,
			bad: `print(${own}[1])`,
		};
	},
	"a changed text": (d, name) => {
		const [text, own] = [name(NOUNS), name(NOUNS)];
		const number = d.below(900);
		return {
			module: [`S.${text} = "${number}"`],
			moduleBad: [`S.${text} = "${d.pick(NOUNS)}"`],
			before: [`local ${own} = tonumber(M.${text})`],
			good: `print(${own} + 1)`,
			bad: `print(${own} + 1)`,
		};
	},
	"the wrong place in a list": (d, name) => {
		const [list, key, own] = [name(NOUNS), name(NOUNS), name(NOUNS)];
		const count = 1 + d.below(4);
		return {
			module: [`S.${list} = { ${Array.from({ length: count }, (_, at) => `{ ${key} = ${at} }`).join(", ")} }`],
			before: [`local ${own} = M.${list}`],
			good: `print(${own}[${1 + d.below(count)}].${key})`,
			bad: `print(${own}[${d.pick([0, count + 1, count + 2])}].${key})`,
		};
	},
	"changing what can't change": (d, name) => {
		const [open, shut, key] = [name(NOUNS), name(NOUNS), name(NOUNS)];
		const change = (what) => d.pick([`M.${what}.${key} = 2`, `M.${what}.${name(NOUNS)} = 2`]);
		return { module: [`S.${open} = { ${key} = 1 }`, `S.${shut} = table.freeze({ ${key} = 1 })`], good: change(open), bad: change(shut) };
	},
	// From here on it all happens in one script.
	"a value on every way": (d, name) => {
		const [value, key] = [name(NOUNS), name(NOUNS)];
		const ways = (is) => d.pick([[`if os.clock() > ${d.below(3) - 5} then`, `\t${value} = ${is}`, "end"], ["if os.clock() < 0 then", "\tprint(1)", "else", `\t${value} = ${is}`, "end"]]);
		const use = d.pick([`print(${value}.${key})`, `print(#${value})`, `${value}.${key} = 2`]);
		return { module: [], before: [`local ${value} = nil`, ...ways(`{ ${key} = 1 }`)], beforeBad: [`local ${value} = nil`, ...ways("nil")], good: use, bad: use };
	},
	"a way through a function": (d, name) => {
		const [pick, given] = [name(VERBS, NOUNS), name(NOUNS)];
		const most = 5 + d.below(20);
		const body = d.pick([
			[`\tif ${given} > ${most} then`, "\t\treturn nil", "\tend", `\treturn "${d.pick(NOUNS)}"`],
			[`\tif ${given} <= ${most} then`, `\t\treturn "${d.pick(NOUNS)}"`, "\tend"],
			[`\tif ${given} == ${most} then`, `\t\treturn "a"`, `\telseif ${given} < ${most} then`, `\t\treturn "b"`, "\tend", "\treturn nil"],
		]);
		const use = d.pick([(x) => `print(#${x})`, (x) => `print("It is " .. ${x})`, (x) => `print(${x}:upper())`]);
		return { module: [], before: [`local function ${pick}(${given})`, ...body, "end"], good: use(`${pick}(${most - d.below(4)})`), bad: use(`${pick}(${most + 1 + d.below(9)})`) };
	},
	"what a loop makes": (d, name) => {
		const [list, at, count] = [name(NOUNS), name(NOUNS), 2 + d.below(6)];
		const loop = d.pick([
			[`local ${list} = {}`, `for ${at} = 1, ${count} do`, `\t${list}[${at}] = ${at} * 2`, "end"],
			[`local ${list}, ${at} = {}, 0`, `while ${at} < ${count} do`, `\t${at} += 1`, `\t${list}[${at}] = ${at}`, "end"],
			[`local ${list}, ${at} = {}, 1`, "repeat", `\ttable.insert(${list}, ${at})`, `\t${at} += 1`, `until ${at} > ${count}`],
		]);
		return { module: [], before: loop, good: `print(${list}[${1 + d.below(count)}] + 1)`, bad: `print(${list}[${count + 1 + d.below(5)}] + 1)` };
	},
	"a table with two names": (d, name) => {
		const [one, two, a, b] = [name(NOUNS), name(NOUNS), name(NOUNS), name(NOUNS)];
		const [use, is] = d.pick([[(x) => `print(${x} + 1)`, "4"], [(x) => `print(${x}.size)`, "{ size = 1 }"], [(x) => `print(#${x})`, '"abc"']]);
		return { module: [], before: [`local ${one} = { ${a} = ${is}, ${b} = ${is} }`, `local ${two} = ${one}`, `${two}.${a} = nil`], good: use(`${one}.${b}`), bad: use(`${d.pick([one, two])}.${a}`) };
	},
	"a function that changes a variable": (d, name) => {
		const [one, other, clear, key] = [name(NOUNS), name(NOUNS), name(VERBS, NOUNS), name(NOUNS)];
		const use = d.pick([(x) => `print(${x}.${key})`, (x) => `${x}.${key} = 2`, (x) => `print(${x}.${key} + 1)`]);
		return { module: [], before: [`local ${one} = { ${key} = 1 }`, `local ${other} = { ${key} = 1 }`, `local function ${clear}()`, `\t${one} = nil`, "end", `${clear}()`], good: use(other), bad: use(one) };
	},
	"a conversion": (d, name) => {
		const word = d.pick(NOUNS);
		const [good, bad] = d.pick([
			[`tonumber("${d.below(99)}")`, `tonumber("${word}")`],
			[`string.find("${word}", "${word[0]}", 1, true)`, `string.find("${word}", "${word}s", 1, true)`],
			[`tonumber(string.match("${word}-12", "%d+"))`, `string.match("${word}", "%d+")`],
			[`string.byte("${word}", 1)`, `string.byte("${word}", ${word.length + 1})`],
			[`table.find({ "${word}" }, "${word}")`, `table.find({ "${word}" }, "${word}s")`],
		]);
		const own = name(NOUNS);
		if (d.chance(0.5)) return { module: [], good: `print(${good} + 1)`, bad: `print(${bad} + 1)` };
		return { module: [], before: [`local ${own} = ${good}`], beforeBad: [`local ${own} = ${bad}`], good: `print(${own} * 2)`, bad: `print(${own} * 2)` };
	},
	"what a search gives": (d, name) => {
		const [list, find, wanted, one] = [name(NOUNS), name(VERBS, NOUNS), name(NOUNS), name(NOUNS)];
		const [a, b, c] = [d.pick(NOUNS), d.pick(NOUNS), "moon"];
		return {
			module: [],
			before: [`local ${list} = { { name = "${a}", size = 1 }, { name = "${b}", size = 2 } }`, `local function ${find}(${wanted})`, `\tfor _, ${one} in ${list} do`, `\t\tif ${one}.name == ${wanted} then`, `\t\t\treturn ${one}`, "\t\tend", "\tend", ...d.pick([[], ["\treturn nil"]]), "end"],
			good: `print(${find}("${d.pick([a, b])}").size)`,
			bad: `print(${find}("${c}").size)`,
		};
	},
	"an object with a class": (d, name) => {
		const [Class, open, shut, object, key] = [name(["Door", "Lamp", "Boat"]), name(VERBS, NOUNS), name(VERBS, NOUNS), name(NOUNS), name(NOUNS)];
		return {
			module: [],
			before: [`local ${Class} = {}`, `${Class}.__index = ${Class}`, `function ${Class}.new()`, `\treturn setmetatable({ ${key} = 1 }, ${Class})`, "end", `function ${Class}:${open}()`, `\treturn self.${key}`, "end", `local ${object} = ${Class}.new()`],
			good: `print(${object}:${open}())`,
			bad: d.pick([`print(${object}:${shut}())`, `print(${object}.${name(NOUNS)}.${key})`, `print(${object}.${key}:${open}())`]),
		};
	},
	"a loop in a loop": (d, name) => {
		const [grid, x, y, w, h] = [name(NOUNS), "x", "y", 1 + d.below(4), 1 + d.below(4)];
		const [cx, cy] = [1 + d.below(w), 1 + d.below(h)];
		const wrong = d.pick([`${grid}[${w + 1}][${cy}]`, `${grid}[${cx}][${h + 1}] + 1`]);
		return {
			module: [],
			before: [`local ${grid} = {}`, `for ${x} = 1, ${w} do`, `\t${grid}[${x}] = {}`, `\tfor ${y} = 1, ${h} do`, `\t\t${grid}[${x}][${y}] = ${x} * ${y}`, "\tend", "end"],
			good: `print(${grid}[${cx}][${cy}] + 1)`,
			bad: `print(${wrong})`,
		};
	},
	"a loop that ends early": (d, name) => {
		const [list, at, count] = [name(NOUNS), "at", 4 + d.below(5)];
		const stop = 2 + d.below(count - 2);
		const [step, last, skipped] = d.pick([
			[[`\tif ${at} == ${stop} then break end`], stop - 1, stop],
			[[`\tif ${at} == ${stop} then continue end`], stop - 1, stop],
			[[`\tif ${at} > ${stop} then break end`], stop, stop + 1],
		]);
		return { module: [], before: [`local ${list} = {}`, `for ${at} = 1, ${count} do`, ...step, `\t${list}[${at}] = "${d.pick(NOUNS)}"`, "end"], good: `print(#${list}[${last}])`, bad: `print(#${list}[${skipped}])` };
	},
	"a list that moves up": (d, name) => {
		const [list, count] = [name(NOUNS), 3 + d.below(5)];
		const numbers = Array.from({ length: count }, () => 1 + d.below(50));
		const [change, after] = d.pick([
			[[`table.remove(${list}, ${1 + d.below(count)})`], count - 1],
			[[`table.remove(${list}, 1)`, `table.remove(${list})`], count - 2],
			[[`table.insert(${list}, 1, 5)`], count + 1],
			[[`table.clear(${list})`, `${list}[1] = 5`], 1],
		]);
		return { module: [], before: [`local ${list} = { ${numbers.join(", ")} }`, ...change], good: `print(${list}[${1 + d.below(after)}] + 1)`, bad: `print(${list}[${after + 1}] + 1)` };
	},
	"a register of things": (d, name) => {
		const [all, add, get, key, thing] = [name(NOUNS), name(["add"], NOUNS), name(["get"], NOUNS), name(NOUNS), name(NOUNS)];
		const [one, other] = [d.pick(NOUNS), d.pick(NOUNS)];
		return {
			module: [`local ${all} = {}`, `function S.${add}(id, ${thing})`, `\t${all}[id] = ${thing}`, "end", `function S.${get}(id)`, `\treturn ${all}[id]`, "end", `S.${add}("${one}", { ${key} = 1 })`, `S.${add}("${other}", { ${key} = 2 })`],
			good: `print(M.${get}("${one}").${key})`,
			bad: `print(M.${get}("moon").${key})`,
		};
	},
	"functions one after another": (d, name) => {
		const [run, value, all] = [name(VERBS, NOUNS), "value", name(NOUNS)];
		const steps = Array.from({ length: 1 + d.below(3) }, () => d.pick(["function(v) return v + 1 end", "function(v) return v * 2 end", "math.floor"]));
		const make = (last) => [`local ${all} = { ${[...steps, last].join(", ")} }`, `local function ${run}(${value})`, `\tfor _, step in ${all} do`, `\t\t${value} = step(${value})`, "\tend", `\treturn ${value}`, "end"];
		return { module: [], before: make("function(v) return v end"), beforeBad: make(d.pick(["function(v) end", "function(v) return nil end", "function(v) if v < 0 then return v end end"])), good: `print(${run}(${d.below(20)}) + 1)`, bad: `print(${run}(${d.below(20)}) + 1)` };
	},
	"an object that builds itself": (d, name) => {
		const [Class, one, two, key] = [name(["Builder", "Maker"]), name(["with"], NOUNS), name(["as"], NOUNS), name(NOUNS)];
		const make = (last) => [`local ${Class} = {}`, `${Class}.__index = ${Class}`, `function ${Class}.new()`, `\treturn setmetatable({}, ${Class})`, "end", `function ${Class}:${one}(v)`, `\tself.${key} = v`, "\treturn self", "end", `function ${Class}:${two}()`, ...last, "end"];
		const use = `print(${Class}.new():${one}(${d.below(9)}):${two}().${key} + 1)`;
		if (d.chance(0.5)) return { module: [], before: make(["\treturn self"]), beforeBad: make(["\tself.done = true"]), good: use, bad: use };
		return { module: [], before: make(["\treturn self"]), good: use, bad: `print(${Class}.new():${two}().${key} + 1)` };
	},
	"steps of a game": (d, name) => {
		const [steps, now, key] = [name(NOUNS), name(NOUNS), name(NOUNS)];
		const count = 2 + d.below(3);
		const names = Array.from({ length: count }, (_, at) => `step${at + 1}`);
		const lines = names.map((one, at) => `\t${one} = { ${key} = ${at}${at + 1 < count ? `, next = "${names[at + 1]}"` : ""} },`);
		const go = (times) => [`local ${steps} = {`, ...lines, "}", `local ${now} = ${steps}.step1`, `for _ = 1, ${times} do`, `\t${now} = ${steps}[${now}.next or "none"]`, "end"];
		return { module: [], before: go(d.below(count - 1) + 1), beforeBad: go(count), good: `print(${now}.${key})`, bad: `print(${now}.${key})` };
	},
	"a choice in one line": (d, name) => {
		const [value, number] = [name(NOUNS), d.below(9)];
		const choose = (is) => d.pick([`if ${number} > 4 == ${number > 4} then ${is} else "a"`, `if ${number} < ${number} then "a" else ${is}`]);
		const use = d.pick([`print(#${value})`, `print(${value}:upper())`, `print(${value} .. "!")`]);
		return { module: [], before: [`local ${value} = ${choose('"abc"')}`], beforeBad: [`local ${value} = ${choose(d.pick(["nil", "true"]))}`], good: use, bad: use };
	},
	"an entry that was taken out": (d, name) => {
		const list = name(NOUNS);
		const take = d.pick([[`table.remove(${list}, 1)`], [`table.remove(${list})`], [`${list}[2] = nil`], [`local ${name(NOUNS)} = table.remove(${list}, 2)`]]);
		return { module: [], before: [`local ${list} = { 4, 5 }`, ...take], good: `print(${list}[1] + 1)`, bad: `print(${list}[2] + 1)` };
	},
	"a copy of a table": (d, name) => {
		const [one, copy, a, b] = [name(NOUNS), name(NOUNS), name(NOUNS), name(NOUNS)];
		const [cleared, other] = d.chance(0.5) ? [one, copy] : [copy, one];
		const clear = d.pick([[`${cleared}.${a} = nil`], [`table.clear(${cleared})`]]);
		return { module: [], before: [`local ${one} = { ${a} = ${d.below(90)}, ${b} = 1 }`, `local ${copy} = table.clone(${one})`, ...clear], good: `print(${other}.${a} + 1)`, bad: `print(${cleared}.${a} + 1)` };
	},
	"a list made by a library": (d, name) => {
		const [list, count] = [name(NOUNS), 2 + d.below(6)];
		const make = d.pick([
			[`table.create(${count}, ${d.below(9)})`, "+ 1"],
			[`table.pack(${Array.from({ length: count }, () => d.below(9)).join(", ")})`, "+ 1"],
			[`string.split("${Array.from({ length: count }, () => d.pick(NOUNS)).join(",")}", ",")`, '.. "!"'],
		]);
		return { module: [], before: [`local ${list} = ${make[0]}`], good: `print(${list}[${1 + d.below(count)}] ${make[1]})`, bad: `print(${list}[${count + 1 + d.below(4)}] ${make[1]})` };
	},
	"a result that depends on the argument": (d, name) => {
		const [find, given, a, b] = [name(VERBS, NOUNS), name(NOUNS), d.below(90), name(NOUNS)];
		const body = d.pick([
			[`\tif ${given} then`, `\t\treturn { ${b} = ${a} }`, "\tend", "\treturn nil"],
			[`\tif not ${given} then`, "\t\treturn nil", "\tend", `\treturn { ${b} = ${a} }`],
			[`\treturn if ${given} then { ${b} = ${a} } else nil`],
		]);
		const [module, call] = d.chance(0.5) ? [[], find] : [[`function S.${find}(${given})`, ...body, "end"], `M.${find}`];
		const before = module.length ? [] : [`local function ${find}(${given})`, ...body, "end"];
		return { module, before, good: `print(${call}(${d.pick(["true", "1", '"a"'])}).${b} + 1)`, bad: `print(${call}(${d.pick(["false", "nil", ""])}).${b} + 1)` };
	},
	"an object of another script": (d, name) => {
		const [make, get, set, key, object, other] = [name(VERBS, NOUNS), name(VERBS, NOUNS), name(VERBS, NOUNS), name(NOUNS), name(NOUNS), name(VERBS, NOUNS)];
		return {
			module: ["S.__index = S", `function S.${make}(value)`, d.pick([`\treturn setmetatable({ ${key} = value }, S)`, `\tlocal self = setmetatable({}, S)\n\tself.${key} = value\n\treturn self`]), "end", `function S:${get}()`, `\treturn self.${key}`, "end", `function S:${set}(value)`, `\tself.${key} = value`, "end"],
			before: [`local ${object} = M.${make}(${d.below(90)})`, ...d.pick([[], [`${object}:${set}(${d.below(9)})`]])],
			good: d.pick([`print(${object}:${get}())`, `${object}:${set}(5)`]),
			bad: d.pick([`print(${object}:${other}())`, `${object}.${other}(5)`, `print(${object}.${name(NOUNS)} + 1)`]),
		};
	},
	"an object that has more from another class": (d, name) => {
		const [Base, Class, one, two, other, object] = [name(["Thing", "Item", "Part"]), name(["Door", "Lamp", "Boat"]), name(VERBS, NOUNS), name(VERBS, NOUNS), name(VERBS, NOUNS), name(NOUNS)];
		return {
			module: [],
			before: [
				`local ${Base} = {}`, `${Base}.__index = ${Base}`, `function ${Base}:${one}()`, "\treturn 1", "end",
				`local ${Class} = setmetatable({}, ${d.pick([Base, `{ __index = ${Base} }`])})`, `${Class}.__index = ${Class}`, `function ${Class}.new()`, `\treturn setmetatable({}, ${Class})`, "end", `function ${Class}:${two}()`, `\treturn self:${one}() + 1`, "end",
				`local ${object} = ${Class}.new()`,
			],
			good: `print(${object}:${d.pick([one, two])}())`,
			bad: `print(${object}:${other}())`,
		};
	},
	"two objects of one class": (d, name) => {
		const [Class, key, a, b] = [name(["Door", "Lamp", "Boat"]), name(NOUNS), name(NOUNS), name(NOUNS)];
		const change = d.pick([(x) => `${x}.${key} = nil`, (x) => `${x}:clear()`]);
		return {
			module: [],
			before: [`local ${Class} = {}`, `${Class}.__index = ${Class}`, `function ${Class}.new(value)`, `\tlocal self = setmetatable({}, ${Class})`, `\tself.${key} = value`, "\treturn self", "end", `function ${Class}:clear()`, `\tself.${key} = nil`, "end", `local ${a}, ${b} = ${Class}.new(1), ${Class}.new(2)`, change(a)],
			good: `print(${b}.${key} + 1)`,
			bad: `print(${a}.${key} + 1)`,
		};
	},
	"what a function needs": (d, name) => {
		const [run, a, b] = [name(VERBS, NOUNS), name(NOUNS), name(NOUNS)];
		const [body, good, bad] = d.pick([
			[`\tprint(${a} + 1, ${b})`, "5", "nil"],
			[`\tprint(math.floor(${a}), ${b})`, "2.5", "{}"],
			[`\tprint(string.upper(${a}), ${b})`, '"a"', "nil"],
			[`\tfor _, one in pairs(${a}) do print(one, ${b}) end`, "{}", "5"],
			[`\tprint(${a}.size, ${b})`, "{ size = 1 }", "nil"],
			[`\t${a}(${b})`, "print", "5"],
			[`\ttable.insert(${a}, ${b})`, "{}", "nil"],
		]);
		const isLocal = d.chance(0.5);
		const lines = [`${isLocal ? "local function " : "function S."}${run}(${a}, ${b})`, body, "end"];
		const call = isLocal ? run : `M.${run}`;
		// Luau names the line in the function. The warning belongs to the line that gives the wrong value.
		return { module: isLocal ? [] : lines, before: isLocal ? lines : [], good: `print(select("#", ${call}(${good}, 1)))`, bad: `print(select("#", ${call}(${bad}, 1)))`, isInside: true };
	},
	"a table through two scripts": (d, name) => {
		const [list, item, key, get] = [name(NOUNS), name(NOUNS), name(NOUNS), name(VERBS, NOUNS)];
		const value = name(NOUNS);
		return { module: [`local kept = { ${list} = { ${item} = { ${key} = ${d.below(90)} } } }`, `function S.${get}()`, d.pick([`\treturn { ${item} = { ${key} = 1 } }`, `\tprint(1)\n\treturn { ${item} = { ${key} = #"abc" } }`]), "end"], before: [`local ${value} = M.${get}()`], good: `print(${value}.${item}.${key} + 1)`, bad: d.pick([`print(${value}.${item} + 1)`, `print(${value}.${name(NOUNS)}.${key})`, `print(${value}.${item}.${name(NOUNS)} + 1)`]) };
	},
	"items of a list in a loop": (d, name) => {
		const [list, one, key] = [name(NOUNS), name(NOUNS), name(NOUNS)];
		const items = Array.from({ length: 1 + d.below(3) }, () => `{ ${key} = ${d.below(90)} }`).join(", ");
		const loop = d.pick([(x) => `ipairs(${x})`, (x) => `pairs(${x})`, (x) => x]);
		return { module: [`S.${list} = { ${items} }`], good: `for _, ${one} in ${loop(`M.${list}`)} do print(${one}.${key} + 1) end`, bad: `for _, ${one} in ${loop(`M.${list}`)} do print(${one}.${name(NOUNS)} + 1) end` };
	},
	"a table as the second result": (d, name) => {
		const [load, ok, data, key] = [name(VERBS, NOUNS), name(NOUNS), name(NOUNS), name(NOUNS)];
		const body = [`${"function S."}${load}(value)`, "\tprint(value)", "\tif value then", `\t\treturn true, { ${key} = ${d.below(90)} }`, "\tend", "\treturn false, nil", "end"];
		return { module: body, before: [`local ${ok}, ${data} = M.${load}(${d.pick(["1", "true"])})`], good: `print(${data}.${key} + 1)`, bad: d.pick([`print(${data}.${name(NOUNS)} + 1)`, `print(${data} + 1)`, `print(${data}.${name(NOUNS)}.${key})`]) };
	},
};

/** What stands around it. None of this changes whether the line is reached. */
const around = [
	(lines) => lines,
	(lines) => ["do", ...lines.map((line) => `\t${line}`), "end"],
	(lines, name) => {
		const run = name(VERBS, NOUNS);
		return [`local function ${run}()`, ...lines.map((line) => `\t${line}`), "end", `${run}()`];
	},
	(lines) => ["for _ = 1, 2 do", ...lines.map((line) => `\t${line}`), "end"],
	(lines, name, d) => {
		const own = name(NOUNS);
		const number = d.below(50);
		return [`local ${own} = ${number}`, `if ${own} > ${number - 1} then`, ...lines.map((line) => `\t${line}`), "end"];
	},
];

/** One pair: the module and the script of the right one and of the wrong one, and the line of the mistake. */
export function pairFor(seed, only) {
	const dice = new Dice(seed);
	const name = namer(dice);
	const kinds = Object.keys(KINDS).filter((kind) => !only || kind === only);
	const kind = kinds[seed % kinds.length];
	const [Own, Module] = [name(["Shop", "Kit", "Data", "Pack"]), name(["Tools", "Depot", "Store", "Work"])];
	const made = KINDS[kind](dice, name);
	const through = dice.pick(["straight", "table", "again", "part"]);
	const noise = () => dice.pick([[], [`local ${name(NOUNS)} = ${dice.below(90)}`], [`local ${name(NOUNS)} = { ${dice.below(9)}, ${dice.below(9)} }`], [`-- ${dice.pick(NOUNS)}`]]);
	const [top, middle] = [noise(), noise()];
	const wrap = dice.pick(around);
	const wrapSeed = dice.below(2 ** 30);
	const MARK = "--[[here]]";
	const scripts = (isBad) => {
		const module = (isBad && made.moduleBad) || made.module;
		const before = (isBad && made.beforeBad) || made.before || [];
		// "return S", or a module that only hands the first one on.
		const first = [`local ${Own} = {}`, ...top, ...module.map((line) => line.replace(/\bS\b/g, Own)), `return ${Own}`];
		const all = { First: first };
		let source = "require(game.ServerScriptService.First)";
		if (through === "again") {
			all.Second = ["return require(game.ServerScriptService.First)"];
			source = "require(game.ServerScriptService.Second)";
		} else if (through === "table") {
			all.Second = ["local All = {}", "All.first = require(game.ServerScriptService.First)", "return All"];
			source = "require(game.ServerScriptService.Second).first";
		} else if (through === "part") {
			all.Second = ["return { first = require(game.ServerScriptService.First), number = 1 }"];
			source = "require(game.ServerScriptService.Second).first";
		}
		const sameNames = new Dice(wrapSeed);
		const inside = wrap([...before, `${isBad ? made.bad : made.good} ${MARK}`], namer(sameNames), sameNames).map((line) => line.replace(/\bM\./g, `${Module}.`));
		const main = [`local ${Module} = ${source}`, ...middle, ...inside];
		const line = main.findIndex((text) => text.includes(MARK)) + 1;
		all.Main = main.map((text) => text.replace(` ${MARK}`, ""));
		return { scripts: Object.fromEntries(Object.entries(all).map(([name, lines]) => [name, lines.join("\n")])), line };
	};
	return { seed, kind, isInside: made.isInside === true, good: scripts(false), bad: scripts(true) };
}

/** Runs all games in official Luau. For each it says "ok", or which line stopped with which message. */
const RUNNER = `
local print = print
local place = setmetatable({}, { __index = function(_, name) return name end })
local function run(scripts)
	local loaded = {}
	local env
	local function load(name)
		local code = assert(loadstring(scripts[name], "=" .. name))
		return setfenv(code, env)
	end
	env = setmetatable({
		game = { ServerScriptService = place },
		print = function(...) for at = 1, select("#", ...) do tostring((select(at, ...))) end end,
		require = function(name)
			if not loaded[name] then loaded[name] = { load(name)() } end
			return loaded[name][1]
		end,
	}, { __index = getfenv() })
	local isFine, message = pcall(load("Main"))
	return if isFine then "ok" else tostring(message)
end
for at, scripts in GAMES do
	print(at .. "\\t" .. (string.gsub(run(scripts), "[\\n\\t]", " ")))
end
`;

const quote = (text) => `"${text.replace(/[\\"]/g, "\\$&").replace(/\n/g, "\\n").replace(/\t/g, "\\t")}"`;

function start(program, args, input) {
	return new Promise((done, failed) => {
		const child = spawn(program, args, { stdio: ["pipe", "pipe", "pipe"] });
		let [out, bad] = ["", ""];
		child.stdout.setEncoding("utf8").on("data", (text) => (out += text));
		child.stderr.setEncoding("utf8").on("data", (text) => (bad += text));
		child.on("close", (status) => (status === 0 ? done(out) : failed(new Error(`${program}: status ${status} ${bad.slice(0, 400)}${out.slice(0, 400)}`))));
		child.stdin.on("error", () => {});
		child.stdin.end(input);
	});
}

async function main() {
	const { values } = parseArgs({ options: { luau: { type: "string" }, program: { type: "string" }, rounds: { type: "string", default: "5000" }, seed: { type: "string", default: "1" }, kind: { type: "string" }, failures: { type: "string" }, report: { type: "string" } } });
	const folder = mkdtempSync(join(tmpdir(), "crc-pairs-"));
	const pairs = Array.from({ length: Number(values.rounds) }, (_, at) => pairFor(Number(values.seed) + at, values.kind));
	const parts = Array.from({ length: Math.ceil(pairs.length / 500) }, (_, at) => pairs.slice(at * 500, at * 500 + 500));
	const inTurn = async (work) => {
		const left = parts.map((part, number) => [part, number]);
		const worker = async () => {
			while (left.length) await work(...left.shift());
		};
		await Promise.all(cpus().map(worker));
	};
	try {
		// First what is right, for all of them.
		await inTurn(async (part, number) => {
			const games = part.flatMap(({ good, bad }) => [good, bad]).map(({ scripts }) => `{ ${Object.entries(scripts).map(([name, source]) => `${name} = ${quote(source)}`).join(", ")} }`);
			const file = join(folder, `truth-${number}.luau`);
			writeFileSync(file, `local GAMES = {\n${games.join(",\n")}\n}\n${RUNNER}`);
			const told = (await start(values.luau, [file])).trim().split("\n").map((line) => line.split("\t")[1]);
			part.forEach((pair, at) => ([pair.good.truth, pair.bad.truth] = [told[2 * at], told[2 * at + 1]]));
		});
		const isUsable = ({ isInside, good, bad }) => good.truth === "ok" && (isInside ? bad.truth !== undefined && bad.truth !== "ok" : bad.truth?.startsWith(`Main:${bad.line}:`));
		const strange = pairs.filter((pair) => !isUsable(pair));
		await inTurn(async (part, number) => {
			const lines = part.flatMap((pair, at) =>
				["good", "bad"].flatMap((side) =>
					Object.entries(pair[side].scripts).map(([name, source]) => {
						const file = join(folder, `${number}-${at}-${side}-${name}.luau`);
						writeFileSync(file, source);
						return `${pair.seed}-${side}\t${name}\t${file}\tServerScriptService.${name}\n`;
					}),
				),
			);
			const found = (await start(values.program, [], lines.join(""))).split("\n").filter(Boolean).map((line) => JSON.parse(line));
			const all = Map.groupBy(found, ({ project }) => project);
			for (const pair of part) for (const side of ["good", "bad"]) pair[side].found = all.get(`${pair.seed}-${side}`) ?? [];
		});
		const counts = new Map(Object.keys(KINDS).map((kind) => [kind, { found: 0, missed: 0, false: 0 }]));
		const failures = [];
		for (const pair of pairs.filter(isUsable)) {
			const { kind, isInside, good, bad, seed } = pair;
			const count = counts.get(kind);
			// If a function needs something, the line in it that stops is right as well.
			const isHere = ({ script, line }) => (script === "Main" && line === bad.line) || (isInside && bad.truth.startsWith(`${script}:${line}:`));
			const wrong = [good, bad].flatMap((side) => side.found.filter((one) => STOPS.has(one.rule) && !(side === bad && isHere(one))));
			if (bad.found.some(isHere)) count.found++;
			else {
				count.missed++;
				failures.push({ what: "missed", kind, seed, truth: bad.truth, line: bad.line, scripts: bad.scripts });
			}
			count.false += wrong.length;
			if (wrong.length) failures.push({ what: "wrong warning", kind, seed, found: wrong.map(({ rule, script, line, note }) => `${rule} ${script}:${line} ${note ?? ""}`), good: good.scripts, bad: bad.scripts });
		}
		const row = (name, { found, missed, false: wrong }) => console.log(`${name.padEnd(34)} ${found} of ${found + missed} found, ${(100 * found / (found + missed || 1)).toFixed(1)}% (${percent(interval(found, found + missed || 1))}); wrong warnings: ${wrong}`);
		const used = [...counts].filter(([, { found, missed }]) => found + missed);
		for (const [kind, count] of used) row(kind, count);
		const sum = (what) => used.reduce((all, [, count]) => all + count[what], 0);
		const all = { found: sum("found"), missed: sum("missed"), false: sum("false") };
		row("all kinds", all);
		if (all.found + all.false) console.log(`Warnings that are right: ${all.found} of ${all.found + all.false}, ${percent(interval(all.found, all.found + all.false))}`);
		console.log(`${strange.length} of ${pairs.length} pairs don't count: official Luau didn't stop at the line that was meant.`);
		if (strange.length) for (const { kind, seed, good, bad } of strange.slice(0, 5)) console.log(`  ${seed} ${kind}: ${good.truth} / ${bad.truth}, meant ${bad.line}`);
		if (values.failures) writeFileSync(values.failures, JSON.stringify(failures, null, "\t"));
		// A warning about code that works is never right here. What is missed only gets counted.
		if (all.false) process.exitCode = 1;
		if (values.report) writeFileSync(values.report, JSON.stringify({ ...all, notCounted: strange.length, kinds: Object.fromEntries(used) }));
	} finally {
		rmSync(folder, { recursive: true });
	}
}

if (import.meta.main ?? process.argv[1] === import.meta.filename) await main();
