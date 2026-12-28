// Turns labels and findings into numbers: how often a rule is right, and how much it finds.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const CAUSES = ["check not seen", "name guess", "wrong side", "wrong module", "value replaced", "library", "other"];
const VERDICTS = ["right", "wrong", "unsure"];

/** The lines of labels.tsv. Throws if one of them can't mean anything. */
export function readLabels(text = readFileSync(join(import.meta.dirname, "labels.tsv"), "utf8")) {
	return text.split(/\r?\n/).flatMap((line, index) => {
		if (!line || line.startsWith("#")) return [];
		const [project, rule, where, verdict, cause, note] = line.split("\t");
		const problem = !note ? "there is no note" : !VERDICTS.includes(verdict) ? `${verdict} is no verdict` : (verdict === "wrong") !== CAUSES.includes(cause) ? `"${cause}" is no cause for "${verdict}"` : null;
		if (problem) throw new Error(`labels.tsv, line ${index + 1}: ${problem}`);
		return [{ project, rule, where, verdict, cause, note, line: index + 1 }];
	});
}

/** The findings that somebody has looked at: project, rule and place. */
export function readJudged(file = join(import.meta.dirname, "judged.tsv")) {
	let left = [];
	try {
		left = readFileSync(file, "utf8").split(/\r?\n/).filter((line) => line && !line.startsWith("#"));
	} catch (error) {
		if (error.code !== "ENOENT") throw error;
	}
	const all = new Set(left);
	return {
		has: (key) => all.has(key),
		save(keys) {
			for (const key of keys) all.add(key);
			const head = "# The findings in public projects that somebody has looked at. node tests/run.mjs accuracy --save-judged writes this.\n";
			writeFileSync(file, `${head}${[...new Set(keys)].sort().join("\n")}\n`);
		},
	};
}

function fits({ project, rule, where }, finding) {
	if ((project !== "*" && project !== finding.project) || rule !== finding.rule) return false;
	if (where === "*") return true;
	if (where.startsWith("note~")) return finding.note.includes(where.slice(5));
	if (where.startsWith("~")) return finding.code.includes(where.slice(1));
	const at = where.lastIndexOf(":");
	return where.slice(0, at) === finding.script && ["*", `${finding.line}`].includes(where.slice(at + 1));
}

/** The first label that fits each finding, or nothing. */
export const judge = (labels, findings) => findings.map((finding) => ({ finding, label: labels.find((label) => fits(label, finding)) }));

/**
 * Where the true share lies, with 95% certainty (Wilson). 5 of 5 is not "always": it is 57% to 100%.
 * Gives nothing if there is nothing to count.
 */
export function interval(right, all) {
	if (!all) return null;
	const z = 1.959964;
	const share = right / all;
	const middle = share + z ** 2 / (2 * all);
	const width = z * Math.sqrt((share * (1 - share)) / all + z ** 2 / (4 * all ** 2));
	const whole = 1 + z ** 2 / all;
	return [Math.max(0, (middle - width) / whole), Math.min(1, (middle + width) / whole)];
}

/** What the plan asks for: of what a rule shows, 98% is right, and of what is there, it shows 95%. */
export const TARGETS = { precision: 0.98, recall: 0.95 };

/** How many right ones it takes, next to `wrong` other ones, until even the worst case reaches `goal`. */
export function enoughFor(goal, wrong = 0) {
	let right = 1;
	while (interval(right, right + wrong)[0] < goal) right++;
	return right;
}

/**
 * Is a target met? "met" if even the worst case reaches it, "not met" if even the best case doesn't. Between them there
 * are too few labels to say it: "not measured", with the number of right ones that would be needed on top.
 */
export function target(goal, right, wrong) {
	const range = interval(right, right + wrong);
	if (range && range[1] < goal) return { state: "not met", more: null };
	const more = Math.max(0, enoughFor(goal, wrong) - right);
	return { state: more ? "not measured" : "met", more };
}

/** The rows after the last line "== when", each a rule and as many numbers as there are names. */
function readCounts(file, names, text = readFileSync(join(import.meta.dirname, file), "utf8")) {
	const lines = text.split(/\r?\n/);
	const start = lines.findLastIndex((line) => line.startsWith("== "));
	return lines.flatMap((line, index) => {
		if (index <= start || !line || line.startsWith("#")) return [];
		const [rule, ...counts] = line.split("\t");
		if (counts.length !== names.length || !counts.every((count) => /^\d+$/.test(count))) throw new Error(`${file}, line ${index + 1}: it takes a rule and ${names.length} numbers`);
		return [{ rule, ...Object.fromEntries(names.map((name, at) => [name, Number(counts[at])])) }];
	});
}

/**
 * What people said about warnings that were picked by chance, in projects that nobody had looked at: unseen.tsv. Each
 * measurement starts with a line "== when", and only the last one counts: the others are about older versions.
 */
export const readUnseen = (text) => readCounts("unseen.tsv", ["right", "wrong", "unsure"], text);

/** Mistakes that people really corrected in public projects, and whether the rule shows them in the version before: fixed.tsv. */
export const readFixed = (text) => readCounts("fixed.tsv", ["found", "missed"], text);

/** One word for how a rule stands to both targets. It never claims more than the numbers prove. */
export function standing({ right, wrong, found, missed }) {
	const [all, there] = [right + wrong, found + missed];
	if (!all && !there) return "NOT MEASURED";
	const states = [target(TARGETS.precision, right, wrong).state, target(TARGETS.recall, found, missed).state];
	if (states.includes("not met")) return "TARGET NOT MET";
	if (states.every((state) => state === "met")) return "VERIFIED TARGET MET";
	if (states.includes("met")) return "PARTIALLY VERIFIED";
	const isReached = all && there && right / all >= TARGETS.precision && found / there >= TARGETS.recall;
	return isReached ? "OBSERVED TARGET MET — INSUFFICIENT EVIDENCE" : "INSUFFICIENT LABELS";
}

const LEAST = 30;
/**
 * What the labels say about the promise of a rule (rules.rs): it is broken if even the best case is below it, and
 * proven if the worst case isn't. A rule from a later version than the first one needs that proof to be on.
 */
export function certainty({ promise, since, on }, right, wrong, first = "0.1.0") {
	const all = right + wrong;
	const range = interval(right, all);
	if (promise === null) return { state: "no promise" };
	if (range && range[1] < promise) return { state: "broken", problem: `promises ${promise * 100}%, but is right in ${percent(range)}` };
	const isNew = since !== first;
	if (isNew && on && (all < LEAST || range[0] < promise)) return { state: "too early", problem: `is new and on, with ${all} labels${range ? ` and ${percent(range)}` : ""}. It needs ${LEAST}, and to keep its promise in the worst case` };
	return { state: range && range[0] >= promise ? "proven" : "not proven" };
}

export const percent = (range) => (range ? `${range.map((share) => `${Math.round(share * 100)}%`).join(" to ")}` : "-");

/** Precision, recall and F1 with what can be said about them. */
export function shares({ right, wrong, missed }) {
	const precision = right + wrong ? right / (right + wrong) : null;
	const recall = right + missed ? right / (right + missed) : null;
	const f1 = 2 * right + wrong + missed ? (2 * right) / (2 * right + wrong + missed) : null;
	return { precision, recall, f1, precisionRange: interval(right, right + wrong), recallRange: interval(right, right + missed) };
}
