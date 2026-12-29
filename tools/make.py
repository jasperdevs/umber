"""Cuts the loaded paintings to 3840 x 2160, makes small files of them, and writes the list for the app.

    python tools/make.py WORKDIR cut        WORKDIR/full -> WORKDIR/out, and sheets to look at in WORKDIR/sheets
    python tools/make.py WORKDIR list       assets/paintings.json, PAINTINGS.md, WORKDIR/release with everything for GitHub

What a person decided about single paintings is in tools/choices.json: where to cut, how much edge to take away, what to leave out.
"""
import concurrent.futures as cf, hashlib, json, pathlib, re, struct, sys, unicodedata, urllib.parse
import imagecodecs, numpy as np
from PIL import Image, ImageDraw
work = pathlib.Path(sys.argv[1]); here = pathlib.Path(__file__).parent; root = here.parent
from look import best_top, cut
Image.MAX_IMAGE_PIXELS = None
W, H, MOST = 3840, 2160, 2_600_000
RELEASE = "paintings-1"

def choices(): return json.loads((here / "choices.json").read_text(encoding="utf8")) if (here / "choices.json").exists() else {}

def one(args):
    r, c = args
    src, to, meta = work / "full" / (r["id"] + ".jpg"), work / "out" / (r["id"] + ".jpg"), work / "out" / (r["id"] + ".json")
    if not src.exists(): return None
    key = json.dumps([c.get("top"), c.get("left"), c.get("edge"), src.stat().st_size, "v2"])
    if to.exists() and meta.exists() and (m := json.loads(meta.read_text()))["key"] == key: return r["id"], m
    im = Image.open(src).convert("RGB")
    e = c.get("edge", 0.006)
    e = e if isinstance(e, list) else [e] * 4  # left, top, right, bottom as a part of the size
    if any(e): im = im.crop((round(im.width * e[0]), round(im.height * e[1]), round(im.width * (1 - e[2])), round(im.height * (1 - e[3]))))
    top = c["top"] if "top" in c else best_top(im, 0.3 if r["kind"] == "people" else 0.42); im = cut(im, top, c.get("left", 0.5))
    if im.size != (W, H): im = im.resize((W, H), Image.LANCZOS)
    a = np.asarray(im)
    for q in (84, 80, 76, 72, 67, 62, 56, 50, 44):
        data = imagecodecs.jpegli_encode(a, level=q, subsampling="420", progressive=2)
        if len(data) <= MOST: break
    to.write_bytes(data)
    g = np.asarray(im.convert("L"), float)
    # How much of the finest detail is there. A blown-up scan has almost none.
    fine = float(np.abs(g[:, 2:] - 2 * g[:, 1:-1] + g[:, :-2]).mean())
    m = {"key": key, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(), "light": round(g.mean() / 2.55), "q": q, "fine": round(fine, 2), "top": round(top, 2)}
    im.resize((360, 203), Image.LANCZOS).save(work / "out" / (r["id"] + ".png"))
    meta.write_text(json.dumps(m)); return r["id"], m

def everything():
    (work / "out").mkdir(exist_ok=True)
    todo = json.load(open(work / "picked.json", encoding="utf8")); c = choices()
    with cf.ProcessPoolExecutor(8) as p: done = dict(x for x in p.map(one, [(r, c.get(r["id"], {})) for r in todo], chunksize=2) if x)
    return [r for r in todo if r["id"] in done and not c.get(r["id"], {}).get("drop")], done, c

def slug(text):
    t = unicodedata.normalize("NFKD", text.replace("ø", "o").replace("Ø", "O").replace("ł", "l").replace("ß", "ss").replace("æ", "ae")).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", re.sub(r"['’]", "", t)).strip("-")

def sheets():
    all_, done, _ = everything(); out = work / "sheets"; out.mkdir(exist_ok=True)
    todo = json.load(open(work / "picked.json", encoding="utf8")); at = {r["id"]: i for i, r in enumerate(todo)}
    n = 0; per = 42
    for k in range(0, len(todo), per):
        s = Image.new("RGB", (6 * 330, 7 * 212), "#222"); d = ImageDraw.Draw(s); some = False
        for j, r in enumerate(todo[k:k + per]):
            if r["id"] not in done: continue
            some = True; x, y = j % 6 * 330, j // 6 * 212
            s.paste(Image.open(work / "out" / (r["id"] + ".png")).resize((326, 184)), (x, y))
            m = done[r["id"]]; d.text((x + 3, y + 185), f"{at[r['id']]} {r['title'][:30]} {r['artist'].split()[-1] if r['artist'] else ''}"[:50], fill="#fff"); d.text((x + 3, y + 197), f"q{m['q']} f{m['fine']} t{m['top']}", fill="#fc9")
        if some: s.save(out / f"{k // per:02}.jpg", quality=88); n += 1
    b = [m["bytes"] for m in done.values()]
    print(len(all_), "paintings", n, "sheets", round(sum(b) / 1e6), "MB, on average", round(sum(b) / len(b) / 1e6, 2))

if __name__ == "__main__" and sys.argv[2] == "cut": sheets()

MUSEUMS = {"Department of Paintings of the Louvre": "Louvre", "Louvre Museum": "Louvre", "National Gallery": "National Gallery, London", "Metropolitan Museum of Art": "The Met, New York", "Museum of Modern Art": "MoMA, New York",
           "National Gallery of Art": "National Gallery of Art, Washington", "Kunsthistorisches Museum": "Kunsthistorisches Museum, Vienna", "Museo del Prado": "Prado, Madrid", "Rijksmuseum": "Rijksmuseum, Amsterdam"}

NAMES = {"Giovanni Antonio Canal": "Canaletto", "Giovanni Battista Piranesi": "Piranesi"}

def small(png):
    return imagecodecs.jpegli_encode(np.asarray(Image.open(png).convert("RGB")), level=74, subsampling="420")

def write():
    good, done, c = everything(); out = []; used = {}; pictures = []
    good.sort(key=lambda r: -r["links"])
    for r in good:
        d, m = c.get(r["id"], {}), done[r["id"]]
        title, by = d.get("name") or r["title"], d.get("by") or r["artist"] or "Unknown painter"
        by = NAMES.get(by, by); title = re.sub(r"\s*\((painting )?by[^)]*\)", "", title)
        title = title[0].upper() + title[1:].rstrip(".")
        base = slug(f"{title} {by.split()[-1] if by != 'Unknown painter' else ''}")[:60].strip("-"); n = used[base] = used.get(base, 0) + 1
        museum = MUSEUMS.get(r.get("museum") or "", r.get("museum") or "")
        out.append({"id": base if n == 1 else f"{base}-{n}", "title": title, "artist": by, "year": str(d.get("year") or r.get("year") or "").split(".")[0], "museum": museum, "kind": d.get("kind") or r["kind"],
                    "light": m["light"], "bytes": m["bytes"], "sha256": m["sha256"], "source": "https://commons.wikimedia.org/wiki/File:" + urllib.parse.quote(r["file"].replace(" ", "_"))})
        pictures.append(r["id"])
    order = sorted(range(len(out)), key=lambda i: i); rel = work / "release"; rel.mkdir(exist_ok=True)
    for f in rel.iterdir(): f.unlink()
    with cf.ThreadPoolExecutor(8) as p: thumbs = list(p.map(lambda q: small(work / "out" / (q + ".png")), pictures))
    pack = b"".join(struct.pack("<I", len(t)) + t for t in thumbs); (rel / "small.bin").write_bytes(pack)
    for i in order: (rel / (out[i]["id"] + ".jpg")).hardlink_to(work / "out" / (pictures[i] + ".jpg"))
    lines = ",\n".join(json.dumps(p, ensure_ascii=False, separators=(",", ":")) for p in out)
    (root / "assets" / "paintings.json").write_text(f'{{"release":"{RELEASE}","thumbs":{{"bytes":{len(pack)},"sha256":"{hashlib.sha256(pack).hexdigest()}"}},"paintings":[\n{lines}\n]}}\n', encoding="utf8", newline="\n")
    text = ["# The paintings", "", f"Umber has {len(out)} paintings. Each is cut to 3840 x 2160 from a scan on Wikimedia Commons, which the link opens. The painters died before 1956 and the paintings are from 1930 or before, so they are in the public domain in the United States, and in most other countries.", ""]
    last = None
    for p in sorted(out, key=lambda p: (slug(p["artist"].split()[-1]), p["artist"], p["year"], p["title"])):
        if p["artist"] != last: last = p["artist"]; text += ["", f"## {last}", ""]
        text.append(f"- [{p['title']}]({p['source']})" + "".join(f", {x}" for x in (p["year"], p["museum"]) if x))
    (root / "PAINTINGS.md").write_text("\n".join(text) + "\n", encoding="utf8", newline="\n")
    print(len(out), "paintings,", round(sum(p["bytes"] for p in out) / 1e9, 2), "GB, small.bin", round(len(pack) / 1e6, 1), "MB,", len({p["artist"] for p in out}), "painters")

if __name__ == "__main__" and sys.argv[2] == "list": write()
