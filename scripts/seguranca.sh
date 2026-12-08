#!/usr/bin/env bash
# Roda as provas de conceito e o fuzzer de segurança (src/seguranca_tests.rs).
# Cada teste roda em processo próprio, com limite de memória e de tempo, porque
# alguns existem justamente para provar que o processo morre ou trava.
set -u
cd "$(dirname "$0")/.."
cargo test --release --no-run 2>/dev/null
BIN=$(cargo test --release --no-run 2>&1 | grep -o 'target/release/build[^ )]*modelador3d-[0-9a-f]*' | head -1)
[ -x "$BIN" ] || { echo "binário de teste não encontrado"; exit 1; }
LIMITE_KB=${LIMITE_KB:-6000000}
rodar() { # nome [VAR=valor...]
  local nome=$1; shift
  echo "=== $nome $*"
  ( ulimit -v "$LIMITE_KB"; env "$@" timeout 120 "$BIN" --ignored --exact "seguranca_tests::$nome" --nocapture 2>&1 \
      | grep -Ev '^$|^running|^test result' | cut -c1-300 | head -6
    echo "saída=${PIPESTATUS[0]} (0 ok, 134 abortou, 124 travou)" )
}
for t in poc_xml_entidades_em_cascata poc_xml_aninhamento_profundo poc_svg_use_exponencial \
         poc_obj_nan_inf poc_stl_binario_contagem_falsa; do rodar "$t" X=1; done
rodar poc_zip_bomb_fcstd GB=1
rodar poc_projeto_aponta_para_dev_zero ALVO=/dev/zero
for seed in 1 2 3; do rodar fuzz_brep_mutacao SEED=$((seed*7919+13)) ITER=5000; done
for seed in 1 2 3; do rodar fuzz_longo_de_stl_obj_e_json SEED=$((seed*104729)) ITER=${ITER_ENTRADAS:-20000}; done
