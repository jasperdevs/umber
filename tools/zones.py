"""Writes assets/zones.txt: where the main city of every time zone is.   pip install tzdata tzlocal; python tools/zones.py"""
import re
from importlib.resources import files
from pathlib import Path

from tzlocal.windows_tz import win_tz

data = files("tzdata") / "zoneinfo"


def degrees(text):
    """+404251 and -0740023, or without the seconds."""
    sign, digits = text[0], text[1:]
    whole = len(digits) - (4 if len(digits) > 5 else 2)
    n = int(digits[:whole]) + int(digits[whole:whole + 2]) / 60 + int(digits[whole + 2:] or 0) / 3600
    return round(-n if sign == "-" else n, 1)


places = {}
for line in (data / "zone.tab").read_text().splitlines():
    if not line.startswith("#"):
        _, at, name = line.split("\t")[:3]
        lat, lon = re.fullmatch(r"([+-]\d+)([+-]\d+)", at).groups()
        places[name] = (degrees(lat), degrees(lon))
links = [line.split()[1:3] for line in (data / "tzdata.zi").read_text().splitlines() if line.startswith("L ")]
for _ in range(3):
    for to, name in links:
        for a, b in ((to, name), (name, to)):
            if a in places:
                places.setdefault(b, places[a])
places.update({name: places[zone] for name, zone in win_tz.items() if zone in places})
lines = [f"{name}\t{lat:g}\t{lon:g}\n" for name, (lat, lon) in sorted(places.items())]
(Path(__file__).parent.parent / "assets/zones.txt").write_text("".join(lines), encoding="utf-8", newline="\n")
print(len(lines), "zones. Windows names without a place:", [n for n, z in win_tz.items() if z not in places])
