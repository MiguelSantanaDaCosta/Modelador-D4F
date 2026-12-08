#!/usr/bin/env bash
# Refaz TODAS as capturas de tela das funcionalidades (docs/capturas/*.png) e
# reescreve docs/FUNCIONALIDADES.md. Capturas antigas que não pertencem mais a
# nenhum cenário são apagadas. Rode depois de mudar ou acrescentar qualquer
# funcionalidade visível (cenários em src/app/cenarios.rs).
#
#   scripts/capturas.sh                 # todos os cenários
#   scripts/capturas.sh polilinha-oca   # só alguns (não apaga as outras)
#   LARGURA=1500 ALTURA=900 scripts/capturas.sh
#
# Abre a janela do programa por alguns segundos para cada cenário. No Hyprland
# a janela é posta flutuante e redimensionada; em outros ambientes o tamanho
# fica o que o gerenciador de janelas der.
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=${BIN:-target/release/modelador3d}
OUT=docs/capturas
LARGURA=${LARGURA:-1500}
ALTURA=${ALTURA:-900}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

cargo build --release -q
"$BIN" --cenarios > "$TMP/cenarios.json"
if [ $# -gt 0 ]; then
  TODOS=0
  NOMES=("$@")
else
  TODOS=1
  mapfile -t NOMES < <(python3 -I -c 'import json,sys;[print(c["nome"]) for c in json.load(open(sys.argv[1]))]' "$TMP/cenarios.json")
fi

pular="$TMP/puladas.txt"; : > "$pular"
for nome in "${NOMES[@]}"; do
  destino="$OUT/$nome.png"
  MODELADOR_CENARIO="$nome" MODELADOR_CAPTURA="$TMP/$nome.png" MODELADOR_CAPTURA_QUADROS=${QUADROS:-100} \
    "$BIN" 2> "$TMP/$nome.log" &
  pid=$!
  if command -v hyprctl >/dev/null && [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]; then
    for _ in $(seq 1 40); do
      if hyprctl clients -j 2>/dev/null | grep -q "\"pid\": $pid,"; then
        # só a janela deste processo (pid): nunca mexe em outras janelas.
        # Hyprland com configuração em Lua (0.55+) e, se falhar, a sintaxe antiga.
        hyprctl dispatch "hl.dsp.window.float({ action = 'set', window = 'pid:$pid' })" >/dev/null 2>&1 \
          || hyprctl dispatch setfloating "pid:$pid" >/dev/null 2>&1 || true
        hyprctl dispatch "hl.dsp.window.resize({ x = $LARGURA, y = $ALTURA, relative = false, window = 'pid:$pid' })" >/dev/null 2>&1 \
          || hyprctl dispatch resizewindowpixel "exact $LARGURA $ALTURA,pid:$pid" >/dev/null 2>&1 || true
        break
      fi
      sleep 0.1
    done
  fi
  set +e; wait "$pid"; rc=$?; set -e
  if [ "$rc" -eq 0 ] && [ -s "$TMP/$nome.png" ]; then
    mv "$TMP/$nome.png" "$destino"
    echo "ok       $nome"
  else
    motivo=$(grep -h "ignorado\|Não foi possível" "$TMP/$nome.log" | head -1 || true)
    echo "$nome	${motivo:-falhou (código $rc)}" >> "$pular"
    rm -f "$destino"
    echo "pulado   $nome  ${motivo:-}"
  fi
done

if [ "$TODOS" -eq 1 ]; then
  # apaga capturas que não pertencem mais a nenhum cenário
  python3 -I - "$TMP/cenarios.json" "$OUT" <<'PY'
import json,os,sys
nomes={c["nome"] for c in json.load(open(sys.argv[1]))}
for f in os.listdir(sys.argv[2]):
    if f.endswith(".png") and f[:-4] not in nomes:
        os.remove(os.path.join(sys.argv[2], f)); print("apagada  ", f)
PY
fi
python3 -I scripts/gerar_funcionalidades.py "$TMP/cenarios.json" "$OUT" "$pular"
echo "pronto: docs/FUNCIONALIDADES.md"
