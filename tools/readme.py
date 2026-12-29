"""The pictures and numbers of the README.   python tools/readme.py WORKDIR UMBER_PROGRAM"""
import json, os, pathlib, re, subprocess, sys, time
from PIL import Image, ImageDraw, ImageFont, ImageFilter
root = pathlib.Path(__file__).parent.parent; work = pathlib.Path(sys.argv[1]); to = root / "assets" / "readme"
cat = json.loads((root / "assets/paintings.json").read_text(encoding="utf8")); ps = cat["paintings"]
total = sum(p["bytes"] for p in ps)
s = (root / "README.md").read_text(encoding="utf8")
s = re.sub(r"\*\*(@COUNT@|\d+) paintings\.\*\*", f"**{len(ps)} paintings.**", s)
s = re.sub(r"about (@EACH@|[\d.]+) MB\. Only", f"about {total / len(ps) / 1e6:.1f} MB. Only", s)
s = re.sub(r"about (@TOTAL@|[\d.]+) GB\.", f"about {total / 1e9:.1f} GB.", s)
(root / "README.md").write_text(s, encoding="utf8", newline="\n")
# The banner: rows of paintings, dark, with the name before them
W, H, w, g = 2400, 900, 460, 16; h = w * 9 // 16
b = Image.new("RGB", (W, H), "#1a100b"); names = ps[:80]; n = 0
for row in range(4):
    for col in range(7):
        p = names[(n * 11) % len(names)]; n += 1
        im = Image.open(work / "release" / (p["id"] + ".jpg")).resize((w, h), Image.LANCZOS)
        b.paste(im, (col * (w + g) - (row % 2) * 240 - 60, row * (h + g) - 90))
shade = Image.new("L", (W, H), 0); ImageDraw.Draw(shade).ellipse((250, -60, W - 250, H + 60), fill=235); shade = shade.filter(ImageFilter.GaussianBlur(170)).point(lambda v: max(v, 70))
b = Image.composite(Image.new("RGB", (W, H), "#150c08"), b, shade)
logo = Image.open(work / "logo/umber-square.png").convert("RGBA").resize((210, 210), Image.LANCZOS); m = Image.new("L", (840, 840), 0); ImageDraw.Draw(m).rounded_rectangle((0, 0, 839, 839), 190, fill=255)
b.paste(logo, ((W - 210) // 2, 190), m.resize((210, 210), Image.LANCZOS))
d = ImageDraw.Draw(b); big, small = [ImageFont.truetype("C:/Windows/Fonts/SegUIVar.ttf", z) for z in (170, 58)]
big.set_variation_by_axes([600, 36]); small.set_variation_by_axes([400, 36])
d.text((W // 2, 530), "Umber", font=big, fill="white", anchor="mm"); d.text((W // 2, 670), "Great paintings as your wallpaper", font=small, fill="#eadfd8", anchor="mm")
b.save(to / "banner.webp", quality=84, method=6)
for page in ("paintings", "look"):
    out = work / f"readme-{page}.jpg"; out.unlink(missing_ok=True)
    env = {**os.environ, "UMBER_HOME": str(work / "home3"), "UMBER_FROM": str(work / "release"), "UMBER_PAGE": page, "UMBER_PICTURE": str(out), "UMBER_THEME": "light" if page == "paintings" else "dark", "UMBER_SIZE": "1180x760"}
    subprocess.run([str(pathlib.Path(sys.argv[2]).resolve()), "open"], env=env, timeout=60)
    for _ in range(40):
        if out.exists(): break
        time.sleep(.5)
    subprocess.run([str(pathlib.Path(sys.argv[2]).resolve().with_name("umber-cli.exe")), "quit"], env=env)
    time.sleep(.5); im = Image.open(out).convert("RGB"); print(page, im.size); im.save(to / f"{page}.webp", quality=88, method=6)
