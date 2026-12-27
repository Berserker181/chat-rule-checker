// Gives other names to what modules of public projects give, and looks at whether anything else changes.
// Usage: node tests/renames.mjs [--rounds 10] [--seed 1] [--only PROJECT] [--left FILE]
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { fetchProject, listOf, readProjects } from "./accuracy/projects.mjs";

const { values: options } = parseArgs({
	options: { rounds: { type: "string", default: "10" }, seed: { type: "string", default: "1" }, only: { type: "string" }, left: { type: "string" } },
});
// The reserved ones are for the end of a phase, so nobody sees them here.
const wanted = readProjects().filter((project) => project.set !== "reserved" && (!options.only || project.name === options.only));
if (!wanted.length) throw new Error(`no open project is called ${options.only}`);
const projects = [];
for (const project of wanted) {
	const { problem, folder, scripts } = fetchProject(project);
	if (problem) throw new Error(problem);
	projects.push({ ...project, folder, scripts });
}
const folder = mkdtempSync(join(tmpdir(), "renames-"));
try {
	const list = join(folder, "projects.txt");
	writeFileSync(list, listOf(projects));
	const args = ["test", "--release", "--test", "uses", "--", "--ignored", "--nocapture", "new_names_in"];
	const env = { ...process.env, PROJECTS: list, ROUNDS: options.rounds, SEED: options.seed, ...(options.left && { LEFT: options.left }) };
	const { status } = spawnSync("cargo", args, { cwd: join(import.meta.dirname, "../sharp-luau"), env, stdio: "inherit" });
	process.exitCode = status ?? 1;
} finally {
	rmSync(folder, { recursive: true, force: true });
}
