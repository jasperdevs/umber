"""Loads the chosen paintings from Wikimedia Commons, one after the other and as slowly as Commons asks for.

    python tools/fetch.py WORKDIR           needs WORKDIR/picked.json. Writes WORKDIR/full/<id>.jpg, just large enough to cut 3840 x 2160 from
"""
import hashlib, io, json, pathlib, sys, time, urllib.error, urllib.parse, urllib.request
from PIL import Image, ImageCms
Image.MAX_IMAGE_PIXELS = None
work = pathlib.Path(sys.argv[1]); full = work / "full"; full.mkdir(exist_ok=True)
UA = {"User-Agent": "UmberCollection/1.0 (public domain paintings; python-urllib)"}
W, H = 3840, 2160

def small_address(file):
    n = file.replace(" ", "_"); h = hashlib.md5(n.encode()).hexdigest(); q = urllib.parse.quote(n)
    tif = n.lower().endswith((".tif", ".tiff"))
    last = ("lossy-page1-" if tif else "") + f"{W}px-" + (q if len(n.encode()) <= 160 else "thumbnail.jpg") + (".jpg" if tif else "")
    return f"https://upload.wikimedia.org/wikipedia/commons/thumb/{h[0]}/{h[:2]}/{q}/{last}"

def load(url):
    """One file. When Commons says wait, this waits as long as it says."""
    for i in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=90) as r: return r.read()
        except urllib.error.HTTPError as e:
            if e.code == 429:
                wait = int(e.headers.get("Retry-After") or 10) + 2
                print("   asked to wait", wait, "s", flush=True); time.sleep(wait); continue
            print("  ", e.code, url[-70:], flush=True); return None
        except Exception as e: print("  ", repr(e)[:90], flush=True); time.sleep(10)

def keep(data, to, room=1.0):
    """Scales a painting down until its middle, without the edges to cut away, is just large enough."""
    im = Image.open(io.BytesIO(data))
    icc = im.info.get("icc_profile"); im = im.convert("RGB")
    if icc:
        try: im = ImageCms.profileToProfile(im, ImageCms.ImageCmsProfile(io.BytesIO(icc)), ImageCms.createProfile("sRGB"))
        except Exception: pass
    s = max(W / im.width, H / im.height)
    if s > 1.0005: print("   too small:", im.size, flush=True); return False
    s = min(s * room, 1)
    if s < 1: im = im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS, reducing_gap=3)
    im.save(to, quality=96, subsampling=0); return True

if __name__ == "__main__":
    todo = json.load(open(work / "picked.json", encoding="utf8")); start = time.time()
    todo.sort(key=lambda r: r["aspect"] > 1.7785)
    for i, r in enumerate(todo):
        to = full / (r["id"] + ".jpg")
        if to.exists() or (full / (r["id"] + ".no")).exists(): continue
        # Commons asks for its ready size of 3840 instead of whole files. Only a painting wider than 16:9 needs the whole one,
        # and those come last, far apart.
        wide = r["aspect"] > 1.7785
        ways = [r["url"] if wide else small_address(r["file"])]
        time.sleep(60 if wide else 3)
        ok = False
        for w in ways:
            d = load(w)
            try: ok = bool(d) and keep(d, to)
            except Exception as e: print("  ", repr(e)[:90], flush=True)
            if ok: break
        if not ok: (full / (r["id"] + ".no")).touch()
        if i % 20 == 0: print(f"{i}/{len(todo)} {r['title']} {time.time() - start:.0f} s", flush=True)
    # Where a frame has to be cut away, what is left of the ready size would be too small. Those need the whole file.
    choices = json.load(open(pathlib.Path(__file__).with_name("choices.json"), encoding="utf8"))
    for r in todo:
        c = choices.get(r["id"], {}); e = c.get("edge", 0); to = full / (r["id"] + ".jpg")
        e = [e] * 4 if isinstance(e, (int, float)) else e * 2 if len(e) == 2 else e
        room = 1 / (1 - max(e[0] + e[2], e[1] + e[3]))
        if c.get("drop") or room < 1.02 or not to.exists() or r["bytes"] > 300e6: continue
        if Image.open(to).width >= min(W * room, r["w"]) - 2: continue
        time.sleep(60); d = load(r["url"])
        print("whole", r["title"], bool(d) and keep(d, to, room), flush=True)
    print("done", len(list(full.glob("*.jpg"))), "missing", len(list(full.glob("*.no"))), flush=True)
