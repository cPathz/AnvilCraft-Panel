#!/usr/bin/env bash
# Bateria de pruebas del Agent Bridge (docs/AGENT_BRIDGE.md, seccion 3).
#
# Uso:
#   bash scripts/probar-bridge.sh "<nombre o uuid de instancia>" [--peligrosas]
#
# Requisitos (el script los verifica y aborta si no se cumplen):
# - panel de desarrollo CON el modulo: `npm run dev:bridge`
# - Ajustes -> "Control por IA" encendido
# - la instancia permitida en sus ajustes ("Permitir control por IA")
# - la instancia en Stopped y NINGUN java corriendo
# - otra instancia que NO este permitida (para C23/C24; si no hay, se saltan)
#
# El token se lee de AppData y se manda en cada pedido. NUNCA se imprime.
#
# --peligrosas agrega C14 (start doble) y C15 (restart). Si B1/B2 volvieran,
# dejan un server huerfano.
#
# Salida: una linea PASS/FAIL por caso + reporte en scratch/pruebas-bridge/.

set -u

B="${BRIDGE_URL:-http://127.0.0.1:8765}"
OBJ="${1:-}"
PELIGROSAS=0
[ "${2:-}" = "--peligrosas" ] && PELIGROSAS=1
J='Content-Type: application/json'

# Token del modulo (modules/agent_bridge/token en AppData). Solo vive en esta
# variable; nunca se imprime ni va al reporte.
APPDATA_UNIX="$(cygpath -u "${APPDATA:-}" 2>/dev/null || printf '%s' "${APPDATA:-}")"
AC_DIR="$APPDATA_UNIX/AnvilCraftPanel"
TOKEN_FILE="$AC_DIR/modules/agent_bridge/token"
TOKEN="$(tr -d '\r\n ' < "$TOKEN_FILE" 2>/dev/null)"

# c = curl autenticado. Para probar SIN token se usa `curl` directo.
c() { curl -H "Authorization: Bearer $TOKEN" "$@"; }

if [ -z "$OBJ" ]; then
    echo "Uso: bash scripts/probar-bridge.sh \"<nombre o uuid>\" [--peligrosas]" >&2
    exit 2
fi

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
DIR_REP="$RAIZ/scratch/pruebas-bridge"
mkdir -p "$DIR_REP"
STAMP="$(date +%Y-%m-%d_%H%M%S)"
REP="$DIR_REP/$STAMP.md"
SSE="$DIR_REP/$STAMP-sse.txt"

PASS=0; FAIL=0; SKIP=0
FILAS=""

# ── helpers ────────────────────────────────────────────────────────────
registrar() { # id resultado detalle
    local id="$1" res="$2" det="$3"
    case "$res" in
        PASS) PASS=$((PASS+1)); icono="✅" ;;
        FAIL) FAIL=$((FAIL+1)); icono="❌" ;;
        *)    SKIP=$((SKIP+1)); icono="⏭️" ;;
    esac
    printf '%-4s %-4s %s\n' "$res" "$id" "$det"
    FILAS="$FILAS| $id | $icono $res | $det |"$'\n'
}

# http METODO RUTA [body] [con_json=1] -> imprime "CODIGO|cuerpo"
http() {
    local m="$1" r="$2" body="${3:-}" conj="${4:-1}" out code
    if [ "$m" = GET ]; then
        out=$(c -s -m 15 -w $'\n%{http_code}' "$B$r")
    elif [ "$conj" = 1 ]; then
        out=$(c -s -m 120 -w $'\n%{http_code}' -X POST "$B$r" -H "$J" -d "$body")
    else
        out=$(c -s -m 120 -w $'\n%{http_code}' -X POST "$B$r" -d "$body")
    fi
    code="${out##*$'\n'}"
    printf '%s|%s' "$code" "${out%$'\n'*}"
}

estado() { c -s -m 10 "$B/status?instance_id=$ID"; }
campo()  { printf '%s' "$1" | sed -n "s/.*\"$2\":\"\{0,1\}\([^,\"}]*\).*/\1/p"; }

esperar_estado() { # estado timeout -> 0 si llega; deja segundos en $T
    local want="$1" max="$2" i
    for i in $(seq 1 "$max"); do
        if [ "$(campo "$(estado)" state)" = "$want" ]; then T=$i; return 0; fi
        sleep 1
    done
    T=$max; return 1
}

contar_java() {
    powershell.exe -NoProfile -Command "(Get-Process java -ErrorAction SilentlyContinue | Measure-Object).Count" 2>/dev/null | tr -d '\r '
}

# ── precondiciones ─────────────────────────────────────────────────────
if [ -z "$TOKEN" ]; then
    echo "ABORTO: no hay token en $TOKEN_FILE. Encende 'Control por IA' en Ajustes." >&2
    exit 3
fi
CODE=$(c -s -o /dev/null -m 3 -w '%{http_code}' "$B/status")
if [ "$CODE" != 200 ]; then
    echo "ABORTO: el bridge no responde bien en $B (http=$CODE). Abri 'npm run dev:bridge' y encende 'Control por IA'." >&2
    exit 3
fi

LISTA=$(c -s -m 10 "$B/instances")
ID=$(printf '%s' "$LISTA" | tr '}' '\n' | grep -F "\"$OBJ\"" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -1)
if [ -z "$ID" ]; then
    echo "ABORTO: '$OBJ' no aparece en /instances: no existe o no tiene acceso de IA." >&2
    exit 3
fi
ACCESO=$(printf '%s' "$LISTA" | tr '}' '\n' | grep -F "\"$ID\"" | sed -n 's/.*"access":"\([a-z]*\)".*/\1/p' | head -1)
if [ "$ACCESO" != "operator" ]; then
    echo "ABORTO: '$OBJ' tiene acceso '$ACCESO'. Ponla en 'Operador' en sus ajustes para probar." >&2
    exit 3
fi
# Una instancia con acceso de solo Lectura (para C29; si no hay, se salta).
LECTURA=$(printf '%s' "$LISTA" | tr '}' '\n' | grep -F '"access":"read"' | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -1)

# Una instancia real que NO este permitida (para probar el aislamiento).
OTRA=""
for f in "$AC_DIR"/instances/*/instance.json; do
    [ -f "$f" ] || continue
    oid=$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' "$f" | head -1)
    if [ -n "$oid" ] && ! printf '%s' "$LISTA" | grep -q "$oid"; then OTRA="$oid"; break; fi
done

EST0=$(campo "$(estado)" state)
if [ "$EST0" != "Stopped" ]; then
    echo "ABORTO: la instancia esta en '$EST0'. Tiene que estar en Stopped." >&2
    exit 3
fi
NJ=$(contar_java)
if [ "${NJ:-0}" != "0" ]; then
    echo "ABORTO: hay $NJ proceso(s) java corriendo. Cerralos antes de probar." >&2
    exit 3
fi

echo "Bridge: $B   Instancia: $OBJ ($ID)   Peligrosas: $PELIGROSAS"
echo

# ── casos sin server ───────────────────────────────────────────────────
R=$(http GET /instances); [ "${R%%|*}" = 200 ] && printf '%s' "$R" | grep -q "$ID" \
    && registrar C01 PASS "200, la instancia aparece" || registrar C01 FAIL "${R:0:120}"

R=$(http GET /status); [ "${R%%|*}" = 200 ] && printf '%s' "$R" | grep -q running_count \
    && registrar C02 PASS "200 global" || registrar C02 FAIL "${R:0:120}"

R=$(http GET "/status?instance_id=$ID"); [ "${R%%|*}" = 200 ] \
    && registrar C03 PASS "200, state=$(campo "$R" state)" || registrar C03 FAIL "${R:0:120}"

# Un id que no existe tampoco esta permitido: 403 (no revela si existe).
R=$(http GET "/status?instance_id=no-existe"); [ "${R%%|*}" = 403 ] \
    && registrar C04 PASS "403" || registrar C04 FAIL "esperaba 403, llego ${R%%|*}"

R=$(http POST /start "{\"id\":\"$ID\"}" 0); [ "${R%%|*}" = 415 ] \
    && registrar C05 PASS "415" || registrar C05 FAIL "esperaba 415, llego ${R%%|*}"

R=$(http POST /start '{}'); [ "${R%%|*}" = 422 ] \
    && registrar C06 PASS "422" || registrar C06 FAIL "esperaba 422, llego ${R%%|*}"

R=$(http POST /start '{"id":"no-existe"}'); [ "${R%%|*}" = 403 ] \
    && registrar C07 PASS "403" || registrar C07 FAIL "esperaba 403, llego ${R%%|*}"

R=$(http POST /cmd "{\"id\":\"$ID\",\"command\":\"list\"}"); [ "${R%%|*}" = 409 ] \
    && registrar C08 PASS "409" || registrar C08 FAIL "esperaba 409, llego ${R%%|*} (B3)"

R=$(http POST /stop "{\"id\":\"$ID\"}"); [ "${R%%|*}" = 409 ] \
    && registrar C09 PASS "409" || registrar C09 FAIL "esperaba 409, llego ${R%%|*} (B3)"

# ── seguridad ──────────────────────────────────────────────────────────
codigo() { curl -s -o /dev/null -m 10 -w '%{http_code}' "$@"; }

C=$(codigo "$B/instances")
[ "$C" = 401 ] && registrar C19 PASS "401 sin token" || registrar C19 FAIL "esperaba 401, llego $C"

C=$(codigo -H "Authorization: Bearer token-incorrecto-0000000000000000000000000000000000000000" "$B/instances")
[ "$C" = 401 ] && registrar C20 PASS "401 token incorrecto" || registrar C20 FAIL "esperaba 401, llego $C"

C=$(codigo -H "Authorization: Bearer $TOKEN" -H "Host: evil.example:8765" "$B/instances")
[ "$C" = 403 ] && registrar C21 PASS "403 Host ajeno (DNS rebinding)" || registrar C21 FAIL "esperaba 403, llego $C"

C=$(codigo -H "Authorization: Bearer $TOKEN" -H "Origin: http://evil.example" "$B/instances")
[ "$C" = 403 ] && registrar C22 PASS "403 pedido de navegador (Origin)" || registrar C22 FAIL "esperaba 403, llego $C"

if [ -n "$OTRA" ]; then
    S=0
    for ruta in "/status?instance_id=$OTRA" "/logs?instance_id=$OTRA" "/logs/stream?instance_id=$OTRA"; do
        [ "$(codigo -H "Authorization: Bearer $TOKEN" "$B$ruta")" = 403 ] || S=1
    done
    for ep in start stop restart; do
        [ "$(codigo -H "Authorization: Bearer $TOKEN" -X POST "$B/$ep" -H "$J" -d "{\"id\":\"$OTRA\"}")" = 403 ] || S=1
    done
    [ "$(codigo -H "Authorization: Bearer $TOKEN" -X POST "$B/cmd" -H "$J" -d "{\"id\":\"$OTRA\",\"command\":\"list\"}")" = 403 ] || S=1
    [ "$S" = 0 ] && registrar C23 PASS "instancia no permitida: 403 en los 7 endpoints" \
                 || registrar C23 FAIL "algun endpoint no devolvio 403 para una instancia no permitida"
    printf '%s' "$LISTA" | grep -q "$OTRA" \
        && registrar C24 FAIL "/instances muestra una instancia no permitida" \
        || registrar C24 PASS "/instances no muestra instancias no permitidas"
else
    registrar C23 SKIP "no hay otra instancia para probar el aislamiento"
    registrar C24 SKIP "no hay otra instancia para probar el aislamiento"
fi

R=$(http POST /cmd "{\"id\":\"$ID\",\"command\":\"say hola\\nop alguien\"}"); [ "${R%%|*}" = 400 ] \
    && registrar C25 PASS "400 comando de varias lineas" || registrar C25 FAIL "esperaba 400, llego ${R%%|*}"

# ── politica de comandos (docs/AGENT_MCP.md §6) ───────────────────────
# Se decide ANTES de mirar si el server corre: no hace falta arrancarlo.
S=0; MAL=""
for cmd in "op Hacker123" "/OP Hacker123" "minecraft:op Hacker123" "execute run op Hacker123" \
           "deop Luis" "reload" "lp user Hacker permission set *" "essentials:sudo Luis op x" "stop" "seed"; do
    R=$(http POST /cmd "{\"id\":\"$ID\",\"command\":\"$cmd\"}")
    if [ "${R%%|*}" != 403 ] || ! printf '%s' "$R" | grep -q '"code":"forbidden_command"'; then S=1; MAL="$MAL [$cmd -> ${R%%|*}]"; fi
done
[ "$S" = 0 ] && registrar C27 PASS "10 comandos prohibidos (incl. disfrazados) -> 403 forbidden_command" \
             || registrar C27 FAIL "no bloqueados:$MAL"

S=0; MAL=""
for cmd in "kick Steve" "whitelist add Hacker123" "gamemode creative Steve" "algun-plugin hacer-algo"; do
    R=$(http POST /cmd "{\"id\":\"$ID\",\"command\":\"$cmd\"}")
    if [ "${R%%|*}" != 403 ] || ! printf '%s' "$R" | grep -q '"code":"approval_required"'; then S=1; MAL="$MAL [$cmd -> ${R%%|*}]"; fi
done
[ "$S" = 0 ] && registrar C28 PASS "4 comandos no seguros -> 403 approval_required (no se ejecutan)" \
             || registrar C28 FAIL "mal clasificados:$MAL"

if [ -n "$LECTURA" ]; then
    S=0
    [ "$(codigo -H "Authorization: Bearer $TOKEN" "$B/status?instance_id=$LECTURA")" = 200 ] || S=1
    for ep in start stop restart; do
        R=$(http POST "/$ep" "{\"id\":\"$LECTURA\"}")
        { [ "${R%%|*}" = 403 ] && printf '%s' "$R" | grep -q '"code":"read_only"'; } || S=1
    done
    R=$(http POST /cmd "{\"id\":\"$LECTURA\",\"command\":\"list\"}")
    { [ "${R%%|*}" = 403 ] && printf '%s' "$R" | grep -q '"code":"read_only"'; } || S=1
    [ "$S" = 0 ] && registrar C29 PASS "instancia en Lectura: ve estado; start/stop/restart/cmd -> 403 read_only" \
                 || registrar C29 FAIL "la instancia en Lectura pudo hacer algo de Operador"
else
    registrar C29 SKIP "no hay instancia en nivel Lectura"
fi

# C18: keep-alive del SSE sin server (dura ~20 s)
KA=$(c -s -N -m 20 "$B/logs/stream?instance_id=$ID" | grep -c '^:')
[ "${KA:-0}" -ge 1 ] && registrar C18 PASS "$KA keep-alive en 20 s" || registrar C18 FAIL "sin keep-alive en 20 s"

# ── ciclo de vida ──────────────────────────────────────────────────────
# SSE en segundo plano durante el arranque. curl en Windows no vacia el buffer
# hasta terminar y no se deja matar limpio desde bash: por eso tiene tiempo
# limite (-m) y se ESPERA a que termine solo antes de contar (C11).
SSE_SEG=40
c -s -N -m "$SSE_SEG" "$B/logs/stream?instance_id=$ID" > "$SSE" 2>/dev/null &
SSE_PID=$!
sleep 1

R=$(http POST /start "{\"id\":\"$ID\"}")
if [ "${R%%|*}" = 200 ] && esperar_estado Running 120; then
    PID1=$(campo "$(estado)" pid)
    registrar C10 PASS "Running en ${T}s (pid $PID1)"
    CORRIENDO=1
else
    registrar C10 FAIL "start=${R%%|*}, estado=$(campo "$(estado)" state) tras ${T}s"
    CORRIENDO=0
fi

if [ "$CORRIENDO" = 1 ]; then
    wait "$SSE_PID" 2>/dev/null   # termina solo a los $SSE_SEG s
    N=$(grep -c '^data:' "$SSE")
    [ "$N" -ge 1 ] && registrar C11 PASS "$N eventos en los primeros ${SSE_SEG}s" || registrar C11 FAIL "0 eventos SSE en ${SSE_SEG}s"

    http POST /cmd "{\"id\":\"$ID\",\"command\":\"list\"}" >/dev/null; sleep 3
    PM=$(campo "$(estado)" players_max)
    [ "${PM:-0}" -gt 0 ] 2>/dev/null && registrar C12 PASS "players_max=$PM" || registrar C12 FAIL "players_max=${PM:-?}"

    c -s -m 10 "$B/logs?instance_id=$ID&lines=100" | grep -q 'There are' \
        && registrar C13 PASS "/logs trae la respuesta de list" || registrar C13 FAIL "no aparece 'There are' en /logs"

    if [ "$PELIGROSAS" = 1 ]; then
        R=$(http POST /start "{\"id\":\"$ID\"}"); sleep 5
        PID2=$(campo "$(estado)" pid); NJ=$(contar_java)
        if [ "${R%%|*}" = 409 ] && [ "$PID2" = "$PID1" ] && [ "$NJ" = 1 ]; then
            registrar C14 PASS "409, mismo pid, 1 java"
        else
            registrar C14 FAIL "start=${R%%|*}, pid $PID1->$PID2, java=$NJ (B1)"
            if [ "$NJ" != 1 ] || [ "$PID2" != "$PID1" ]; then
                echo "  !! Posible server HUERFANO. Paralo con /stop desde el juego antes de seguir." >&2
                echo "  !! Se omite C15 para no encadenar fallos." >&2
                PELIGROSAS=0
            fi
        fi
    else
        registrar C14 SKIP "peligrosa (usar --peligrosas)"
    fi

    if [ "$PELIGROSAS" = 1 ]; then
        PIDA=$(campo "$(estado)" pid)
        R=$(http POST /restart "{\"id\":\"$ID\"}")
        sleep 2
        if [ "${R%%|*}" = 200 ] && esperar_estado Running 150; then
            PIDB=$(campo "$(estado)" pid); NJ=$(contar_java)
            [ "$PIDB" != "$PIDA" ] && [ "$NJ" = 1 ] \
                && registrar C15 PASS "Running de nuevo, pid $PIDA->$PIDB, 1 java" \
                || registrar C15 FAIL "pid $PIDA->$PIDB, java=$NJ"
        else
            registrar C15 FAIL "restart=${R%%|*}, estado=$(campo "$(estado)" state)"
        fi
    else
        registrar C15 SKIP "peligrosa o saltada"
    fi

    R=$(http POST /stop "{\"id\":\"$ID\"}")
    if esperar_estado Stopped 60; then
        registrar C16 PASS "Stopped en ${T}s"
    else
        registrar C16 FAIL "estado=$(campo "$(estado)" state) tras 60 s"
    fi
    sleep 3
    NJ=$(contar_java)
    [ "$NJ" = 0 ] && registrar C17 PASS "0 java" || registrar C17 FAIL "$NJ java vivos tras stop"
else
    for c in C11 C12 C13 C14 C15 C16 C17; do registrar "$c" SKIP "el server no arranco (C10)"; done
fi

wait "$SSE_PID" 2>/dev/null   # por si C10 fallo y no se espero arriba
NSSE=$(grep -c '^data:' "$SSE")

# ── reporte ────────────────────────────────────────────────────────────
{
    echo "# Prueba del bridge — $STAMP"
    echo
    echo "- Rama: \`$(git -C "$RAIZ" branch --show-current 2>/dev/null)\` @ \`$(git -C "$RAIZ" rev-parse --short HEAD 2>/dev/null)\`"
    echo "- Instancia: $OBJ (\`$ID\`)"
    echo "- Peligrosas: $([ "${2:-}" = "--peligrosas" ] && echo si || echo no)"
    echo "- Resultado: **$PASS PASS / $FAIL FAIL / $SKIP SKIP**"
    echo "- Eventos SSE capturados en total: $NSSE (\`$(basename "$SSE")\`)"
    echo
    echo "| Caso | Resultado | Detalle |"
    echo "|---|---|---|"
    printf '%s' "$FILAS"
} > "$REP"

echo
echo "Resultado: $PASS PASS / $FAIL FAIL / $SKIP SKIP"
echo "Reporte: $REP"
echo "Siguiente: actualizar docs/AGENT_BRIDGE.md (matriz §3 + bitacora §6)."
[ "$FAIL" = 0 ]
