#!/usr/bin/env bash
# Abnahme Paket 10: MCP Inspector (Referenz-Werkzeug) listet das Profil deterministisch sortiert.
# Aufruf: scripts/mcp-inspector-check.sh <datei.stk> <token-datei>
# Braucht Node (npx). Startet `struktura mcp` zweimal über stdio und vergleicht die Listen.
set -euo pipefail
stk="$1"; tok="$2"
bin="${STRUKTURA_BIN:-target/debug/struktura}"
inspector="@modelcontextprotocol/inspector@${INSPECTOR_VERSION:-2.19.0}"
tmp="$(mktemp -d)"
for i in 1 2; do
  npx -y "$inspector" --cli "$bin" mcp --project "$stk" --token-file "$tok" --method tools/list > "$tmp/list$i.json"
done
python3 - "$tmp/list1.json" "$tmp/list2.json" <<'PY'
import json, sys
a, b = (json.load(open(p)) for p in sys.argv[1:3])
names = [t["name"] for t in a["tools"]]
assert names == sorted(names), "nicht sortiert"
assert a == b, "zwei Läufe unterscheiden sich"
print(f"ok: {len(names)} Tools, sortiert und byte-gleich")
print(", ".join(names))
PY
