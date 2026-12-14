#!/usr/bin/env python3
"""lint_konzept.py – Konsistenz-Lint für Struktura-Konzept (v2, wiederverwendbar für v2.1).

Aufruf:  python3 -I lint_konzept.py <konzept-ordner> [--md] [--max N]

Prüfungen
  (a) Backtick-Befehlsnamen `domäne.verb…` (und MCP-Form `domäne_verb`) in B-Dateien gegen C §3
  (b) Verweise auf Register-IDs (A01, K01, F01, B01, Z01, G1, I0, R1, E1) gegen A
  (c) Meilenstein-Angaben pro Befehl in B gegen Spalte MS in C
  (d) Zahlen mit Einheit (ms, s, CHF, %, FTE, …) ohne Z-ID in derselben Zeile, die von A abweichen
  (e) Zusatz: C-Selbstkonsistenz (Kopfzahlen, Domänenzähler, Profilgrössen),
      Fehlercodes E_… in B gegen C §4, Kurz-ID-Präfixe gegen R11, Monat je Meilenstein.

Heuristisch: Treffer sind Kandidaten, kein Urteil. Abschnitte «Fehlende Befehle» werden
separat ausgewiesen (dort sind fehlende Namen erwartet).
"""
import re, sys, os, glob, collections

ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
MD = "--md" in sys.argv
MAXN = 400
for i, a in enumerate(sys.argv):
    if a == "--max":
        MAXN = int(sys.argv[i + 1])
ROOT = ARGS[0] if ARGS else "/mnt/project-files/bim-cad/konzept-v2"

def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read().splitlines()

A = read(os.path.join(ROOT, "A-register.md"))
C = read(os.path.join(ROOT, "C-befehlsregister.md"))
BFILES = sorted(glob.glob(os.path.join(ROOT, "B-*.md")))
B = {os.path.basename(p): read(p) for p in BFILES}

MS_ORDER = {"I0": 0, "I1": 1, "I2": 2, "I3": 3, "I4": 4}

# ---------------------------------------------------------------- A parsen
a_ids = set()
for ln in A:
    m = re.match(r"\|\s*\**([AKFBZ]\d{2})\**\s*\|", ln)
    if m:
        a_ids.add(m.group(1))
    m = re.match(r"##\s+(R\d+)\b", ln)
    if m:
        a_ids.add(m.group(1))
atext = "\n".join(A)
for g in re.findall(r"\b(G[1-9])\s+(?:Lizenz|Spike|\d|Tech)", atext):
    a_ids.add(g)
for i in re.findall(r"\*\*(I\d) ", atext):
    a_ids.add(i)
for e in re.findall(r"\b(E\d)\s*\(", atext):
    a_ids.add(e)
# Monate je Meilenstein aus R2.2
ms_month = {}
for ln in A:
    m = re.match(r"\|\s*\*\*(I\d)[^|]*\*\*\s*\|\s*(M[\d–-]+)\s*\|", ln)
    if m:
        ms_month[m.group(1)] = m.group(2)
# Präfixe R11
r11 = set()
for ln in A:
    if ln.startswith("`PR`"):
        r11 = set(re.findall(r"`([A-Z]{2})`", ln))

# ---------------------------------------------------------------- C parsen
cmds = {}          # name -> dict(ms, stufe, effekt, profile, domain)
domains_tab = {}   # domain -> declared count (Abschnitt 3.x Kopfzeile)
domains_over = {}  # domain -> count in Übersicht §2
cur_dom = None
errors_c = set()
section = None
for ln in C:
    m = re.match(r"###\s+3\.\d+\s+`([a-z0-9_]+)`", ln)
    if m:
        cur_dom = m.group(1); domains_tab[cur_dom] = None; section = "3"
        continue
    if ln.startswith("## 4"):
        section = "4"; cur_dom = None
    if ln.startswith("## 5"):
        section = "5"
    m = re.match(r"Strang [^,]+, ab (I\d), (\d+) Befehle", ln)
    if m and cur_dom:
        domains_tab[cur_dom] = int(m.group(2))
    m = re.match(r"\|\s*`([a-z0-9_]+)`\s*\|[^|]*\|\s*S-[A-Z]+\s*\|\s*(I\d)\s*\|\s*(\d+)\s*\|", ln)
    if m:
        domains_over[m.group(1)] = int(m.group(3))
    if section == "3":
        cells = [c.strip() for c in ln.strip().strip("|").split("|")]
        if len(cells) >= 7 and re.fullmatch(r"`[a-z0-9_.]+`", cells[0]):
            name = cells[0].strip("`")
            cmds[name] = dict(stufe=cells[2], effekt=cells[3], job=cells[4], ms=cells[5],
                              profile=cells[6], domain=cur_dom, zweck=cells[1])
    if section == "4":
        m = re.match(r"\|\s*`(E_[A-Z_]+)`", ln)
        if m:
            errors_c.add(m.group(1))
mcp = {n.replace(".", "_"): n for n in cmds}
domains = set(domains_tab) | {n.split(".")[0] for n in cmds}

# ---------------------------------------------------------------- Hilfen
FILE_EXT = {"md", "json", "stk", "py", "rs", "ts", "tsx", "toml", "yaml", "yml", "ifc", "ids",
            "bcf", "bcfzip", "dxf", "dwg", "pdf", "csv", "xlsx", "svg", "png", "sqlite", "txt",
            "html", "js", "wasm", "star", "lock", "zip", "xml", "exe", "msi", "dmg", "log", "sh",
            "jsonl", "bin", "db", "wal", "cel", "lua", "jpg", "sig", "ifczip", "gbxml", "ini"}
BT = re.compile(r"`([^`\n]+)`")
DOTNAME = re.compile(r"^([a-z][a-z0-9_]*)\.([a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)*)")

def sections(lines):
    """liefert je Zeile den Typ des umgebenden Schlussabschnitts (oder None)."""
    out, cur = [], None
    for ln in lines:
        m = re.match(r"(#+)\s+(.*)", ln)
        if m:
            h = m.group(2).lower()
            if "fehlende befehle" in h:
                cur = "fehlend"
            elif "einwände gegen das register" in h:
                cur = "einwand"
            else:
                cur = None
        out.append(cur)
    return out

def in_code_block(lines):
    res, inside = [], False
    for ln in lines:
        if ln.strip().startswith("```"):
            inside = not inside
            res.append(True); continue
        res.append(inside)
    return res

# ---------------------------------------------------------------- (a) Befehlsnamen
res_a = []          # (file, line, name, kategorie)
used_names = collections.Counter()
declared_missing = collections.defaultdict(set)
for fn, lines in B.items():
    sec = sections(lines); code = in_code_block(lines)
    for i, ln in enumerate(lines):
        for tok in BT.findall(ln):
            t = tok.strip()
            m = DOTNAME.match(t)
            if m and not re.match(r"^[a-z0-9_.]+\.(%s)$" % "|".join(FILE_EXT), m.group(0)):
                name = m.group(0)
                dom = m.group(1)
                if name in cmds:
                    used_names[name] += 1
                    continue
                if dom not in domains:
                    if sec[i] == "fehlend":
                        declared_missing[fn].add(name)
                        res_a.append((fn, i + 1, name, "Schlussabschnitt «Fehlende Befehle» (neue Domäne)"))
                    continue   # sonst: Feldpfad, Komponente, Datei o. ä.
                # Namen mit erlaubtem Präfix: z.B. `calc.run.kind` -> Teil gültig?
                parts = name.split(".")
                if any(".".join(parts[:k]) in cmds for k in range(2, len(parts))):
                    continue
                kat = "Schlussabschnitt «Fehlende Befehle»" if sec[i] == "fehlend" else \
                      ("Einwände" if sec[i] == "einwand" else ("Codeblock" if code[i] else "Fliesstext/Tabelle"))
                if sec[i] == "fehlend":
                    declared_missing[fn].add(name)
                res_a.append((fn, i + 1, name, kat))
            else:
                # MCP-Form
                if re.fullmatch(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)+", t):
                    if t in mcp:
                        used_names[mcp[t]] += 1
                        continue
                    for d in sorted(domains, key=len, reverse=True):
                        if t.startswith(d + "_") and len(t) > len(d) + 2 and "_" not in d:
                            # Nur melden, wenn es nach Befehl aussieht (Verb aus Verbliste vorne)
                            verb = t[len(d) + 1:]
                            if re.match(r"(get|describe|list|query|trace|create|place|insert|route|update|set|assign|delete|remove|move|copy|compute|run|apply|check|select|suggest|import|export|accept|reject|merge|generate|sync)(_|$)", verb):
                                kat = "MCP-Form ohne Registereintrag"
                                if sec[i] == "fehlend":
                                    kat = "Schlussabschnitt «Fehlende Befehle»"
                                res_a.append((fn, i + 1, t, kat))
                            break

for fn, lines in B.items():
    sec = sections(lines)
    for i, ln in enumerate(lines):
        if sec[i] == "fehlend":
            for nm in re.findall(r"«([a-z][a-z0-9_]*\.[a-z][a-z0-9_.]*)»", ln):
                if nm not in cmds:
                    declared_missing[fn].add(nm)
                    res_a.append((fn, i + 1, nm, "Schlussabschnitt «Fehlende Befehle» (in «»)"))
# Undeklariert: im Text verwendet, fehlt in C und nicht im eigenen Fehlende-Befehle-Abschnitt
undecl = [r for r in res_a if not r[3].startswith("Schluss") and
          r[2] not in declared_missing[r[0]]]
undecl_any = [r for r in undecl if not any(r[2] in s for s in declared_missing.values())]

# ---------------------------------------------------------------- (b) A-IDs
IDRE = re.compile(r"(?<![\w/-])([AKFBZ]\d{2}|G\d|I\d|E\d|R\d{1,2})(?![\w-])")
res_b = []
idcount = collections.Counter()
for fn, lines in list(B.items()) + [("C-befehlsregister.md", C)]:
    code = in_code_block(lines)
    for i, ln in enumerate(lines):
        if code[i]:
            continue
        # v1-Review-Blocker «R4/B2», «R7/W3» und «V5» ausnehmen
        clean = re.sub(r"\bR\d/[A-Z]\d+\b", "", ln)
        clean = re.sub(r"`[^`]*`", "", clean)
        for m in IDRE.finditer(clean):
            idv = m.group(1)
            if idv.startswith("R") and ("Review" in clean[max(0, m.start()-30):m.end()+5] or
                                        re.search(r"Reviews?\s+R\d", clean)):
                continue
            if re.fullmatch(r"E\d", idv) and not re.search(r"Eval|E1|E2|E3", clean):
                continue
            if re.fullmatch(r"B\d{2}", idv) and "(v1" in clean:
                continue
            idcount[idv] += 1
            if idv not in a_ids:
                res_b.append((fn, i + 1, idv, ln.strip()[:140]))

# ---------------------------------------------------------------- (c) Meilensteine
MSCELL = re.compile(r"^\**\s*(?:ab\s+)?(I[0-4])(?:\s*(?:/|–|-|bis|,)\s*(I[0-4]))?(?:\s*\((?:(?!I\d)[^)])*\))?\s*\**$")
DISPATCH = {"calc.run", "check.run", "calc.apply", "command.execute"}
res_c = []
def cmd_names_in(s):
    out = []
    for tok in BT.findall(s):
        t = tok.strip().split()[0] if tok.strip() else ""
        t = t.split("{")[0].split("(")[0]
        if t in cmds:
            out.append(t)
        elif t in mcp:
            out.append(mcp[t])
    return out

for fn, lines in B.items():
    sec = sections(lines); code = in_code_block(lines)
    header = None
    for i, ln in enumerate(lines):
        if code[i] or sec[i] == "fehlend":
            continue
        if ln.startswith("|"):
            cells = [c.strip() for c in ln.strip().strip("|").split("|")]
            if all(re.fullmatch(r":?-+:?", c) for c in cells if c):
                continue
            if not cmd_names_in(ln):
                header = cells; continue
            mscol = None
            if header:
                for k, h in enumerate(header):
                    if re.search(r"\b(MS|Meilenstein|ab|Ab)\b", h):
                        mscol = k
            cand = []
            if mscol is not None and mscol < len(cells):
                cand = [cells[mscol]]
            else:
                cand = [c for c in cells if MSCELL.match(c)]
            if len(cand) != 1:
                continue
            m = MSCELL.match(cand[0])
            if not m:
                continue
            lo = MS_ORDER[m.group(1)]; hi = MS_ORDER[m.group(2)] if m.group(2) else lo
            allowed = set(range(lo, hi + 1)) if m.group(2) else {lo}
            # Spalte mit Befehlen
            for nm in cmd_names_in("|".join(c for c in cells if c is not cand[0])):
                cms = cmds[nm]["ms"]
                if cms not in MS_ORDER:
                    continue
                if MS_ORDER[cms] not in allowed:
                    # bei Bereichen (I1 / I2) nur melden, wenn ausserhalb
                    art = "Tabelle"
                    if nm in DISPATCH and re.search(r"(kind|checker)\s*:", ln):
                        art = "Parameter-MS (kind/checker)"
                    res_c.append((fn, i + 1, nm, cand[0], cms, art))
        else:
            # Prosa: `cmd` … (ab I2) bzw. `cmd` (I2) innerhalb von 50 Zeichen ohne weiteren Backtick
            for m in re.finditer(r"`([a-z0-9_.]+)(?:\s*\{[^`]*\})?`([^`]{0,50}?)\b(?:ab|bis|in|bei|zu)?\s*\(?\b(I[0-4])\b", ln):
                nm = m.group(1)
                nm = mcp.get(nm, nm)
                if nm not in cmds:
                    continue
                between = m.group(2)
                if re.search(r"[.;:]\s", between):
                    continue
                cms = cmds[nm]["ms"]
                if cms in MS_ORDER and cms != m.group(3):
                    ctx = ln[m.start():m.end()]
                    # nur «ab Ix»/«(Ix)» werten, nicht «bis Ix»
                    if re.search(r"\bbis\s+I\d", ctx):
                        continue
                    art = "Prosa"
                    if nm in DISPATCH and re.search(r"(kind|checker)\s*:", ctx):
                        art = "Parameter-MS (kind/checker)"
                    res_c.append((fn, i + 1, nm, m.group(3), cms, art + ": " + ctx[:90]))

# ---------------------------------------------------------------- (d) Zahlen
NUM = r"(\d{1,3}(?:['’]\d{3})+|\d+(?:[.,]\d+)?)"
UNITS = r"(ms|s|min|h|CHF|%|FTE|FPS|MB|GB|Tools|Aufgaben|Büros|Interviews|Pilotbüros|Personenjahre|Mio\.?)"
NUMU = re.compile(r"(?<![\w.\-])" + NUM + r"\s*" + UNITS + r"(?![A-Za-zÄÖÜäöü])")
CHFNUM = re.compile(r"CHF\s*" + NUM + r"(?:\s*(Mio\.?))?")

def val(s):
    return float(s.replace("'", "").replace("’", "").replace(",", "."))

# Regeln: (ID, Schlüsselwort-Regex, Einheit, erlaubte Werte, Quelle)
RULES = [
    ("Z02", r"[Öö]ffnen", "s", {5}, "Öffnen < 5 s"),
    ("Z03", r"IFC-Import|Import.{0,20}150\s*MB|150\s*MB", "s", {90}, "IFC-Import < 90 s"),
    ("Z04", r"lesend", "ms", {50}, "lesend p95 < 50 ms"),
    ("Z05", r"schreibend", "ms", {150}, "schreibend p95 < 150 ms"),
    ("Z06", r"Netzberechnung|2.500 Teilstrecken|2'500 TS", "s", {2}, "Netzberechnung < 2 s"),
    ("Z07", r"Undo", "ms", {100}, "Undo/Redo < 100 ms"),
    ("Z08", r"Viewport|FPS", "FPS", {30}, "≥ 30 FPS"),
    ("Z09", r"Vorschau", "ms", {50}, "Vorschau < 50 ms"),
    ("Z10", r"Abweichung.{0,40}(Druckverlust|Luftmenge|Δp)|(Druckverlust|Luftmenge|Δp).{0,40}Abweichung", "%", {3, 1}, "≤ 3 % / ≤ 1 %"),
    ("Z11/Z12", r"\bE[12]\b.{0,30}(Erfolg|Quote)|Erfolgsquote", "%", {80}, "≥ 80 % Erfolg"),
    ("K12", r"\bE1\s*\((?:I2, )?", "Aufgaben", {40}, "E1 40 Aufgaben"),
    ("K12", r"\bE2\s*\((?:I3, )?", "Aufgaben", {120}, "E2 120 Aufgaben"),
    ("Z13", r"Idempotenz", "h", {24}, "24 h"),
    ("K02", r"lueftung|Lüftungsprofil", "Tools", {60, 56, 58, 41, 37}, "≤ 60 Tools, lueftung ≈ 56"),
    ("K13", r"inkrementell|Build", "s", {60}, "< 60 s inkrementell"),
    ("R7", r"«Voll»|Team Voll|Szenario Voll|Vollbesetzung|volle Stärke", "FTE", {13}, "Voll ≈ 13 FTE"),
    ("R7", r"«Mittel»|Szenario Mittel", "FTE", {6, 7}, "Mittel 6–7 FTE"),
    ("R7", r"Remote", "%", {25}, "Remote-EU −25 %"),
    ("B02", r"Floating", "%", {50}, "Floating +50 %"),
    ("B03", r"API-Preis\s*\+|Aufschlag", "%", {15}, "API-Preis + 15 %"),
    ("R2.2", r"(?<!statt )\b(15|50) zahlende|zahlende Büros bei I[34]", "Büros", {15, 50}, "I3 15, I4 50 zahlende Büros"),
    ("R2.2", r"Pilot", "Pilotbüros", {3}, "3 Pilotbüros"),
    ("G3", r"Interview", "Interviews", {15, 20}, "15–20 Interviews"),
    ("R1", r"Personenjahr", "Personenjahre", {30}, "≈ 30 Personenjahre"),
    ("R9", r"Erfassungsvorlage|Büro-Normpaket|eintragen", "min", {30}, "< 30 min"),
]
CHF_RULES = [
    ("B02", r"Pilot-Alpha|Pilot", {1800}, "Pilot-Alpha 1'800/Jahr"),
    ("B02", r"«?Lüftung»?.{0,15}(Jahr|Lizenz|Modul|Abo)|Modul Lüftung|Paket «Lüftung»", {3300}, "Lüftung 3'300"),
    ("B02", r"«?HLK»?.{0,15}(Jahr|Modul)|Paket «HLK»", {4500}, "HLK 4'500"),
    ("B02", r"«?Architektur»?.{0,15}(Jahr|Modul)|Paket «Architektur»", {2900}, "Architektur 2'900"),
    ("B02", r"Komplett", {5900}, "Komplett 5'900"),
    ("Z15", r"Geschoss rechnen|pro Geschoss", {1.5, 1.50}, "< CHF 1.50 pro Geschoss"),
    ("R7", r"pro Jahr Vollkosten|Budget|Vollkosten", {2.4, 5.5, 6}, "2,4 Mio/Jahr; 5,5–6 Mio bis v1.0"),
]
res_d = []
unref_stats = collections.Counter()
for fn, lines in B.items():
    code = in_code_block(lines)
    for i, ln in enumerate(lines):
        if code[i]:
            continue
        has_ref = bool(re.search(r"\bZ\d{2}\b", ln))
        nums = list(NUMU.finditer(ln))
        if nums and not has_ref:
            unref_stats[fn] += len(nums)
        if has_ref:
            continue
        for rid, kw, unit, allowed, src in RULES:
            for k in re.finditer(kw, ln):
                for n in nums:
                    if n.group(2).rstrip(".") != unit:
                        continue
                    if abs(n.start() - k.start()) > 70:
                        continue
                    v = val(n.group(1))
                    if v not in allowed:
                        res_d.append((fn, i + 1, rid, n.group(0), src, ln.strip()[:150]))
                break
        for rid, kw, allowed, src in CHF_RULES:
            for k in re.finditer(kw, ln):
                for n in CHFNUM.finditer(ln):
                    if abs(n.start() - k.start()) > 60:
                        continue
                    v = val(n.group(1))
                    if v not in allowed and not (n.group(2) and rid != "R7"):
                        res_d.append((fn, i + 1, rid, n.group(0), src, ln.strip()[:150]))
                break
# Doppelte Treffer entfernen
res_d = sorted(set(res_d), key=lambda r: (r[0], r[1]))

# ---------------------------------------------------------------- (e) Zusätze
extra = []
ctext = "\n".join(C)
m = re.search(r"\*\*Umfang:\*\*\s*(\d+) Befehle in (\d+) Domänen.*?Davon (\d+) ab I1, (\d+) ab I2, (\d+) ab I3 und (\d+) ab I4", ctext)
cnt = collections.Counter(v["ms"] for v in cmds.values())
if m:
    claim = tuple(int(x) for x in m.groups())
    actual = (len(cmds), len(domains_tab), cnt["I1"], cnt["I2"], cnt["I3"], cnt["I4"])
    extra.append(("C-Kopf Umfang", "behauptet %s" % (claim,), "gezählt %s" % (actual,), claim == actual))
for d, n in domains_tab.items():
    real = sum(1 for v in cmds.values() if v["domain"] == d)
    if n is not None and n != real:
        extra.append(("C §3 Kopfzeile «%s»" % d, "%d Befehle" % n, "%d gezählt" % real, False))
    if d in domains_over and domains_over[d] != real:
        extra.append(("C §2 Übersicht «%s»" % d, "%d Befehle" % domains_over[d], "%d gezählt" % real, False))
# Profile
prof_lists = {}
for pm in re.finditer(r"\*\*`([a-z]+)`\*\*\s*–\s*(\d+) eigene Tools[^\n]*\n\n([^\n]+)", ctext):
    names = re.findall(r"`([a-z0-9_]+)`", pm.group(3))
    prof_lists[pm.group(1)] = (int(pm.group(2)), names)
core = prof_lists.get("core", (0, []))[1]
for p, (claimed, names) in prof_lists.items():
    unknown = [n for n in names if n not in mcp]
    if len(names) != claimed:
        extra.append(("C §5 Profil «%s»" % p, "%d eigene Tools" % claimed, "%d aufgelistet" % len(names), False))
    if unknown:
        extra.append(("C §5 Profil «%s»" % p, "Tools ohne Befehl", ", ".join(unknown), False))
    # Profilspalte §3 vs. §5
    for n in names:
        if n in mcp:
            pr = cmds[mcp[n]]["profile"]
            if p not in pr and not (p == "core" and "core" in pr):
                extra.append(("C §3↔§5 «%s»" % mcp[n], "in §5 Profil %s" % p, "§3 Spalte: %s" % pr, False))
    # nur-Mensch-Befehle in Profilen
    for n in names:
        if mcp.get(n) in ("permission.create_token", "permission.revoke_token", "permission.set_policy",
                          "plugin.install", "assistant.set_mode", "tender.set_prices", "datasheet.confirm"):
            extra.append(("C §5 «%s»" % p, "Nur-Mensch-Befehl im Profil", n, False))
    if p != "core":
        allnames = list(dict.fromkeys(core + names))
        per = []
        for ms in ("I1", "I2", "I3"):
            per.append(sum(1 for n in allnames if n in mcp and MS_ORDER.get(cmds[mcp[n]]["ms"], 9) <= MS_ORDER[ms]))
        tab = re.search(r"\|\s*`%s`\s*\|[^|]*\|\s*\d+\s*\|\s*(\d+)\s*\|\s*(\d+) / (\d+) / (\d+)" % p, ctext)
        if tab:
            claimed_ms = tuple(int(x) for x in tab.groups()[1:])
            if tuple(per) != claimed_ms:
                extra.append(("C §5 Tabelle «%s» bis I1/I2/I3" % p, "%s" % (claimed_ms,), "gezählt %s" % (tuple(per),), False))
        if len(allnames) > 60:
            extra.append(("C §5 «%s»" % p, "≤ 60 Tools (K02)", "%d" % len(allnames), False))
# §3 Profilspalte nennt Profil, aber §5 listet Befehl nicht
for nm, v in cmds.items():
    for p in re.findall(r"[a-z]+", v["profile"]):
        if p in prof_lists and nm.replace(".", "_") not in prof_lists[p][1]:
            extra.append(("C §3↔§5 «%s»" % nm, "§3 nennt Profil %s" % p, "fehlt in §5-Liste", False))
for i, ln in enumerate(C):
    if re.search(r"≈\s*45 Tools", ln):
        extra.append(("C Zeile %d" % (i + 1), "A K02: lueftung ≈ 56 bei I2", "C zitiert «≈ 45 Tools» (veraltet)", False))
# Fehlercodes in B
err_unknown = []
for fn, lines in B.items():
    for i, ln in enumerate(lines):
        for e in re.findall(r"\b(E_[A-Z][A-Z_]+)\b", ln):
            if e not in errors_c and not e.endswith("_") and e != "E_":
                err_unknown.append((fn, i + 1, e))
# Kurz-ID-Präfixe
prefix_unknown = collections.Counter()
allowed_prefix = r11 | {"WD", "EL", "KN", "ZO"}
for fn, lines in B.items():
    for ln in lines:
        for p in re.findall(r"(?<![A-Za-z]-)(?<![A-Za-z])([A-Z]{2})-\d{3,5}\b", ln):
            if p not in allowed_prefix and p not in ("EN", "RC") and not re.search(r"`(type|level|system):[^`]*" + p, ln):
                prefix_unknown[(fn, p)] += 1
# Monate je Meilenstein
month_bad = []
for fn, lines in list(B.items()) + [("C-befehlsregister.md", C)]:
    for i, ln in enumerate(lines):
        if re.search(r"rutsch|statt|verzöger", ln):
            continue
        for mm in re.finditer(r"(?<![–-])\b(I[0-4])\b(?![–-])[^(|]{0,25}\(\s*([^)]*?M\d+[^)]*)\)", ln):
            exp = ms_month.get(mm.group(1), "")
            months_b = re.findall(r"M(\d+)", mm.group(2))
            months_a = re.findall(r"(\d+)", exp)
            if exp and months_b and months_a and months_a[-1] not in months_b:
                month_bad.append((fn, i + 1, mm.group(1), "(" + mm.group(2)[:40] + ")", exp))

# (f) Feldnamen mit Einheiten-Suffix und nackter Zahl (A08/C 1.3: {"value","unit"} bzw. String mit Einheit)
suffix = collections.Counter()
for fn, lines in list(B.items()) + [("C-befehlsregister.md", C)]:
    for ln in lines:
        for m in re.finditer(r'"([a-z][a-z_]*_(mm|pa|m3h|m2|m|kw|db|pct|c))"\s*:\s*-?[0-9]', ln):
            suffix[(fn, m.group(1))] += 1

# ---------------------------------------------------------------- Ausgabe
def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    for r in rows[:MAXN]:
        out.append("| " + " | ".join(str(x).replace("|", "\\|") for x in r) + " |")
    if len(rows) > MAXN:
        out.append("| … %d weitere |" % (len(rows) - MAXN) + " |" * (len(head) - 1))
    return "\n".join(out)

print("# Lint-Ergebnis %s\n" % ROOT)
print("A-IDs erkannt: %d; C-Befehle: %d in %d Domänen; Fehlercodes C: %d; B-Dateien: %d\n" %
      (len(a_ids), len(cmds), len(domains_tab), len(errors_c), len(B)))
print("## Zusammenfassung\n")
summ = [
    ("(a) Befehlsnamen nicht in C – verschiedene Namen", len({r[2] for r in res_a})),
    ("(a) davon im Abschnitt «Fehlende Befehle» deklariert", len({r[2] for r in res_a if r[3].startswith("Schluss")})),
    ("(a) davon im Text verwendet, nicht im eigenen Abschnitt deklariert", len(undecl)),
    ("(a) davon in keinem B-Abschnitt «Fehlende Befehle» deklariert", len(undecl_any)),
    ("(b) unbekannte Register-IDs", len(res_b)),
    ("(c) Meilenstein-Abweichungen B↔C", len(res_c)),
    ("(d) Zahlen mit Einheit ohne Z-ID, abweichend von A", len(res_d)),
    ("(d) Info: Zahlen mit Einheit ohne Z-ID (alle)", sum(unref_stats.values())),
    ("(e) C-Selbstkonsistenz-Befunde", sum(1 for e in extra if not e[3])),
    ("(e) unbekannte Fehlercodes in B", len(err_unknown)),
    ("(e) unbekannte Kurz-ID-Präfixe in B", len(prefix_unknown)),
    ("(e) Meilenstein-Monat abweichend von R2.2", len(month_bad)),
    ("(f) JSON-Felder mit Einheiten-Suffix + nackter Zahl (A08)", sum(suffix.values())),
]
print(table(["Prüfung", "Anzahl"], summ))
print("\n## (a) Befehlsnamen nicht in C\n")
agg = collections.OrderedDict()
for fn, ln, name, kat in res_a:
    agg.setdefault((name, "Fehlende Befehle" if kat.startswith("Schluss") else "Text"), []).append("%s:%d" % (fn.replace("B-", "").split("-")[0] + "-" + fn.split("-")[2] if fn.count("-") >= 2 else fn, ln))
rows = []
for (name, kat), locs in sorted(agg.items(), key=lambda x: (x[0][1], x[0][0])):
    decl = "ja" if any(name in s for s in declared_missing.values()) else "nein"
    rows.append((name, kat, decl, ", ".join(locs[:6]) + (" …" if len(locs) > 6 else "")))
print(table(["Name", "Fundort-Art", "in «Fehlende Befehle» (irgendwo)", "Fundstellen"], rows))
print("\n## (b) Unbekannte Register-IDs\n")
print(table(["Datei", "Zeile", "ID", "Kontext"], res_b))
print("\n## (c) Meilenstein B ↔ C\n")
print(table(["Datei", "Zeile", "Befehl", "B sagt", "C sagt", "Art"], res_c))
print("\n## (d) Zahlen ohne Z-ID, abweichend von A\n")
print(table(["Datei", "Zeile", "Regel", "Fund", "A sagt", "Kontext"], res_d))
print("\nInfo: unreferenzierte Zahlen mit Einheit je Datei: " + ", ".join("%s %d" % kv for kv in unref_stats.items()))
print("\n## (e) Zusatzprüfungen\n")
print(table(["Prüfpunkt", "Soll/Behauptung", "Ist", "ok"], extra))
print("\nFehlercodes in B, nicht in C §4:\n")
ec = collections.defaultdict(list)
for fn, ln, e in err_unknown:
    ec[e].append("%s:%d" % (fn, ln))
print(table(["Code", "Fundstellen"], [(k, ", ".join(v[:5])) for k, v in sorted(ec.items())]))
print("\nKurz-ID-Präfixe ausserhalb R11 (+WD/EL/KN/ZO aus C 1.3):\n")
print(table(["Datei", "Präfix", "Anzahl"], [(k[0], k[1], v) for k, v in sorted(prefix_unknown.items())]))
print("\nMeilenstein-Monat:\n")
print(table(["Datei", "Zeile", "MS", "Monat B", "Monat A"], month_bad))
print("\n## (f) Einheiten-Suffix in JSON-Beispielen (A08/C 1.3 verlangen String mit Einheit bzw. {value, unit})\n")
agg2 = collections.defaultdict(list)
for (fn, f), n in suffix.items():
    agg2[fn].append("%s×%d" % (f, n))
print(table(["Datei", "Felder"], [(k, ", ".join(v)) for k, v in sorted(agg2.items())]))
