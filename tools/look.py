"""Loads a small picture of every candidate and lays them out on numbered sheets, cut to 16:9, to choose from by eye.

    python tools/look.py WORKDIR            needs find.py first. Writes WORKDIR/small, WORKDIR/order.json and WORKDIR/sheets
"""
import concurrent.futures as cf, hashlib, io, json, pathlib, sys, time, urllib.error, urllib.parse, urllib.request
import numpy as np
from PIL import Image, ImageDraw, ImageFont
work = pathlib.Path(sys.argv[1]); small = work / "small"; small.mkdir(exist_ok=True)
UA = {"User-Agent": "UmberCollection/1.0 (public domain paintings; python-urllib)"}

def thumb(file, width):
    n = file.replace(" ", "_"); h = hashlib.md5(n.encode()).hexdigest(); q = urllib.parse.quote(n)
    low = n.lower(); pre = "lossy-page1-" if low.endswith((".tif", ".tiff")) else ""
    end = ".jpg" if pre else ".png" if low.endswith((".svg",)) else ""
    last = f"{pre}{width}px-" + (q if len(n.encode()) <= 160 else "thumbnail" + (".jpg" if not low.endswith(".png") else ".png")) + end
    return f"https://upload.wikimedia.org/wikipedia/commons/thumb/{h[0]}/{h[:2]}/{q}/{last}"

def load(url, tries=6):
    for i in range(tries):
        try: return urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60).read()
        except urllib.error.HTTPError as e:
            if e.code == 429: time.sleep(int(e.headers.get("Retry-After") or 5) + i * 3); continue
            return None
        except Exception: time.sleep(2 + i)
    return None

def best_top(im, liked=0.42):
    """Where a 16:9 window has the most to see, from 0 (top) to 1 (bottom)."""
    g = np.asarray(im.convert("L").resize((160, max(90, round(160 * im.height / im.width)))), float)
    e = np.abs(np.diff(g, axis=0))[:, :-1] + np.abs(np.diff(g, axis=1))[:-1]
    e = np.minimum(e, 40); rows = e[:, 24:136].sum(1); win = 90
    free = len(rows) - win
    if free <= 1: return 0.5
    sums = np.array([rows[i:i+win].sum() for i in range(free + 1)])
    pos = np.linspace(0, 1, free + 1)
    return float(pos[np.argmax(sums * (1 - (0.25 if liked > 0.4 else 0.9) * (pos - liked) ** 2))])

def cut(im, top, left=0.5):
    w, h = im.size
    if w / h < 16 / 9: ch = w * 9 / 16; y = (h - ch) * top; return im.crop((0, round(y), w, round(y + ch)))
    cw = h * 16 / 9; x = (w - cw) * left; return im.crop((round(x), 0, round(x + cw), h))

if __name__ == "__main__":
    c = json.load(open(work / "candidates.json", encoding="utf8"))
    def year(r):
        try: return int(r.get("year") or 0)
        except ValueError: return 0
    good = [r for r in c if year(r) <= 1930 and r.get("title")]
    seen, wide = set(), []
    for r in good:
        if r["id"] in seen: continue
        if (r["aspect"] >= 1.2 and r["links"] >= 1) or (r["aspect"] >= 0.75 and r["links"] >= 11): seen.add(r["id"]); wide.append(r)
    print("to look at:", len(wide), flush=True)
    def one(r):
        f = small / (r["id"] + ".jpg")
        if not f.exists():
            b = load(thumb(r["file"], 500))
            if b:
                try: Image.open(io.BytesIO(b)).convert("RGB").save(f, quality=88)
                except Exception: return r["id"]
            else: return r["id"]
    with cf.ThreadPoolExecutor(4) as ex:
        bad = []
        for i, b in enumerate(ex.map(one, wide)):
            if b: bad.append(b)
            if i % 200 == 0: print(i, "without a small one:", len(bad), flush=True)
    order = [r for r in wide if (small / (r["id"] + ".jpg")).exists()]
    for r in order: r["top"] = round(best_top(Image.open(small / (r["id"] + ".jpg"))), 3)
    order.sort(key=lambda r: (r.get("artist") or "~", r.get("year") or ""))
    json.dump(order, open(work / "order.json", "w", encoding="utf8"), ensure_ascii=False, indent=0)
    sheets = work / "sheets"; sheets.mkdir(exist_ok=True)
    for f in sheets.glob("*.jpg"): f.unlink()
    font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 13)
    N, W, H = 8, 200, 113
    for s in range(0, len(order), N * 9):
        sheet = Image.new("RGB", (N * (W + 2), 9 * (H + 17)), "#111"); d = ImageDraw.Draw(sheet)
        for i, r in enumerate(order[s:s + N * 9]):
            x, y = i % N * (W + 2), i // N * (H + 17)
            sheet.paste(cut(Image.open(small / (r["id"] + ".jpg")), r["top"]).resize((W, H), Image.LANCZOS), (x, y + 16))
            d.text((x + 1, y - 2), f"{s + i} {r['title']}"[:30], fill="white", font=font)
        sheet.save(sheets / f"{s // (N * 9):02}.jpg", quality=86)
    print("sheets:", len(list(sheets.glob("*.jpg"))), "missing", bad[:20])
