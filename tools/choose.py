"""Notes a decision about paintings by their number on the sheets:  python tools/choose.py WORKDIR 6:top=.1 29:edge=.03,top=.6 102:drop"""
import json, pathlib, sys
f = pathlib.Path(__file__).with_name("choices.json")
c = json.loads(f.read_text(encoding="utf8")) if f.exists() else {}
p = json.load(open(pathlib.Path(sys.argv[1]) / "picked.json", encoding="utf8"))
for a in sys.argv[2:]:
    n, what = a.split(":", 1)
    d = c.setdefault(p[int(n)]["id"], {}); d["title"] = p[int(n)]["title"]
    for w in what.split(","):
        k, _, v = w.partition("=")
        d[k] = True if k == "drop" else v if k in ("name", "kind", "by", "year") else [float(x) for x in v.split("/")] if "/" in v else float(v)
f.write_text(json.dumps(c, ensure_ascii=False, indent=1, sort_keys=True), encoding="utf8")
