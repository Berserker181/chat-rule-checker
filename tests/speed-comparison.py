#!/usr/bin/env python3
"""Compares how long different tools need to check the same Luau code. docs/benchmarks.md explains the results.

    python3 tests/speed-comparison.py --code FOLDER [--rounds 7] [--save FILE.json]
        --ours sharp-luau [--selene selene] [--analyze luau-analyze] [--lsp luau-lsp --types globalTypes.d.luau]

Only the .lua and .luau files are used, copied to a folder of their own, so that no project's settings count. Every tool
gets the same files. The tools run one after another in each round, and each round starts with another one. Round 0
warms up and isn't counted. Needs Linux or a Mac, because Windows can't tell the memory of a program that has ended.
"""
import argparse, json, os, platform, shutil, socket, statistics, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--code", required=True, action="append")
parser.add_argument("--rounds", type=int, default=7)
parser.add_argument("--save")
for tool in ("ours", "selene", "analyze", "lsp", "types"):
    parser.add_argument("--" + tool, required=tool == "ours", type=lambda path: str(Path(path).resolve()))
args = parser.parse_args()

# selene knows plain Luau. These are the names that Roblox adds, so that it doesn't report each use of them.
ROBLOX = """game workspace script plugin shared Instance Enum Color3 BrickColor Vector2 Vector3 Vector2int16 Vector3int16 CFrame
UDim UDim2 Rect Region3 Region3int16 Ray TweenInfo NumberRange NumberSequence NumberSequenceKeypoint ColorSequence
ColorSequenceKeypoint PhysicalProperties RaycastParams OverlapParams Random DateTime Axes Faces Font PathWaypoint
CatalogSearchParams FloatCurveKey RotationCurveKey DockWidgetPluginGuiInfo SharedTable Content task tick time wait spawn delay
warn settings elapsedTime version UserSettings PluginManager buffer vector""".split()

work = Path(tempfile.mkdtemp(prefix="speed-"))
code = work / "code"
files = []
for folder in args.code:
    folder = Path(folder).resolve()
    for file in sorted(folder.rglob("*")):
        if file.suffix in (".lua", ".luau") and file.is_file() and not file.is_symlink():
            to = code / folder.name / file.relative_to(folder)
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(file, to)
            files.append(str(to.relative_to(code)))
if not files:
    sys.exit("There are no Luau files in that folder.")
texts = [(code / file).read_bytes() for file in files]
lines = sum(text.count(b"\n") for text in texts)

(work / "settings").mkdir()
(work / "settings" / "selene.toml").write_text('std = "roblox-names"\n')
(work / "settings" / "roblox-names.yml").write_text(
    "---\nbase: luau\nglobals:\n" + "".join(f"  {name}:\n    any: true\n" for name in ROBLOX))


def ended(process, started):
    """Waits, and answers the seconds, the processor's seconds and the most memory in MB."""
    _, status, used = os.wait4(process.pid, 0)
    seconds = time.perf_counter() - started
    process.returncode = os.waitstatus_to_exitcode(status)
    unit = 1024 if platform.system() == "Linux" else 1024 * 1024
    return seconds, used.ru_utime + used.ru_stime, used.ru_maxrss / unit


def command(*words, cwd=code):
    def run():
        with open(work / "output", "wb") as output:
            started = time.perf_counter()
            process = subprocess.Popen(words, cwd=cwd, stdout=output, stderr=subprocess.STDOUT)
            seconds, processor, memory = ended(process, started)
        if process.returncode not in (0, 1):
            sys.exit(f"{words[0]} ended with {process.returncode}: {(work / 'output').read_text(errors='replace')[-2000:]}")
        return seconds, processor, memory, (work / "output").read_bytes().count(b"\n")
    return run


edits = []
web = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def whole_game():
    """What a click in Roblox Studio does: start, send every script, check them together."""
    with socket.socket() as free:
        free.bind(("127.0.0.1", 0))
        port = free.getsockname()[1]

    def ask(path, body):
        request = urllib.request.Request(f"http://127.0.0.1:{port}{path}", json.dumps(body).encode(), {"X-Sharp-Luau": "1"})
        answer = json.load(web.open(request, timeout=300))
        if "error" in answer:
            sys.exit(answer["error"])
        return answer

    started = time.perf_counter()
    process = subprocess.Popen([args.ours, "serve", "--port", str(port)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    while True:
        try:
            check = ask("/start", {"protocol": 4})["check"]
            break
        except OSError:
            if time.perf_counter() - started > 10:
                sys.exit("The checker didn't start.")
            time.sleep(0.002)
    objects, scripts = in_studio()
    for at in range(0, max(len(objects), len(scripts)), 100):
        ask("/scripts", {"check": check, "objects": objects[at : at + 100], "scripts": scripts[at : at + 100]})
    answer = ask("/check", {"check": check, "numbers": [], "items": []})
    seconds = time.perf_counter() - started
    if answer["scripts"] != len(files):
        sys.exit(f"Only {answer['scripts']} of {len(files)} scripts were checked.")
    # Then about 20 scripts from all over the project get a new first line, with a check after each.
    for at in range(0, len(scripts), max(1, len(scripts) // 20)):
        scripts[at]["source"] = "local Edited = 1\n" + scripts[at]["source"]
        scripts[at]["text"] += 1_000_000
        before = time.perf_counter()
        ask("/scripts", {"check": check, "scripts": [scripts[at]]})
        ask("/check", {"check": check, "numbers": [], "items": []})
        edits.append(time.perf_counter() - before)
    ask("/stop", {})
    _, processor, memory = ended(process, started)
    return seconds, processor, memory, len(answer["findings"])


def in_studio():
    """The files as scripts and folders of a game. An "init" file is the folder that it is in, as Rojo does it."""
    taken = set()
    objects, scripts, known = [{"id": 0, "name": "ReplicatedStorage", "class": "ReplicatedStorage"}], [], {(): 0}

    def number(place):
        if place not in known:
            parent = number(place[:-1])
            known[place] = len(known)
            if place not in inits:
                objects.append({"id": known[place], "name": place[-1], "class": "Folder", "parent": parent})
        return known[place]

    def named(file):
        *folders, name = file.split("/")
        name = name.rsplit(".", 1)[0]
        kind = "Script" if name.endswith(".server") else "LocalScript" if name.endswith(".client") else "ModuleScript"
        name = name.removesuffix(".server").removesuffix(".client")
        return tuple(folders) if name == "init" else (*folders, name), kind

    inits = {named(file)[0] for file in files}
    for file in files:
        place, kind = named(file)
        own = number(place)
        if own in taken:  # two files with one name in one folder
            own = known[(*place, file)] = len(known)
        taken.add(own)
        source = (code / file).read_text(errors="replace")
        scripts.append({"id": own, "name": place[-1], "class": kind, "parent": number(place[:-1]), "text": own + 1, "source": source})
    return objects, scripts


tools = {
    "Chat Rule Checker, each script (sharp-luau check)": command(args.ours, "check", *files),
    "Chat Rule Checker, whole game (as in Studio)": whole_game,
}
if args.selene:
    paths = [str(code / file) for file in files]
    tools["selene"] = command(args.selene, "--display-style=quiet", "--no-exclude", *paths, cwd=work / "settings")
    tools["selene, one thread"] = command(args.selene, "--num-threads=1", "--display-style=quiet", "--no-exclude", *paths, cwd=work / "settings")
if args.analyze:
    tools["luau-analyze"] = command(args.analyze, *files)
    tools["luau-analyze, older type checker"] = command(args.analyze, "--solver=old", *files)
if args.lsp:
    types = ["--definitions=@roblox=" + args.types] if args.types else []
    tools["luau-lsp"] = command(args.lsp, "analyze", *types, *files)
    tools["luau-lsp, newest Luau features off"] = command(args.lsp, "analyze", "--no-flags-enabled", *types, *files)

runs = {name: [] for name in tools}
order = list(tools)
for number in range(args.rounds + 1):
    for name in order:
        result = tools[name]()
        if number:
            runs[name].append(result)
    if number == 0:
        edits.clear()
    order = order[1:] + order[:1]

print(f"{len(files):,} files, {lines:,} lines, {sum(map(len, texts)) / 1e6:.1f} MB; {args.rounds} rounds\n")
print("| Tool | Middle time | Fastest to slowest | Processor time | Most memory |\n|---|---:|---:|---:|---:|")
for name, results in sorted(runs.items(), key=lambda one: statistics.median(run[0] for run in one[1])):
    times = [run[0] for run in results]
    print(f"| {name} | {statistics.median(times):.2f} s | {min(times):.2f} to {max(times):.2f} s "
          f"| {statistics.median(run[1] for run in results):.2f} s | {max(run[2] for run in results):.0f} MB |")
print(f"\nChat Rule Checker, again after an edit of one script: {statistics.median(edits) * 1000:.0f} ms in the middle, "
      f"{max(edits) * 1000:.0f} ms at most ({len(edits)} edits)")
print("\nLines of output or findings (only to see that each tool worked, not to compare):")
for name, results in runs.items():
    print(f"  {name}: {results[-1][3]:,}")
if args.save:
    Path(args.save).write_text(json.dumps({"files": len(files), "lines": lines, "rounds": args.rounds, "computer": platform.platform(),
        "columns": ["seconds", "processor seconds", "most memory in MB", "lines of output"], "runs": runs, "seconds after an edit": edits}, indent=1) + "\n")
shutil.rmtree(work)
