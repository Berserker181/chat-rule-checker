// Runs scripts in official Luau as they were, and after they were written in a simpler way, and compares what they print.
//
// Usage: node tests/agreement/rewrites.mjs --luau PROGRAM FOLDER
// FOLDER has before.luau and after.luau, made by sharp-luau/tests/simpler_hold.rs with PAIRS=FOLDER.
import { execFile } from "node:child_process";
import { join, resolve } from "node:path";
import { parseArgs, promisify } from "node:util";

const { values, positionals } = parseArgs({ options: { luau: { type: "string" } }, allowPositionals: true });
if (!values.luau || positionals.length !== 1) throw new Error("Usage: node tests/agreement/rewrites.mjs --luau PROGRAM FOLDER");
const [folder] = positionals;

/** What each script printed, by the number of its round. */
async function rounds(name, level) {
	const { stdout } = await promisify(execFile)(resolve(values.luau), [`-O${level}`, name], { cwd: folder, encoding: "latin1", maxBuffer: 2 ** 30 });
	return new Map(stdout.split(/^round /m).slice(1).map((part) => [Number(part.slice(0, part.indexOf("\n"))), part]));
}

let wrong = 0;
let count = 0;
for (const level of [0, 1, 2]) {
	const [before, after] = await Promise.all(["before.luau", "after.luau"].map((name) => rounds(name, level)));
	if (before.size === 0 || before.size !== after.size) throw new Error(`${before.size} scripts before and ${after.size} after, in ${join(folder)}`);
	count = before.size;
	for (const [round, text] of before) {
		if (after.get(round) === text) continue;
		const [a, b] = [text, after.get(round) ?? ""].map((all) => all.split("\n"));
		const at = a.findIndex((line, index) => line !== b[index]);
		if (++wrong <= 5) console.log(`SEED=${round} differs at level ${level}\n  before: ${a[at]}\n  after:  ${b[at]}`);
	}
}
console.log(`${count} rewritten scripts in official Luau at three levels: ${wrong === 0 ? "all did the same as before" : `${wrong} did something else`}`);
process.exitCode = wrong === 0 ? 0 : 1;
