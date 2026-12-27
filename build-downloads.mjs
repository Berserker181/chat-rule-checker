// Builds the download for a Mac or for Linux, into downloads/. Run: node build-downloads.mjs [mac|linux]
// Each is built on its own system. The one for a Mac needs what comes with Xcode, and once:
// rustup target add aarch64-apple-darwin x86_64-apple-darwin
// The one for Linux can need the glibc of the computer that builds it, so GitHub doesn't build it on its newest Ubuntu.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { version } from "./tests/release.mjs";

const root = import.meta.dirname;
const rust = join(root, "sharp-luau");
const out = join(root, "downloads");
export const MAC = "ChatRuleChecker-mac.zip";
export const LINUX = "ChatRuleChecker-linux.tar.gz";
const APP = "Chat Rule Checker.app";
const OLDEST_MAC = "11.0";

const run = (command, args, options = {}) => execFileSync(command, args, { stdio: "inherit", ...options });

/** Builds programs for a kind of computer. Gives the folder with them. */
function build(target, programs) {
	run("cargo", ["build", "--release", "--locked", "--target", target, ...programs.flatMap((name) => ["--bin", name])], {
		cwd: rust,
		// Without the paths of this computer in it, and without what only a debugger needs.
		env: { ...process.env, RUSTFLAGS: `--remap-path-prefix ${homedir()}=.`, CARGO_PROFILE_RELEASE_STRIP: "true", CARGO_PROFILE_RELEASE_DEBUG: "0", MACOSX_DEPLOYMENT_TARGET: OLDEST_MAC },
	});
	return join(rust, "target", target, "release");
}

/** An empty folder in downloads/. */
function empty(name) {
	const folder = join(out, name);
	rmSync(folder, { recursive: true, force: true });
	mkdirSync(folder, { recursive: true });
	return folder;
}

/** What Rust programs with parts of Luau have to come with. */
function licences(folder) {
	for (const name of ["LICENSE-MIT", "LICENSE-APACHE"]) copyFileSync(join(root, name), join(folder, name));
	copyFileSync(join(rust, "NOTICE"), join(folder, "NOTICE"));
}

/** The description of the app. A Mac only takes up to three numbers as a version. */
export const infoOf = (full) => `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key><string>io.github.berserker181.chat-rule-checker</string>
	<key>CFBundleName</key><string>Chat Rule Checker</string>
	<key>CFBundleExecutable</key><string>ChatRuleChecker</string>
	<key>CFBundleIconFile</key><string>logo</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>${full.split("-")[0]}</string>
	<key>CFBundleVersion</key><string>${full.split("-")[0]}</string>
	<key>LSMinimumSystemVersion</key><string>${OLDEST_MAC}</string>
	<key>LSUIElement</key><true/>
	<key>NSDocumentsFolderUsageDescription</key><string>Roblox Studio keeps its plugins in your Documents folder. The checker puts its plugin there.</string>
</dict>
</plist>
`;

function mac() {
	// One app for both kinds of Mac.
	const programs = ["aarch64-apple-darwin", "x86_64-apple-darwin"].map((target) => join(build(target, ["ChatRuleChecker"]), "ChatRuleChecker"));
	const folder = empty("mac");
	const app = join(folder, APP);
	const contents = join(app, "Contents");
	for (const part of ["MacOS", "Resources"]) mkdirSync(join(contents, part), { recursive: true });
	run("lipo", ["-create", ...programs, "-output", join(contents, "MacOS/ChatRuleChecker")]);
	writeFileSync(join(contents, "Info.plist"), infoOf(version()));
	licences(join(contents, "Resources"));
	const icons = join(out, "logo.iconset");
	rmSync(icons, { recursive: true, force: true });
	mkdirSync(icons);
	// The logo has 512 points, so there is no larger one.
	for (const size of [16, 32, 128, 256, 512]) {
		run("sips", ["-z", size, size, join(root, "docs/logo.png"), "--out", join(icons, `icon_${size}x${size}.png`)].map(String), { stdio: "ignore" });
		if (size < 512) run("sips", ["-z", size * 2, size * 2, join(root, "docs/logo.png"), "--out", join(icons, `icon_${size}x${size}@2x.png`)].map(String), { stdio: "ignore" });
	}
	run("iconutil", ["-c", "icns", icons, "-o", join(contents, "Resources/logo.icns")]);
	rmSync(icons, { recursive: true });
	// Not Apple's signature, which costs money each year. But a Mac calls an app without any "damaged".
	run("codesign", ["--force", "--sign", "-", app]);
	run("codesign", ["--verify", "--strict", app]);
	rmSync(join(out, MAC), { force: true });
	run("ditto", ["-c", "-k", "--keepParent", app, join(out, MAC)]);
	return MAC;
}

const LINUX_TEXT = `Chat Rule Checker for Linux

You need Roblox Studio in Vinegar (https://vinegarhq.org). Roblox itself has no Studio for Linux.

1. Open Studio once, so that its folders are there. Then close it.
2. Open a terminal in this folder and start:  ./ChatRuleChecker
   It puts the plugin into Studio. Keep the terminal open while you use the plugin.
3. Open your game in Studio, then the Plugins tab, and click "Check game".

If it doesn't find Studio, put ChatRuleChecker.rbxmx into Studio's Plugins folder yourself.

sharp-luau is the same checker for the command line, without Studio:  ./sharp-luau --help
`;

function linux() {
	const programs = ["ChatRuleChecker", "sharp-luau"];
	const from = build("x86_64-unknown-linux-gnu", programs);
	const folder = empty("ChatRuleChecker");
	for (const name of programs) copyFileSync(join(from, name), join(folder, name));
	copyFileSync(join(root, "dist/ChatRuleChecker.rbxmx"), join(folder, "ChatRuleChecker.rbxmx"));
	writeFileSync(join(folder, "README.txt"), LINUX_TEXT);
	licences(folder);
	run("tar", ["--owner=0", "--group=0", "--numeric-owner", "--sort=name", "-czf", join(out, LINUX), "-C", out, "ChatRuleChecker"]);
	return LINUX;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
	const kinds = { mac: ["darwin", mac], linux: ["linux", linux] };
	const wanted = process.argv[2] ?? (process.platform === "darwin" ? "mac" : "linux");
	const [system, make] = kinds[wanted] ?? [];
	if (system !== process.platform) throw new Error("Usage: node build-downloads.mjs mac, on a Mac, or linux, on Linux");
	mkdirSync(out, { recursive: true });
	const name = make();
	console.log(`Built downloads/${name} (${Math.round(readFileSync(join(out, name)).length / 1024)} KB)`);
}
