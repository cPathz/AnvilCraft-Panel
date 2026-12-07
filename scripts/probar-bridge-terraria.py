r"""Batería del bridge para una instancia de Terraria (TShock). La de
Minecraft es `probar-bridge.sh`; esta prueba lo propio de Terraria
(`docs/AGENT_BRIDGE.md` §6, 2026-11-22, y `docs/TERRARIA_SERVIDOR.md` §10).

uso (desde la raíz del repo, con `npm run dev:bridge` abierto, "Control por
IA" encendido y la instancia permitida como Operador, detenida y con un
mundo que todavía NO existe, para probar "Detener durante el arranque"):

    python scripts/probar-bridge-terraria.py "%APPDATA%\AnvilCraftPanel" <nombre> <carpeta>

<carpeta> es el nombre de la carpeta de la instancia (`instances/<carpeta>`).
Repetirla después de actualizar TShock o .NET.
Nunca imprime secretos: el token, el código de setup y la contraseña solo se
usan para comprobar que NO llegan a la IA (se informa sí/no).
"""
import http.client, json, os, subprocess, sys, threading, time

AF, NOMBRE, CARPETA = sys.argv[1], sys.argv[2], sys.argv[3]
TOKEN = open(os.path.join(AF, "modules", "agent_bridge", "token"), encoding="utf-8").read().strip()
H = {"Authorization": f"Bearer {TOKEN}", "Host": "127.0.0.1:8765"}
res = []

def pedir(metodo, ruta, cuerpo=None):
    c = http.client.HTTPConnection("127.0.0.1", 8765, timeout=30)
    h = dict(H)
    datos = None
    if cuerpo is not None:
        datos = json.dumps(cuerpo); h["Content-Type"] = "application/json"
    c.request(metodo, ruta, datos, h)
    r = c.getresponse(); cuerpo = r.read().decode("utf-8", "replace")
    try:
        return r.status, json.loads(cuerpo)
    except ValueError:
        return r.status, cuerpo

def caso(id_, ok, detalle):
    res.append((id_, ok)); print(f"{'PASS' if ok else 'FAIL'} {id_}  {detalle}", flush=True)

def estado(iid):
    return pedir("GET", f"/status?instance_id={iid}")[1].get("state")

def esperar(iid, estados, seg):
    t0 = time.time()
    while time.time() - t0 < seg:
        s = estado(iid)
        if s in estados:
            return s, time.time() - t0
        time.sleep(1)
    return estado(iid), time.time() - t0

def tshock_vivos():
    out = subprocess.run(["tasklist", "/FI", "IMAGENAME eq TShock.Server.exe"], capture_output=True, text=True).stdout
    return out.count("TShock.Server.exe")

# ── stream SSE en un hilo (lo que vería una IA) ─────────────────────
lineas = []
def stream(iid):
    c = http.client.HTTPConnection("127.0.0.1", 8765, timeout=600)
    c.request("GET", f"/logs/stream?instance_id={iid}", headers=H)
    r = c.getresponse()
    buf = b""
    while True:
        b = r.read1(4096) if hasattr(r, "read1") else r.read(1)
        if not b:
            break
        buf += b
        while b"\n" in buf:
            l, buf = buf.split(b"\n", 1)
            l = l.decode("utf-8", "replace")
            if l.startswith("data:"):
                try:
                    lineas.append(json.loads(l[5:])["line"])
                except Exception:
                    lineas.append(l[5:])

st, inst = pedir("GET", "/instances")
t1 = next((i for i in inst if i["name"] == NOMBRE), None)
caso("T01", st == 200 and t1 is not None and t1["loader"] == "TShock", f"/instances muestra {NOMBRE} con motor {t1 and t1['loader']}")
if not t1:
    sys.exit(1)
iid = t1["id"]
carpeta = os.path.join(AF, "instances", CARPETA, "server")
inst_json = json.load(open(os.path.join(AF, "instances", CARPETA, "instance.json"), encoding="utf-8"))
caso("T02", estado(iid) == "Stopped" and tshock_vivos() == 0, "arranca de cero: Stopped y sin TShock vivo")

threading.Thread(target=stream, args=(iid,), daemon=True).start()
time.sleep(2)

# ── 1. Primer arranque (genera el mundo) + Detener a mitad ──────────
st, _ = pedir("POST", "/start", {"id": iid})
s1, _ = esperar(iid, {"Starting"}, 15)
caso("T03", st == 200 and s1 == "Starting", f"start -> {st}, estado {s1}")
time.sleep(10)  # todavía generando el mundo
gen = estado(iid)
st, _ = pedir("POST", "/stop", {"id": iid})
s2 = estado(iid)
caso("T04", st == 200 and gen == "Starting" and s2 == "Stopping",
     f"Detener DURANTE el arranque (estaba {gen}) -> {st}, queda {s2} (pendiente)")
s3, t = esperar(iid, {"Stopped"}, 240)
time.sleep(2)
mundo = os.path.join(carpeta, "worlds", inst_json["settings"]["world_name"] + ".wld")
caso("T05", s3 == "Stopped" and tshock_vivos() == 0 and os.path.isfile(mundo),
     f"terminó de arrancar, recibió exit y se apagó solo: {s3} en {t:.0f}s, TShock vivos={tshock_vivos()}, mundo creado={os.path.isfile(mundo)}")
caso("T06", any("server started" in l.lower() for l in lineas) and any("shutting down" in l.lower() for l in lineas),
     "el stream vio 'Server started' y después 'Server shutting down'")

# ── 2. Segundo arranque (mundo ya creado) ───────────────────────────
st, _ = pedir("POST", "/start", {"id": iid})
s, t = esperar(iid, {"Running"}, 120)
caso("T07", st == 200 and s == "Running", f"start -> Running en {t:.0f}s")
time.sleep(3)

# ── 3. Comandos (UTF-16 por el runtime) y política ──────────────────
antes = os.path.getmtime(mundo)
st, _ = pedir("POST", "/cmd", {"id": iid, "command": "save"})
for _ in range(30):
    time.sleep(1)
    if os.path.getmtime(mundo) != antes:
        break
caso("T08", st == 200 and os.path.getmtime(mundo) != antes, f"cmd save -> {st}, guardó el mundo={os.path.getmtime(mundo) != antes}")

def codigo(cmd):
    st, b = pedir("POST", "/cmd", {"id": iid, "command": cmd})
    return st, (b.get("code") if isinstance(b, dict) else b)
prohibidos = ["password", "/password", ".password", "setup", "user add Hacker x owner", ".user add Hacker x owner",
              "exit", "off", "ban add x", "whitelist add x", "tshock:group addperm default *"]
mal = [c for c in prohibidos if codigo(c) != (403, "forbidden_command")]
caso("T09", not mal, f"{len(prohibidos)} comandos prohibidos -> 403 forbidden_command" + (f" (fallaron: {mal})" if mal else ""))
aprob = ["kick x", "time noon", "list", "tps", "op Luis"]
mal = [c for c in aprob if codigo(c) != (403, "approval_required")]
caso("T10", not mal, f"{len(aprob)} no seguros (incl. 'list'/'tps' de Minecraft) -> 403 approval_required" + (f" (fallaron: {mal})" if mal else ""))

# ── 4. Secretos ─────────────────────────────────────────────────────
clave = json.load(open(os.path.join(AF, "instances", CARPETA, "instance.json"), encoding="utf-8"))["settings"]["password"]
st, _ = pedir("POST", "/cmd", {"id": iid, "command": f"say la clave es {clave}"})
time.sleep(3)
codigo_setup = open(os.path.join(carpeta, "tshock", "setup-code.txt"), encoding="utf-8").read().strip() \
    if os.path.isfile(os.path.join(carpeta, "tshock", "setup-code.txt")) else None
todo = "\n".join(lineas)
caso("T11", codigo_setup is not None and codigo_setup not in todo and "/setup [REDACTED]" in todo,
     f"stream: código de setup tapado (hay código={codigo_setup is not None}, filtrado={codigo_setup in todo if codigo_setup else '-'}, se ve '/setup [REDACTED]'={'/setup [REDACTED]' in todo})")
caso("T12", st == 200 and clave not in todo and "[REDACTED]" in todo and any("la clave es [REDACTED]" in l for l in lineas),
     f"stream: la contraseña dicha con 'say' sale tapada (filtrada={clave in todo})")
st, logs = pedir("GET", f"/logs?instance_id={iid}&lines=500")
texto = "\n".join(logs) if isinstance(logs, list) else ""
caso("T13", st == 200 and len(logs) > 0 and clave not in texto and (codigo_setup or "§") not in texto,
     f"/logs: {len(logs) if isinstance(logs, list) else 0} líneas del log de TShock, sin contraseña ni código")
st, s = pedir("GET", f"/status?instance_id={iid}")
caso("T14", st == 200 and s.get("state") == "Running" and s.get("pid"), f"status: {s.get('state')}, pid {'sí' if s.get('pid') else 'no'}, jugadores {s.get('players_online')}/{s.get('players_max')}")

# ── 5. Reiniciar y detener ──────────────────────────────────────────
pid_antes = s.get("pid")
st, _ = pedir("POST", "/restart", {"id": iid})
s, t = esperar(iid, {"Running"}, 120)
pid = pedir("GET", f"/status?instance_id={iid}")[1].get("pid")
caso("T15", st == 200 and s == "Running" and pid != pid_antes and tshock_vivos() == 1, f"restart -> {s}, PID nuevo={pid != pid_antes}, TShock vivos={tshock_vivos()}")
st, _ = pedir("POST", "/stop", {"id": iid})
s, t = esperar(iid, {"Stopped"}, 90)
time.sleep(2)
caso("T16", s == "Stopped" and tshock_vivos() == 0, f"stop -> {s} en {t:.0f}s, TShock vivos={tshock_vivos()}")

ok = sum(1 for _, o in res if o)
print(f"\nResultado: {ok} PASS / {len(res) - ok} FAIL")
