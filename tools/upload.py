"""Puts WORKDIR/release on GitHub: uploads what is new or different, and takes away what is not in it.   python tools/upload.py WORKDIR"""
import hashlib, json, pathlib, subprocess, sys
root = pathlib.Path(__file__).parent.parent; rel = pathlib.Path(sys.argv[1]) / "release"
tag = json.loads((root / "assets/paintings.json").read_text(encoding="utf8"))["release"]; repo = "jasperdevs/umber"
def gh(*a, ok=False):
    r = subprocess.run(["gh", *a], capture_output=True, text=True, encoding="utf8")
    if r.returncode and not ok: print(r.stderr); sys.exit(1)
    return r
if gh("release", "view", tag, "-R", repo, ok=True).returncode:
    gh("release", "create", tag, "-R", repo, "--prerelease", "--title", "The paintings", "--notes", "Umber downloads its paintings from here. For the app itself, take the latest release.")
there = {a["name"]: a for a in map(json.loads, gh("api", "--paginate", f"repos/{repo}/releases/{gh('api', f'repos/{repo}/releases/tags/{tag}', '--jq', '.id').stdout.strip()}/assets?per_page=100", "--jq", ".[] | {name, digest, id, state}").stdout.splitlines())}
here = {f.name: "sha256:" + hashlib.sha256(f.read_bytes()).hexdigest() for f in rel.iterdir()}
todo = sorted(n for n, h in here.items() if n not in there or there[n]["digest"] != h or there[n]["state"] != "uploaded")
print(len(here), "files,", len(todo), "to upload,", len(there.keys() - here.keys()), "to take away", flush=True)
for n in there.keys() - here.keys(): gh("api", "-X", "DELETE", f"repos/{repo}/releases/assets/{there[n]['id']}")
for i in range(0, len(todo), 20):
    for go in range(4):
        if not gh("release", "upload", tag, "-R", repo, "--clobber", *[str(rel / n) for n in todo[i:i + 20]], ok=True).returncode: break
    else: print("did not go up:", todo[i:i + 20]); sys.exit(1)
    print(min(i + 20, len(todo)), flush=True)
