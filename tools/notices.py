"""Writes THIRD-PARTY-NOTICES.md: every library in the app, on all three systems, with the text of its license."""
import collections, json, pathlib, re, subprocess
root = pathlib.Path(__file__).parent.parent
libs = {}
for t in ("x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-unknown-linux-gnu"):
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", t], cwd=root, capture_output=True, check=True).stdout)
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}; todo = [m["resolve"]["root"]]; seen = set()
    while todo:                                              # only what ends up in the program, not what builds or tests it
        i = todo.pop()
        if i in seen: continue
        seen.add(i); todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for p in m["packages"]:
        if p["id"] in seen and p["source"]: libs[p["name"], p["version"]] = p
texts = collections.OrderedDict(); bare = []
for (name, version), p in sorted(libs.items()):
    d = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in d.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name))
    lic = p["license"] or "see its text"
    if "MIT" in lic and any("mit" in f.name.lower() for f in files): files = [f for f in files if "mit" in f.name.lower() or "notice" in f.name.lower()]
    if not files: bare.append((name, version, lic, p["repository"]))
    for f in files:
        t = f.read_text(encoding="utf8", errors="replace").replace("\r", "").strip()
        texts.setdefault(re.sub(r"\s+", " ", t), [t, []])[1].append(f"{name} {version} ({lic})")
out = ["# What Umber is built with", "", "Umber itself is under the GNU General Public License 3, in LICENSE. It contains the work of others, under these terms.", "",
       "## Fluent System Icons (MIT)", "", "The icons in the window. Copyright (c) 2020 Microsoft Corporation. The MIT license, as printed below.", "",
       "## Libraries without a license file of their own", ""] + [f"- {n} {v}, {l}, {r}" for n, v, l, r in bare] + [""]
for t, who in texts.values(): out += ["## " + ", ".join(sorted(set(who))), "", "```text", t.replace("```", "'''"), "```", ""]
(root / "THIRD-PARTY-NOTICES.md").write_text("\n".join(out), encoding="utf8", newline="\n"); print(len(libs), "libraries,", len(texts), "texts,", len(bare), "without")
