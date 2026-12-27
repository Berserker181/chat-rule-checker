// Collects the files and the text of a release, and stops if they don't belong together.
// Usage: node tests/release.mjs v2.1.0 OUTPUT_FOLDER DOWNLOADS_FOLDER
// The last one has what build-downloads.mjs built on a Mac and on Linux. The program for Windows comes from dist/.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { exeProblem, sha256 } from "./exe.mjs";

const root = join(import.meta.dirname, "..");
const FILES = ["ChatRuleChecker.exe", "ChatRuleChecker-mac.zip", "ChatRuleChecker-linux.tar.gz", "ChatRuleChecker.rbxmx"];

/** The one version of the plugin and the program. */
export const version = (folder = root) => readFileSync(join(folder, "sharp-luau/Cargo.toml"), "utf8").match(/^version = "(.+)"$/m)[1];

/** What CHANGELOG.md says about a version, or null. */
export function changes(text, wanted) {
	const parts = text.replaceAll("\r\n", "\n").split(/^## /m).slice(1);
	const part = parts.find((one) => one.split(/\s/, 1)[0] === wanted);
	return part?.slice(part.indexOf("\n")).trim() || null;
}

/** The same text for the release's own page, where a link to a file of the repository needs the whole address. */
export const forRelease = (text, tag) => text.replace(/\]\((?!https?:|#)([^)]+)\)/g, `](https://github.com/Berserker181/chat-rule-checker/blob/${tag}/$1)`);

/** Why this can't be released with that tag, or null. */
export function releaseProblem(tag, folder = root) {
	const now = version(folder);
	if (tag !== `v${now}`) return `the tag is ${tag}, but sharp-luau/Cargo.toml says ${now}`;
	if (!changes(readFileSync(join(folder, "CHANGELOG.md"), "utf8"), now)) return `CHANGELOG.md says nothing about ${now}`;
	if (!readFileSync(join(folder, "dist/ChatRuleChecker.rbxmx"), "utf8").includes(`local VERSION = "${now}"`)) return "the plugin in dist/ has another version. Run node build-exe.mjs";
	return exeProblem(folder);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
	const [tag, output, downloads] = process.argv.slice(2);
	if (!tag || !output || !downloads) throw new Error("Usage: node tests/release.mjs TAG OUTPUT_FOLDER DOWNLOADS_FOLDER");
	const problem = releaseProblem(tag);
	if (problem) throw new Error(problem);
	mkdirSync(output, { recursive: true });
	const sums = FILES.map((name) => {
		copyFileSync(join(/-(mac|linux)\./.test(name) ? downloads : join(root, "dist"), name), join(output, name));
		return `${sha256(readFileSync(join(output, name)))}  ${name}\n`;
	});
	writeFileSync(join(output, "SHA256SUMS.txt"), sums.join(""));
	const text = forRelease(changes(readFileSync(join(root, "CHANGELOG.md"), "utf8"), version()), tag);
	writeFileSync(
		join(output, "notes.md"),
		`${text}

## Download

- **Windows: ChatRuleChecker.exe.** Open it, and it puts the plugin into Roblox Studio.
- **Mac: ChatRuleChecker-mac.zip.** Unpack it and open the app inside. The first time, your Mac says that it can't check the app, because we don't pay for Apple's signature. Click **Done**, open **System Settings > Privacy & Security**, scroll down and click **Open Anyway**. Then allow it to use your Documents folder, because Studio keeps its plugins there. The app is built for both kinds of Mac, but so far it was only tried on one with an Intel chip. If it doesn't start on yours, please [tell us](https://github.com/Berserker181/chat-rule-checker/issues).
- **Linux: ChatRuleChecker-linux.tar.gz,** for Studio in [Vinegar](https://vinegarhq.org). Unpack it, and start \`./ChatRuleChecker\` in a terminal.
- ChatRuleChecker.rbxmx is only the plugin, for when the button doesn't appear.

Windows may warn that it doesn't know who made the program, because it isn't signed. SHA256SUMS.txt has the checksums of all files. To see whether your ChatRuleChecker.exe is the one from this page, run this in PowerShell in your downloads folder, and compare the result:

\`\`\`
(Get-FileHash ChatRuleChecker.exe).Hash.ToLower()
${sums[0].split(" ")[0]}
\`\`\`
`,
	);
	console.log(`${tag} is ready in ${output}`);
}
