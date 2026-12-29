"""Asks Wikidata for known paintings in the public domain, and Commons how large their pictures are.

    python tools/find.py WORKDIR        writes WORKDIR/candidates.json

Two lists go together: paintings that at least 4 Wikipedias write about, and everything by painters
whose pictures suit a wide screen. All makers died before 1956.
"""
import csv, gzip, io, json, pathlib, sys, time, urllib.parse, urllib.request
work = pathlib.Path(sys.argv[1]); work.mkdir(exist_ok=True, parents=True)
UA = {"User-Agent": "UmberCollection/1.0 (public domain paintings; python-urllib)", "Accept-Encoding": "gzip"}

PAINTERS = """Albert Bierstadt|Frederic Edwin Church|Thomas Cole|Ivan Aivazovsky|Caspar David Friedrich|J. M. W. Turner|Claude Monet
Vincent van Gogh|John Constable|Thomas Moran|Winslow Homer|Pieter Brueghel the Elder|Pieter Bruegel the Elder|Jan Brueghel the Elder|Jacob van Ruisdael|Claude Lorrain
Nicolas Poussin|Canaletto|Francesco Guardi|Joseph Wright of Derby|John Martin|Rembrandt|Johannes Vermeer|Jacques-Louis David|Eugène Delacroix
Théodore Géricault|Jean-Léon Gérôme|Lawrence Alma-Tadema|John William Waterhouse|John Everett Millais|Frederic Leighton|Isaac Levitan|Ivan Shishkin
Arkhip Kuindzhi|Ilya Repin|Vasily Vereshchagin|Viktor Vasnetsov|Vasily Surikov|Nicholas Roerich|Camille Pissarro|Alfred Sisley|Gustave Courbet
Jean-François Millet|Camille Corot|Édouard Manet|Edgar Degas|Pierre-Auguste Renoir|Gustave Caillebotte|Georges Seurat|Paul Signac
Paul Cézanne|Paul Gauguin|Henri Rousseau|Gustav Klimt|Arnold Böcklin|Karl Friedrich Schinkel|Carl Blechen|Johan Christian Dahl|Peder Balke
Hans Gude|Harald Sohlberg|Edvard Munch|Vilhelm Hammershøi|Peder Severin Krøyer|Anders Zorn|Bruno Liljefors|Akseli Gallen-Kallela|Fitz Henry Lane
Martin Johnson Heade|John Frederick Kensett|Sanford Robinson Gifford|Asher Brown Durand|Jasper Francis Cropsey|George Inness|Childe Hassam
George Caleb Bingham|Frederic Remington|Emanuel Leutze|John Singer Sargent|James Abbott McNeill Whistler|Thomas Eakins|Hubert Robert
Giovanni Paolo Panini|Bernardo Bellotto|Claude Joseph Vernet|Caravaggio|Raphael|Sandro Botticelli|Titian|Paolo Veronese|Tintoretto|Diego Velázquez
Francisco Goya|Peter Paul Rubens|Aelbert Cuyp|Meindert Hobbema|Hendrick Avercamp|Willem van de Velde the Younger|Aert van der Neer|Jan van Goyen
Ludolf Bakhuizen|Philip James de Loutherbourg|Francis Danby|John Atkinson Grimshaw|Samuel Palmer|William Holman Hunt|Andreas Achenbach
Oswald Achenbach|Carl Spitzweg|Rosa Bonheur|Jules Breton|Félix Ziem|Eugène Boudin|Konstantin Korovin|Valentin Serov|Joaquín Sorolla|Tom Roberts
Arthur Streeton|Frederick McCubbin|Eugene von Guerard|William Bliss Baker|Franz Marc|August Macke|Tom Thomson|Ferdinand Hodler|Giovanni Segantini
Alexandre Calame|Konstantin Makovsky|Henryk Siemiradzki|Jan Matejko|Józef Chełmoński|Hieronymus Bosch|Albrecht Altdorfer|Joachim Patinir
Georges de La Tour|Gerard van Honthorst|Willem Claesz. Heda|Pieter Claesz|Edward Hicks|William Bradford|Worthington Whittredge|Thomas Hill
William Keith|Mikhail Vrubel|Fyodor Vasilyev|Alexei Savrasov|Karl Bryullov|Anton Mauve|Hendrik Willem Mesdag|Johan Jongkind|Charles-François Daubigny
Théodore Rousseau|Constant Troyon|Carl Rottmann|Ludwig Richter|Thomas Fearnley|Christen Købke|Laurits Andersen Ring|Prince Eugen, Duke of Närke
Félix Vallotton|Odilon Redon|Thomas Gainsborough|George Stubbs|Edwin Landseer|William Powell Frith|Ford Madox Brown|Marianne North|Edward Lear|David Roberts""".replace("\n", "|").split("|")

def ask(url, data, json_answer=True, tries=7):
    for i in range(tries):
        try:
            body = urllib.parse.urlencode(data)
            r = urllib.request.urlopen(urllib.request.Request(url, data=body.encode(),
                headers={**UA, "Accept": "application/json" if json_answer else "text/csv"}), timeout=150)
            raw = r.read()
            if r.headers.get("Content-Encoding") == "gzip": raw = gzip.decompress(raw)
            return json.loads(raw) if json_answer else list(csv.DictReader(io.StringIO(raw.decode("utf8"))))
        except Exception as e:
            print("  again:", repr(e)[:120], flush=True); time.sleep(6 * (i + 1))
    print("  gave up", flush=True); return {} if json_answer else []

PRE = """PREFIX wd: <http://www.wikidata.org/entity/> PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wikibase: <http://wikiba.se/ontology#> PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#> """

def wikidata(q):        # QLever's copy of Wikidata, which answers in a second
    return ask("https://qlever.dev/api/wikidata", {"query": PRE + q}, False)

rows = {}
def take(got):
    for b in got:
        k = b["p"].rsplit("/", 1)[1]
        r = rows.setdefault(k, {"id": k, "links": int(b["links"]), "files": [], "makers": []})
        f = urllib.parse.unquote(b["img"].rsplit("/", 1)[1]).replace("_", " ")
        if f not in r["files"]: r["files"].append(f)
        m = b["c"].rsplit("/", 1)[1]
        if m not in r["makers"]: r["makers"].append(m)

WHAT = "?p wdt:P31 wd:Q3305213 . ?p wikibase:sitelinks ?links . ?p wdt:P18 ?img . ?p wdt:P170 ?c . ?c wdt:P570 ?died . FILTER(YEAR(?died) < 1956)"
take(wikidata("SELECT ?p ?links ?img ?c WHERE { " + WHAT + " FILTER(?links >= 3) }"))
print("known:", len(rows), flush=True)
ids = {}
for i in range(0, len(PAINTERS), 40):
    names = " ".join(json.dumps(n.strip(), ensure_ascii=False) + t for t in ("@en", "@mul") for n in PAINTERS[i:i+40])
    for b in wikidata(f"SELECT ?c ?n ?l WHERE {{ VALUES ?n {{ {names} }} ?c rdfs:label ?n . ?c wdt:P106 wd:Q1028181 . ?c wikibase:sitelinks ?l . ?c wdt:P570 ?died . FILTER(YEAR(?died) < 1956) }}"):
        if int(b["l"]) > ids.get(b["n"], ("", 0))[1]: ids[b["n"]] = (b["c"].rsplit("/", 1)[1], int(b["l"]))
print("painters", len(ids), "missing", [n for n in PAINTERS if n not in ids], flush=True)
todo = [v[0] for v in ids.values()]
for i in range(0, len(todo), 30):
    take(wikidata("SELECT ?p ?links ?img ?c WHERE { VALUES ?c { " + " ".join("wd:" + t for t in todo[i:i+30]) + " } " + WHAT + " FILTER(?links >= 1) }"))
print("with all by the painters:", len(rows), flush=True)

files = sorted({f for r in rows.values() for f in r["files"]})
info = {}
for i in range(0, len(files), 400):       # the same service knows the size of every picture on Commons
    v = " ".join("<http://commons.wikimedia.org/wiki/Special:FilePath/" + urllib.parse.quote(f, safe="") + ">" for f in files[i:i+400])
    for b in ask("https://qlever.dev/api/wikimedia-commons", {"query": f"""PREFIX schema: <http://schema.org/>
        SELECT ?f ?u ?w ?h ?s WHERE {{ VALUES ?f {{ {v} }} ?m schema:url ?f . ?m schema:contentUrl ?u . ?m schema:width ?w . ?m schema:height ?h . ?m schema:contentSize ?s }}"""}, False):
        f = urllib.parse.unquote(b["f"].rsplit("/", 1)[1])
        info[f] = {"w": int(b["w"]), "h": int(b["h"]), "bytes": int(b["s"]), "url": b["u"].split("?")[0]}
print("sizes", len(info), "/", len(files), flush=True)

out = []
for r in rows.values():
    for f in r["files"]:
        x = info.get(f)
        if not x or min(x["w"], x["h"] * 16 / 9) < 3840: continue      # a 16:9 cut must be real 4K
        out.append({**{k: r[k] for k in ("id", "links", "makers")}, "file": f, **x, "aspect": round(x["w"] / x["h"], 3)})
out.sort(key=lambda r: -r["links"])
words = {}
keys = sorted({r["id"] for r in out})
for i in range(0, len(keys), 400):
    v = " ".join("wd:" + k for k in keys[i:i+400])
    for b in wikidata(f"""SELECT ?p (SAMPLE(?t) AS ?title) (SAMPLE(?a) AS ?artist) (MIN(YEAR(?d)) AS ?year) (SAMPLE(?m) AS ?museum) WHERE {{ VALUES ?p {{ {v} }}
        OPTIONAL {{ ?p rdfs:label ?t . FILTER(LANG(?t) = "en") }} OPTIONAL {{ ?p wdt:P170 ?c . ?c rdfs:label ?a . FILTER(LANG(?a) = "en") }}
        OPTIONAL {{ ?p wdt:P571 ?d }} OPTIONAL {{ ?p wdt:P195 ?w . ?w rdfs:label ?m . FILTER(LANG(?m) = "en") }} }} GROUP BY ?p"""):
        words[b["p"].rsplit("/", 1)[1]] = {k: b[k] for k in ("title", "artist", "year", "museum")}
    genres = {}
    for b in wikidata(f"""SELECT ?p ?g WHERE {{ VALUES ?p {{ {v} }} {{ ?p wdt:P136 ?x }} UNION {{ ?p wdt:P180 ?x }} ?x rdfs:label ?g . FILTER(LANG(?g) = "en") }}"""):
        genres.setdefault(b["p"].rsplit("/", 1)[1], []).append(b["g"])
    for k, g in genres.items(): words.setdefault(k, {})["about"] = g
for r in out: r.update(words.get(r["id"], {}))
json.dump(out, open(work / "candidates.json", "w", encoding="utf8"), ensure_ascii=False, indent=1)
print("4K:", len(out), "landscape:", sum(r["aspect"] >= 1.2 for r in out), flush=True)
