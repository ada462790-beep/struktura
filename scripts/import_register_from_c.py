"""Einmaliger Import (Paket 3, ADR-0003): erzeugt register/commands.toml und register/errors.toml
aus docs/konzept/C-befehlsregister.md. Danach ist register/ führend; C wird mit `cargo xtask regen`
erzeugt. Aufruf: python3 -I scripts/import_register_from_c.py docs/konzept/C-befehlsregister.md register/
"""
import re
import sys
from pathlib import Path


def cells(line):
    parts = [c.strip() for c in line.strip().strip("|").split("|")]
    return parts


def unbt(s):
    return s.strip().strip("`")


def q(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def main(src, outdir):
    text = Path(src).read_text(encoding="utf-8").splitlines()
    sec = None
    domain = None
    cmds, errs, warns = [], [], []
    for line in text:
        m = re.match(r"^### 3\.\d+[a-z]? `([a-z0-9_]+)`", line)
        if m:
            domain = m.group(1)
        if line.startswith("## "):
            sec = line[3:4]
            domain = None if sec != "3" else domain
        if line.startswith("### 4.1"):
            sec = "4.1"
        if not line.startswith("| `"):
            continue
        c = cells(line)
        if sec == "3" and domain and len(c) == 7 and re.fullmatch(r"`[a-z0-9_]+(\.[a-z0-9_]+)+`", c[0]):
            name = unbt(c[0])
            profiles = [] if c[6] in ("–", "-", "") else [p.strip() for p in c[6].split(",")]
            cmds.append(dict(name=name, domain=name.split(".")[0], purpose=c[1], level=c[2],
                             side_effect=c[3], job=c[4] == "ja", milestone=c[5], profiles=profiles))
        elif sec == "4" and len(c) == 4 and c[0].startswith("`E_"):
            errs.append(dict(code=unbt(c[0]), meaning=c[1], retryable=c[2], hint=c[3]))
        elif sec == "4.1" and len(c) >= 3 and c[0].startswith("`W_"):
            warns.append(dict(code=unbt(c[0]), meaning=c[1], source=c[2]))
    names = [x["name"] for x in cmds]
    dup = {n for n in names if names.count(n) > 1}
    if dup:
        sys.exit(f"doppelte Befehle in C: {sorted(dup)}")
    out = Path(outdir)
    out.mkdir(exist_ok=True)
    lines = ["# Einzige Befehlsquelle (A28). Erstimport aus C v2.2 am 14.12.2026 per",
             "# scripts/import_register_from_c.py. Änderungen nur mit Freigabe des Auftraggebers (CODEOWNERS).",
             "# Felder: name, purpose, level (lesen|vorschlagen|uebernehmen|verwalten), side_effect, job, milestone, profiles.",
             ""]
    for x in cmds:
        lines += ["[[command]]", f"name = {q(x['name'])}", f"purpose = {q(x['purpose'])}",
                  f"level = {q(x['level'])}", f"side_effect = {q(x['side_effect'])}",
                  f"job = {'true' if x['job'] else 'false'}", f"milestone = {q(x['milestone'])}",
                  "profiles = [" + ", ".join(q(p) for p in x["profiles"]) + "]", ""]
    (out / "commands.toml").write_text("\n".join(lines), encoding="utf-8")
    el = ["# Fehler- und Warnungscodes (C §4, §4.1). Erstimport 14.12.2026.", ""]
    for e in errs:
        el += ["[[error]]", f"code = {q(e['code'])}", f"meaning = {q(e['meaning'])}",
               f"retryable = {q(e['retryable'])}", f"hint = {q(e['hint'])}", ""]
    for w in warns:
        el += ["[[warning]]", f"code = {q(w['code'])}", f"meaning = {q(w['meaning'])}", f"source = {q(w['source'])}", ""]
    (out / "errors.toml").write_text("\n".join(el), encoding="utf-8")
    from collections import Counter
    ms = Counter(x["milestone"] for x in cmds)
    print(f"{len(cmds)} Befehle, {len(set(x['domain'] for x in cmds))} Domänen, MS {dict(sorted(ms.items()))}, "
          f"{len(errs)} Fehler, {len(warns)} Warnungen")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
