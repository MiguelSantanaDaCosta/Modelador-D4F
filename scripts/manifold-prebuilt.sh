#!/usr/bin/env bash
# Empacota as bibliotecas do Manifold já compiladas (estáticas) para que outras
# máquinas compilem o projeto SEM CMake, SEM compilador C++ e SEM `git clone`.
#
# Uso:  scripts/manifold-prebuilt.sh [pasta-de-destino]
# Padrão: prebuilt/manifold/<triple do host>
#
# Também confere que o código-fonte que o build baixou é exatamente o commit
# fixado em `manifold.pin`: se alguém mover a tag upstream, o script falha.
set -euo pipefail
cd "$(dirname "$0")/.."

PIN=$(awk '{print $1}' manifold.pin)
TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
DEST=${1:-prebuilt/manifold/$TRIPLE}

# o build normal baixa e compila o Manifold (precisa de cmake e g++/clang/MSVC)
cargo build --release

OUT=""
for d in target/release/build/manifold-csg-sys/*/out; do
  [ -d "$d/manifold-src" ] && OUT=$d && break
done
[ -n "$OUT" ] || { echo "não achei o código do Manifold em target/release/build"; exit 1; }

SHA=$(git -C "$OUT/manifold-src" rev-parse HEAD)
if [ "$SHA" != "$PIN" ]; then
  echo "ERRO: o Manifold baixado é $SHA, mas manifold.pin fixa $PIN." >&2
  echo "A tag upstream mudou ou o pin está velho. Investigue antes de continuar." >&2
  exit 1
fi

mkdir -p "$DEST"
rm -f "$DEST"/*.a "$DEST"/*.lib "$DEST"/SHA256SUMS
copiar() { # nome-unix nome-windows
  local f
  f=$(find "$OUT" \( -name "$1" -o -name "$2" \) -type f | head -1)
  [ -n "$f" ] || { echo "biblioteca $1 não encontrada"; exit 1; }
  cp "$f" "$DEST/"
}
copiar libmanifold.a manifold.lib
copiar libmanifoldc.a manifoldc.lib
copiar libClipper2.a Clipper2.lib
copiar libtbb.a tbb12_static.lib
(cd "$DEST" && echo "$SHA" > MANIFOLD_SHA && sha256sum *.a *.lib MANIFOLD_SHA 2>/dev/null > SHA256SUMS)
echo "Pronto: $DEST (Manifold $SHA)"
