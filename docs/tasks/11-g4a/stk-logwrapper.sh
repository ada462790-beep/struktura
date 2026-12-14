#!/bin/bash
# Protokoll-Hülle für die G4a-Läufe: jeder Aufruf mit Argumenten, Exitcode und Antwort als JSON-Zeile.
LOG="${STK_RUN_LOG:?STK_RUN_LOG fehlt}"
OUT=$(/home/user/struktura/target/release/struktura "$@" 2>/tmp/g4a/.err.$$)
CODE=$?
ERR=$(cat /tmp/g4a/.err.$$); rm -f /tmp/g4a/.err.$$
python3 -c 'import json,sys,time; print(json.dumps({"t": time.time(), "args": sys.argv[1:-3], "exit": int(sys.argv[-3]), "out": sys.argv[-2], "err": sys.argv[-1]}, ensure_ascii=False))' "$@" "$CODE" "$OUT" "$ERR" >> "$LOG"
printf '%s\n' "$OUT"
[ -n "$ERR" ] && printf '%s\n' "$ERR" >&2
exit $CODE
