// Starts the download the way a person does, and looks whether it puts the plugin into Studio's folder and answers the
// plugin. Usage: node tests/exe-start.mjs
// On Windows that is dist/ChatRuleChecker.exe. On a Mac and on Linux it unpacks what build-downloads.mjs has built.
// With Wine: xvfb-run node tests/exe-start.mjs wine64. That says something about the program, but not that Windows agrees.
// It uses a made-up folder instead of Studio's own. It stops if a checker already runs, because starting this one
// would end that one.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { request } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const [wine] = process.argv.slice(2);
const system = wine ? "win32" : process.platform;
const PORT = 34910;

/** Asks the program for something. Gives the status and the answer, or null if nobody answers. */
const ask = (path, body) =>
	new Promise((resolve) => {
		const text = JSON.stringify(body);
		const asked = request({ host: "127.0.0.1", port: PORT, path, method: "POST", timeout: 5000, headers: { Host: `localhost:${PORT}`, "X-Sharp-Luau": "1", "Content-Length": Buffer.byteLength(text) } }, (answer) => {
			let all = "";
			answer.on("data", (part) => (all += part)).on("end", () => resolve({ status: answer.statusCode, body: all }));
		});
		asked.on("timeout", () => asked.destroy()).on("error", () => resolve(null));
		asked.end(text);
	});
const fail = (why) => {
	console.log(`FAILED: ${why}`);
	process.exitCode = 1;
};

if (await ask("/start", {})) {
	console.log("NOT RUN: a checker already runs on this computer, and starting this one would stop it.");
	process.exit(3);
}
const folder = mkdtempSync(join(tmpdir(), "crc-exe-"));
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
/** Runs a command to its end. Gives what it wrote, or null if it failed. */
const say = (command, args) => {
	const { status, stdout } = spawnSync(command, args, { encoding: "utf8" });
	return status === 0 ? stdout.trim() : null;
};
let exe = join(root, "dist/ChatRuleChecker.exe");
let local = folder;
let env = { ...process.env, LOCALAPPDATA: folder };
let app = null;
if (system === "darwin") {
	if (say("ditto", ["-x", "-k", join(root, "downloads/ChatRuleChecker-mac.zip"), folder]) === null) throw new Error("run node build-downloads.mjs mac first");
	app = join(folder, "Chat Rule Checker.app");
	exe = join(app, "Contents/MacOS/ChatRuleChecker");
	if (say("codesign", ["--verify", "--strict", app]) === null) fail("the signature of the app is broken");
	if (say("lipo", ["-archs", exe])?.split(" ").sort().join() !== "arm64,x86_64") fail("the app isn't for both kinds of Mac");
	local = join(folder, "Documents");
} else if (system !== "win32") {
	if (say("tar", ["-xzf", join(root, "downloads/ChatRuleChecker-linux.tar.gz"), "-C", folder]) === null) throw new Error("run node build-downloads.mjs linux first");
	exe = join(folder, "ChatRuleChecker/ChatRuleChecker");
	if (!say(join(folder, "ChatRuleChecker/sharp-luau"), ["--version"])?.startsWith("sharp-luau ")) fail("sharp-luau doesn't start");
	env = { PATH: process.env.PATH, HOME: folder };
	// Where Vinegar has what is in %LOCALAPPDATA% on Windows.
	local = join(folder, ".local/share/vinegar/appdata");
}
if (wine) {
	// A Windows of its own. It sets LOCALAPPDATA itself, and stops with some variables of other programs.
	const { HOME, PATH, DISPLAY, XAUTHORITY } = process.env;
	env = { HOME, PATH, DISPLAY, XAUTHORITY, WINEDEBUG: "-all", WINEPREFIX: join(folder, "wine") };
	const { stdout, error } = spawnSync(wine, ["cmd", "/c", "echo %LOCALAPPDATA%"], { env, encoding: "utf8" });
	const path = stdout?.match(/C:\\(.*)/)?.[1].trim();
	if (!path) throw error ?? new Error(`${wine} doesn't work`);
	local = join(env.WINEPREFIX, "drive_c", ...path.split("\\"));
}
mkdirSync(join(local, "Roblox"), { recursive: true });
// "open" is what a double click does. It ends as soon as the app has started.
const program = app ? spawn("open", ["--env", `HOME=${folder}`, app], { stdio: "inherit" }) : wine ? spawn(wine, [exe], { env, stdio: "ignore", detached: true }) : spawn(exe, { env, stdio: "ignore", detached: system !== "win32" });
let problem = null;
program.on("error", (error) => (problem = error.message));
program.on("exit", (code) => {
	if (!app || code !== 0) problem ??= `it ended by itself with status ${code}`;
});

/** The programs of this app that run, without the message. */
const running = () => say("pgrep", ["-f", exe])?.split("\n") ?? [];
/** After "Keep running", the app itself has to end, because a Mac doesn't open an app twice. The checker goes on. */
async function answerMessage() {
	const [first] = running();
	const message = say("pgrep", ["-P", first, "osascript"]);
	if (!message) return fail("the app shows no message");
	// Nobody can press a button here. A message that is gone without an answer counts as "Keep running".
	process.kill(Number(message), "SIGKILL");
	for (let tries = 0; tries < 20 && running().includes(first); tries++) await pause(500);
	if (running().includes(first)) return fail("the app doesn't end after the message, so nobody could open it again");
	if (!(await ask("/start", { protocol: 4, oldest: 4, window: "exe-start-2" }))) return fail("the checker doesn't go on in the background");
	// Opening it again takes over from the one in the background, and shows the message again.
	const [background] = running();
	say("open", ["--env", `HOME=${folder}`, app]);
	for (let tries = 0; tries < 20 && running().includes(background); tries++) await pause(500);
	if (running().includes(background) || !running().length) fail("opening the app again doesn't take over");
}
try {
	let start = null;
	for (let tries = 0; tries < 120 && !start && !problem; tries++) {
		await pause(500);
		start = await ask("/start", { protocol: 4, oldest: 4, window: "exe-start" });
	}
	if (!start) fail(problem ?? "it doesn't answer after a minute");
	else if (start.status !== 200) fail(`it answers ${start.status}: ${start.body}`);
	else {
		const { check } = JSON.parse(start.body);
		await ask("/scripts", {
			check, revision: 1,
			scripts: [{ id: 2, name: "Spinner", class: "Script", parent: 1, text: 1, source: "while true do\n\tprint(1)\nend" }],
			objects: [{ id: 1, name: "Workspace", class: "Workspace" }],
		});
		const answer = await ask("/check", { check, revision: 1, count: 1, numbers: [], items: [] });
		const rules = JSON.parse(answer?.body ?? "{}").findings?.map((finding) => finding.rule);
		if (rules?.join() !== "freezing-loop") fail(`it should find one freezing loop, but says ${answer?.body}`);
		const installed = join(local, "Roblox/Plugins/ChatRuleChecker.rbxmx");
		if (!existsSync(installed)) fail("it didn't put the plugin into the folder");
		else if (!readFileSync(installed).equals(readFileSync(join(root, "dist/ChatRuleChecker.rbxmx")))) fail("it installed another plugin than the one in dist/");
	}
	if (app && !process.exitCode) await answerMessage();
	if (!process.exitCode) console.log(`The program ${wine ? `starts under ${wine}` : "starts"}, installs this plugin and finds a problem`);
} finally {
	program.removeAllListeners("exit");
	if (app) {
		for (const one of running()) {
			spawnSync("pkill", ["-P", one]);
			spawnSync("kill", ["-9", one]);
		}
	} else if (process.platform === "win32") spawnSync("taskkill", ["/pid", `${program.pid}`, "/t", "/f"]);
	else if (program.pid) try { process.kill(-program.pid, "SIGKILL"); } catch { /* It already ended. */ }
	if (wine) spawnSync("wineserver64", ["-k"], { env });
	await pause(1000);
	rmSync(folder, { recursive: true, force: true });
}
