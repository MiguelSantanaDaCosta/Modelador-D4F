#!/usr/bin/env bash
# Refaz TODAS as capturas de tela das funcionalidades (docs/capturas/*.png) e
# reescreve docs/FUNCIONALIDADES.md. Capturas antigas que não pertencem mais a
# nenhum cenário são apagadas. Rode depois de mudar ou acrescentar qualquer
# funcionalidade visível (cenários em src/app/cenarios.rs).
#
#   scripts/capturas.sh                 # todos os cenários
#   scripts/capturas.sh polilinha-oca   # só alguns (não apaga as outras)
#
# NÃO abre janela, NÃO usa monitor, teclado nem mouse: a interface é desenhada
# fora da tela (egui_kittest + wgpu), então dá para rodar enquanto você trabalha.
# FONTE_FALLBACK=/caminho/fonte.ttf troca a fonte de reserva dos símbolos.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=docs/capturas
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

cargo build --release -q
target/release/modelador3d --cenarios > "$TMP/cenarios.json"
if [ $# -gt 0 ]; then
  TODOS=0
  export CENARIOS=$(IFS=,; echo "$*")
else
  TODOS=1
fi

SAIDA="$OUT" cargo test --release -q gerar_ -- --ignored --nocapture 2>&1 \
  | tee "$TMP/saida.txt" | grep -E "^(OK|PULADO)" || true
grep -q "test result: ok" "$TMP/saida.txt" || { cat "$TMP/saida.txt"; echo "falhou ao gerar as capturas"; exit 1; }

: > "$TMP/puladas.txt"
grep '^PULADO ' "$TMP/saida.txt" | sed -E 's/^PULADO ([^:]+): (.*)$/\1\t\2/' > "$TMP/puladas.txt" || true

if [ "$TODOS" -eq 1 ]; then
  # apaga capturas que não pertencem mais a nenhum cenário
  python3 -I - "$TMP/cenarios.json" "$OUT" <<'PY'
import json,os,sys
nomes={c["nome"] for c in json.load(open(sys.argv[1]))}
for f in os.listdir(sys.argv[2]):
    if f.endswith(".png") and f[:-4] not in nomes and not f.startswith("interface-"):
        os.remove(os.path.join(sys.argv[2], f)); print("apagada  ", f)
PY
fi
python3 -I scripts/gerar_funcionalidades.py "$TMP/cenarios.json" "$OUT" "$TMP/puladas.txt"
echo "pronto: docs/FUNCIONALIDADES.md"
