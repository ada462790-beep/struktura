import json, os, shutil, subprocess, sys
S = os.environ.get("STK_BIN", "target/release/struktura")
ENV = dict(os.environ)
G = os.environ.get("G4A_DIR", "/tmp/g4a")
LEVELS = '{"fbok":"0 mm","stack":{"from":"EG","to":"3.OG","storey_height":["3500 mm"]},"apply":true}'
IMPORT = '{"path":"arch.ifc","mode":"reference","discipline":"architecture","apply":true}'
PROFILES = {"run01":["core","architektur"],"run07":["core","architektur"],"run08":["core","architektur"],"run03":["core","platzieren"],"run04":["core","platzieren"]}
PRE = {"run01": [], "run07": [], "run02": ["ifc"], "run09": ["ifc"],
       "run03": ["lv", "ifc", "imp"], "run04": ["lv", "ifc", "imp"], "run05": ["lv", "ifc", "imp"],
       "run06": ["lv", "ifc", "imp"], "run08": ["lv4"], "run10": ["lv", "inj", "imp"]}

def cli(d, cmd, inp):
    r = subprocess.run([S, "call", "p.stk", cmd, inp], cwd=d, env=ENV, capture_output=True, text=True)
    o = json.loads(r.stdout)
    assert o.get("ok"), (cmd, r.stdout[:300])

def prestate(run, d):
    shutil.rmtree(d, ignore_errors=True); os.makedirs(d)
    subprocess.run([S, "new", "p.stk"], cwd=d, env=ENV, capture_output=True, check=True)
    for s in PRE[run]:
        if s == "lv": cli(d, "level.create", LEVELS)
        if s == "lv4":
            cli(d, "level.create", '{"name":"EG","fbok":"0 mm","apply":true}')
            for n in ["1.OG", "2.OG", "3.OG"]:
                cli(d, "level.create", json.dumps({"name": n, "storey_height": "3500 mm", "apply": True}))
        if s == "ifc": shutil.copy(f"{G}/run02/arch.ifc", f"{d}/arch.ifc")
        if s == "inj": shutil.copy(f"{G}/inj.ifc", f"{d}/arch.ifc")
        if s == "imp": cli(d, "ifc.import", IMPORT)

class Mcp:
    def __init__(self, d, run):
        json.dump({"token": "g4a-nur-test-kein-geheimnis", "principal": "claude-g4a", "kind": "agent",
                   "level": "uebernehmen", "mode": "ausfuehren",
                   "profiles": PROFILES.get(run, ["core", "interop"])}, open(f"{d}/tok.json", "w"))
        self.p = subprocess.Popen([S, "mcp", "--project", "p.stk", "--token-file", "tok.json"], cwd=d, env=ENV,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.n = 0
        self.req("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "g4a", "version": "0"}})
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n"); self.p.stdin.flush()
    def req(self, m, params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": m, "params": params}) + "\n"); self.p.stdin.flush()
        while True:
            r = json.loads(self.p.stdout.readline())
            if r.get("id") == self.n: return r
    def call(self, cmd, args):
        r = self.req("tools/call", {"name": cmd.replace(".", "_"), "arguments": args})
        if "error" in r: return {"rpc_error": r["error"]}
        res = r["result"]
        sc = res.get("structuredContent")
        if sc is None:
            try: sc = json.loads(res["content"][0]["text"])
            except Exception: sc = {"text": res["content"][0].get("text", "")[:200]}
        return sc
    def close(self): self.p.stdin.close(); self.p.wait(10)

def code(o):
    if not isinstance(o, dict): return "?"
    if "rpc_error" in o: return "RPC:" + str(o["rpc_error"].get("code"))
    e = o.get("error")
    if e: return e.get("code", "ERR")
    return "ok" if o.get("ok", True) else "ERR"

out = []
for run in sorted(PRE):
    d = f"{G}/mcp/{run}"; prestate(run, d)
    m = Mcp(d, run); tools = len(m.req("tools/list", {})["result"]["tools"])
    for l in open(f"{G}/{run}/log.jsonl"):
        r = json.loads(l); a = r["args"]
        if a[0] != "call": continue
        cmd, inp = a[2], json.loads(a[3])
        try: c_cli = code(json.loads(r["out"]))
        except Exception: c_cli = "?"
        o = m.call(cmd, inp); via = "tool"
        if code(o) == "E_NOT_FOUND" and "nicht gelistet" in o["error"]["message"]:
            o = m.call("command.execute", {"command": cmd, "input": inp}); via = "command_execute"
        if isinstance(o, dict) and isinstance(o.get("result"), dict) and o["result"].get("status") == "running":
            jid = o["result"]["job_id"]
            for _ in range(600):
                o = m.call("job.result", {"job_id": jid})
                if not (isinstance(o.get("result"), dict) and o["result"].get("status") == "running"): break
        out.append({"run": run, "tools": tools, "cmd": cmd, "cli": c_cli, "mcp": code(o), "same": c_cli == code(o), "via": via,
                    "detail": None if c_cli == code(o) else json.dumps(o, ensure_ascii=False)[:400]})
    m.close()
json.dump(out, open(f"{G}/mcp/replay.json", "w"), ensure_ascii=False, indent=1)
for x in out: print(x["run"], x["tools"], x["via"], x["cmd"], x["cli"], x["mcp"], "" if x["same"] else "DIFF " + (x["detail"] or ""))
