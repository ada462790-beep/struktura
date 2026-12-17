"""CI-Probe der Windows-Testversion (Paket 88): spricht wie Claude Desktop über stdio mit
`struktura mcp`, legt einen Kanal und eine Brandschutzklappe an und prüft die Antworten.
Aufruf: python mcp-probe.py <struktura.exe> <Testprojekt.stk> <zugang.json>"""
import json
import subprocess
import sys

exe, projekt, zugang = sys.argv[1:4]
p = subprocess.Popen([exe, "mcp", "--project", projekt, "--token-file", zugang],
                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
n = 0


def rpc(method, params=None, notify=False):
    global n
    m = {"jsonrpc": "2.0", "method": method}
    if params is not None:
        m["params"] = params
    if not notify:
        n += 1
        m["id"] = n
    p.stdin.write(json.dumps(m) + "\n")
    p.stdin.flush()
    if notify:
        return None
    while True:
        line = p.stdout.readline()
        if not line:
            sys.exit("Server beendet")
        r = json.loads(line)
        if r.get("id") == n:
            return r


def call(name, args):
    r = rpc("tools/call", {"name": name, "arguments": args})["result"]
    body = r.get("structuredContent") or {}
    if r.get("isError") or not body.get("ok"):
        sys.exit(f"{name}: {json.dumps(body, ensure_ascii=False)[:500]}")
    print(name, "ok")
    return body["result"]


rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "probe", "version": "1"}})
rpc("notifications/initialized", notify=True)
tools = [t["name"] for t in rpc("tools/list")["result"]["tools"]]
assert "duct_create" in tools and "part_place" in tools, tools
call("library_load", {"types": ["lib:test.rund.rohr", "lib:test.bauteil.klappe"], "apply": True})
kanal = call("duct_create", {
    "type": "lib:test.rund.rohr", "size": "160", "system": "subsystem:ZUL-1",
    "route": {"points": [{"xyz": ["1000 mm", "6000 mm", "0 mm"]}, {"xyz": ["5000 mm", "6000 mm", "0 mm"]}],
              "height": {"edge": "top", "datum": "level:EG.ffb", "offset": "2400 mm"}},
    "apply": True})
el = kanal["elements"][0]
call("part_place", {"category": "fire_damper", "type": "lib:test.bauteil.klappe", "size": "160",
                    "placement": {"insert_into": {"element": el, "at": f"{el}.achse.at[mm=1500]"}},
                    "apply": True})
p.stdin.close()
p.wait(timeout=30)
print("mcp-probe: ok")
