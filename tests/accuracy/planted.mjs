// Plants mistakes in the open public projects and asks whether the checker shows them. What is right is known before the checker
// runs, because of how each mistake is made: a name that nothing in the whole project has, or a "." where Roblox wants a ":".
// Nothing is run. This says how well code of real games is followed. It says nothing about how often people make which mistake.
//
// Usage: node tests/accuracy/planted.mjs --program FINDINGS [--rounds 4] [--seed 1] [--missed FILE] [--kind NAME]
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { fetchProject, nameOf, placesOf, readProjects } from "./projects.mjs";
import { interval, percent } from "./measure.mjs";

const TOKENS = /--\[(=*)\[[\s\S]*?\]\1\]|--[^\n]*|\[(=*)\[[\s\S]*?\]\2\]|"(?:\\[\s\S]|[^"\\\n])*"|'(?:\\[\s\S]|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`|[A-Za-z_]\w*|0[xXbB][\w]+|(?:\d[\d_]*\.?[\d_]*|\.\d[\d_]*)(?:[eE][+-]?\d+)?|\.\.\.|\.\.=?|::|->|\/\/=?|[=~<>+\-*/%^]=|\s+|[\s\S]/g;

/** The words of a script without spaces and comments, each with its place. */
export function words(source) {
	const all = [];
	for (const { 0: text, index } of source.matchAll(TOKENS)) if (!/^(\s|--)/.test(text)) all.push({ text, index });
	return all;
}

const isName = (word) => word !== undefined && /^[A-Za-z_]\w*$/.test(word.text) && !KEYWORDS.has(word.text);
const KEYWORDS = new Set("and break do else elseif end false for function if in local nil not or repeat return then true until while continue self".split(" "));
const LIBRARIES = { table: 1, string: 1, math: 1, task: 1, coroutine: 1, os: 1, CFrame: 1, Vector3: 1, UDim2: 1, Color3: 1, TweenInfo: 1, Instance: 1 };
/** Methods of things in Roblox that hardly anybody else has. */
const OF_ROBLOX = new Set("GetService FindFirstChild WaitForChild FindFirstChildOfClass FindFirstChildWhichIsA FindFirstAncestor GetChildren GetDescendants IsA GetAttribute SetAttribute GetPlayers GetPlayerFromCharacter GetPropertyChangedSignal PivotTo GetPivot LoadAnimation FireClient FireAllClients GetDataStore GetTagged TakeDamage MoveTo Raycast SetCore PlayLocalSound GetMouse".split(" "));

/** Every place of a script where a mistake can be planted: what it replaces, and by what. */
export function placesFor(source, { modules = new Set() } = {}) {
	const all = words(source);
	const places = [];
	const add = (kind, word, text) => places.push({ kind, index: word.index, length: word.text.length, text, name: word.text });
	const wrong = (word) => `${word.text}Qx`;
	const required = new Set();
	const made = new Set();
	const locals = new Map();
	// "type Cart = Types.Cart" names no variable. The rest of a longer type is on lines of its own, up to the last bracket.
	const types = [...source.matchAll(/^[ \t]*(?:export[ \t]+)?type[ \t]+\w+[^\n=]*=[ \t]*(?:\{[\s\S]*?\n\}|[^\n]*(?:\n[ \t]*[|&][^\n]*)*)/gm)].map(({ 0: text, index }) => [index, index + text.length]);
	const isType = ({ index }) => types.some(([first, end]) => first <= index && index < end);
	all.forEach((word, at) => {
		const [next, second, third, fourth] = [all[at + 1], all[at + 2], all[at + 3], all[at + 4]];
		if (word.text === "local" && isName(next)) {
			locals.set(next.text, (locals.get(next.text) ?? 0) + 1);
			if (second?.text === "=" && third?.text === "require") required.add(next.text);
			if (second?.text === "=" && third?.text === "Instance" && all[at + 5]?.text === "new" && all[at + 6]?.text === "(") made.add(next.text);
		}
		const before = all[at - 1]?.text;
		const isAlone = before !== "." && before !== ":" && before !== "::" && before !== "local" && before !== "function";
		if (!isName(word) || !isAlone) return;
		// Something that is asked about first may be missing on purpose.
		const isAsked = ["if", "elseif", "and", "or", "not", "pcall", "type", "typeof"].includes(before) || ["pcall", "type", "typeof", "xpcall"].includes(all[at - 2]?.text);
		if (isAsked) return;
		if (next?.text === "." && isName(second) && third?.text === "(") {
			if (required.has(word.text)) add("function of a module", second, wrong(second));
			else if (LIBRARIES[word.text] && !locals.has(word.text)) add("function of a library", second, wrong(second));
		}
		if (next?.text === ":" && isName(second) && third && /^[("'{]/.test(third.text)) {
			if (required.has(word.text)) add("method of a module", second, wrong(second));
			else if (OF_ROBLOX.has(second.text)) {
				add("method of Roblox", second, wrong(second));
				add("a dot instead of a colon", next, ".");
			}
		}
		if (word.text === "Enum" && next?.text === "." && isName(second) && third?.text === "." && isName(fourth)) add("item of an enum", fourth, wrong(fourth));
		if (word.text === "GetService") return;
		if (made.has(word.text) && next?.text === "." && isName(second) && third?.text === "=") add("property of a new thing", second, wrong(second));
		// "cart.items", "cart(...)" and "cart:sell(...)", but not "cart: Cart", which is a type.
		const isUsed = next?.text === "." || next?.text === "(" || (next?.text === ":" && isName(second) && third && /^[("'{]/.test(third.text));
		if (locals.has(word.text) && isUsed && !isType(word)) add("name of a variable", word, wrong(word));
	});
	all.forEach((word, at) => {
		if (word.text === "GetService" && all[at - 1]?.text === ":" && all[at + 1]?.text === "(" && /^["']/.test(all[at + 2]?.text ?? "")) {
			const text = all[at + 2].text;
			add("name of a service", all[at + 2], `${text.slice(0, -1)}Qx${text.at(-1)}`);
		}
	});
	return places;
}

const next = (seed) => () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32;

async function main() {
	const { values } = parseArgs({ options: { program: { type: "string" }, rounds: { type: "string", default: "4" }, seed: { type: "string", default: "1" }, missed: { type: "string" }, kind: { type: "string" } } });
	const projects = readProjects().filter(({ set }) => set === "open").flatMap((project) => {
		const { problem, folder, scripts } = fetchProject(project);
		if (problem) throw new Error(problem);
		const places = placesOf(folder, scripts);
		// Packages of others and scripts that no game runs would count things that few people write.
		const own = scripts.filter((script) => !/(^|\/)(node_modules|_Index|Packages|DevPackages|roblox_packages|lune|tests?|__tests__)\/|\.(spec|test|story)\.luau?$/i.test(script));
		return [{ name: project.name, folder, scripts, places, own }];
	});
	const folder = mkdtempSync(join(tmpdir(), "crc-planted-"));
	const line = ({ name, folder, places }, script, file) => `${name}\t${nameOf(script)}\t${file ?? join(folder, script)}\t${places.get(script) ?? ""}\n`;
	const check = (list) =>
		new Promise((done, failed) => {
			const child = spawn(values.program, [], { stdio: ["pipe", "pipe", "inherit"] });
			let out = "";
			child.stdout.setEncoding("utf8").on("data", (text) => (out += text));
			child.on("close", (status) => (status === 0 ? done(out.split("\n").filter(Boolean).map((line) => JSON.parse(line))) : failed(new Error(`status ${status}`))));
			child.stdin.end(list);
		});
	const key = ({ script, line }) => `${script}:${line}`;
	const counts = new Map();
	const missed = [];
	const jobs = projects.map((project, number) => async () => {
		const known = new Set((await check(project.scripts.map((script) => line(project, script)).join(""))).map(key));
		const sources = new Map(project.own.map((script) => [script, readFileSync(join(project.folder, script), "utf8")]));
		const all = [...sources].flatMap(([script, source]) => placesFor(source).map((place) => ({ script, ...place }))).filter(({ kind }) => !values.kind || kind === values.kind);
		const kinds = [...new Set(all.map(({ kind }) => kind))].sort();
		const random = next(Number(values.seed) * 1000 + number);
		for (let round = 0; round < Number(values.rounds); round++) {
			// One mistake in a script, and one of each kind in turn, so that a frequent kind doesn't crowd out the others.
			const planted = new Map();
			for (let tries = 0; tries < kinds.length * 4; tries++) {
				const kind = kinds[(tries + round) % kinds.length];
				const some = all.filter((place) => place.kind === kind && !planted.has(place.script));
				if (some.length) planted.set(...[some[Math.floor(random() * some.length)]].map((place) => [place.script, place])[0]);
			}
			const text = project.scripts.map((script) => {
				const place = planted.get(script);
				if (!place) return line(project, script);
				const source = sources.get(script);
				const file = join(folder, `${number}-${round}-${planted.size}-${[...planted.keys()].indexOf(script)}.luau`);
				writeFileSync(file, source.slice(0, place.index) + place.text + source.slice(place.index + place.length));
				place.line = source.slice(0, place.index).split("\n").length;
				place.code = source.split("\n")[place.line - 1].trim();
				return line(project, script, file);
			});
			const found = new Set((await check(text.join(""))).map(key));
			for (const place of planted.values()) {
				const at = `${nameOf(place.script)}:${place.line}`;
				if (known.has(at)) continue;
				const count = counts.get(place.kind) ?? counts.set(place.kind, { found: 0, missed: 0 }).get(place.kind);
				if (found.has(at)) count.found++;
				else {
					count.missed++;
					missed.push([place.kind, project.name, `${place.script}:${place.line}`, place.name, place.code].join("\t"));
				}
			}
		}
	});
	const worker = async () => {
		while (jobs.length) await jobs.shift()();
	};
	mkdirSync(folder, { recursive: true });
	try {
		await Promise.all(cpus().map(worker));
	} finally {
		rmSync(folder, { recursive: true });
	}
	const row = (name, { found, missed }) => console.log(`${name.padEnd(28)} ${found} of ${found + missed} found, ${Math.round((100 * found) / (found + missed))}% (${percent(interval(found, found + missed))})`);
	for (const [kind, count] of [...counts].sort()) row(kind, count);
	const sum = (what) => [...counts.values()].reduce((all, count) => all + count[what], 0);
	row("all kinds", { found: sum("found"), missed: sum("missed") });
	if (values.missed) writeFileSync(values.missed, `${missed.sort().join("\n")}\n`);
}

if (import.meta.main ?? process.argv[1] === import.meta.filename) await main();
