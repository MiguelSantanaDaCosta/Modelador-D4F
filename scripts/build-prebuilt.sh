#!/usr/bin/env bash
# Compila o projeto usando as bibliotecas do Manifold já prontas (sem CMake e sem
# git clone). Gere-as com scripts/manifold-prebuilt.sh ou baixe-as da release.
#
# Uso:  scripts/build-prebuilt.sh [pasta-das-bibliotecas] [args do cargo...]
set -euo pipefail
cd "$(dirname "$0")/.."
TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
LIB=${1:-prebuilt/manifold/$TRIPLE}
shift || true
[ -d "$LIB" ] || { echo "pasta $LIB não existe; veja docs/BUILD.md"; exit 1; }
(cd "$LIB" && sha256sum -c SHA256SUMS >/dev/null) || { echo "ERRO: checksum das bibliotecas não confere"; exit 1; }
[ "$(cat "$LIB/MANIFOLD_SHA")" = "$(awk '{print $1}' manifold.pin)" ] || { echo "ERRO: biblioteca de outra versão do Manifold"; exit 1; }
export MANIFOLD_CSG_LIB_DIR=$(cd "$LIB" && pwd)
export MANIFOLD_CSG_LIB_KIND=static
exec cargo build --release "$@"
