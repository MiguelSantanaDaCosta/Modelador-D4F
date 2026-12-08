#!/usr/bin/env bash
# Roda o fuzzer da fronteira com o Manifold sob AddressSanitizer, compilando
# também o C++ com ASan (senão só o lado Rust seria vigiado). Usa nightly e uma
# pasta de build própria (demora: recompila o Manifold).
#   scripts/asan-manifold.sh            # 3 sementes x 2000 malhas
#   ITER=20000 scripts/asan-manifold.sh
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=${ASAN_TARGET_DIR:-target/asan}
TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
export CARGO_TARGET_DIR=$TARGET
export RUSTFLAGS="-Zsanitizer=address"
export CFLAGS="-fsanitize=address -fno-omit-frame-pointer -g"
export CXXFLAGS="-fsanitize=address -fno-omit-frame-pointer -g"
export ASAN_OPTIONS="detect_leaks=0:detect_odr_violation=0:abort_on_error=1"
cargo +nightly test -p m3d-core --release --target "$TRIPLE" --no-run 2>&1 | tail -2
# o binário de teste fica em deps/ ou em build/m3d-core/*/out/, conforme o ambiente
BIN=$(find "$TARGET/$TRIPLE/release" -type f -name 'm3d_core-*' -perm -u+x ! -name '*.d' -printf '%T@ %p\n' | sort -rn | head -1 | cut -d' ' -f2)
[ -x "$BIN" ] || { echo "binário de teste não encontrado"; exit 1; }
for seed in 1 2 3; do
  SEED=$((seed*7919+13)) ITER=${ITER:-2000} "$BIN" --ignored --exact \
    meshguard::fuzz::fuzz_manifold_malhas_hostis --nocapture 2>&1 | grep -E "fuzz Manifold|ERROR: AddressSanitizer|SUMMARY" || { echo "FALHA na semente $seed"; exit 1; }
done
