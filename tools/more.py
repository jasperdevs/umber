"""Known works whose picture on Wikidata is small: looks for a larger scan of the same work on Commons.  Writes WORKDIR/more.json

    python tools/more.py WORKDIR
"""
import csv, gzip, io, json, pathlib, sys, time, urllib.parse, urllib.request
work = pathlib.Path(sys.argv[1])
src = (pathlib.Path(__file__).parent / "find.py").read_text(encoding="utf8")
UA = {"User-Agent": "UmberCollection/1.0 (public domain paintings; python-urllib)", "Accept-Encoding": "gzip"}
exec(src[src.index("def ask("):src.index("rows = {}")])  # the same way of asking as in find.py
have = {r["id"] for r in json.load(open(work / "candidates.json", encoding="utf8"))}
# Paintings, frescos, and prints
q = """SELECT ?p ?links (SAMPLE(?t) AS ?title) (SAMPLE(?a) AS ?artist) (MIN(YEAR(?d)) AS ?year) (SAMPLE(?m) AS ?museum) WHERE {
 VALUES ?kind { wd:Q3305213 wd:Q134194 wd:Q22669139 wd:Q11060274 wd:Q18218093 wd:Q21281546 wd:Q219423 } ?p wdt:P31 ?kind . ?p wikibase:sitelinks ?links . FILTER(?links >= 5)
 ?p wdt:P170 ?c . ?c wdt:P570 ?died . FILTER(YEAR(?died) < 1956) ?p rdfs:label ?t . FILTER(LANG(?t) = "en") ?c rdfs:label ?a . FILTER(LANG(?a) = "en")
 OPTIONAL { ?p wdt:P571 ?d } OPTIONAL { ?p wdt:P195 ?w . ?w rdfs:label ?m . FILTER(LANG(?m) = "en") } } GROUP BY ?p ?links"""
known = {b["p"].rsplit("/", 1)[1]: b for b in wikidata(q)}
want = [k for k in known if k not in have]; print(len(known), "known,", len(want), "without a large scan", flush=True)
best = {}
for i in range(0, len(want), 300):
    v = " ".join("wd:" + k for k in want[i:i+300])
    for b in ask("https://qlever.dev/api/wikimedia-commons", {"query": f"""PREFIX schema: <http://schema.org/> PREFIX wd: <http://www.wikidata.org/entity/> PREFIX wdt: <http://www.wikidata.org/prop/direct/>
        SELECT ?p ?f ?u ?w ?h ?s WHERE {{ VALUES ?p {{ {v} }} ?m wdt:P6243 ?p . ?m schema:url ?f . ?m schema:contentUrl ?u . ?m schema:width ?w . ?m schema:height ?h . ?m schema:contentSize ?s . FILTER(?w >= 3840) }}"""}, False):
        w, h = int(b["w"]), int(b["h"]); k = b["p"].rsplit("/", 1)[1]
        if w / h < 0.6 or h < 2160: continue
        f = urllib.parse.unquote(b["f"].rsplit("/", 1)[1]).replace("_", " ")
        if not f.lower().endswith((".jpg", ".jpeg", ".tif", ".tiff", ".png")): continue
        best.setdefault(k, []).append({"file": f, "w": w, "h": h, "bytes": int(b["s"]), "url": b["u"].split("?")[0], "aspect": round(w / h, 3)})
out = [{"id": k, "links": int(known[k]["links"]), **{x: known[k][x] for x in ("title", "artist", "year", "museum")}, "files": sorted(v, key=lambda x: -x["bytes"])[:6]} for k, v in best.items()]
out.sort(key=lambda r: -r["links"]); json.dump(out, open(work / "more.json", "w", encoding="utf8"), ensure_ascii=False, indent=1)
print(len(out))
for i, r in enumerate(out): print(i, r["links"], r["title"][:40], "|", r["artist"], r["year"], r["files"][0]["aspect"], len(r["files"]))
