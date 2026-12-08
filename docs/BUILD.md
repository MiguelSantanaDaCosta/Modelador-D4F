# Como compilar

## Caminho rápido (sem CMake, sem compilador C++, sem `git clone`)
O Manifold (motor de CSG, C++) é a única parte que não é Rust. Para quem só quer
compilar o aplicativo, use as bibliotecas dele já prontas:

```sh
# 1. baixe prebuilt-manifold-<triple>.tar.gz da release e extraia na raiz do projeto
#    (cria prebuilt/manifold/<triple>/), ou gere você mesmo (caminho completo abaixo)
# 2. compile
scripts/build-prebuilt.sh
```

O script confere os checksums (`SHA256SUMS`) e a versão (`MANIFOLD_SHA` contra
`manifold.pin`) antes de compilar e define `MANIFOLD_CSG_LIB_DIR` /
`MANIFOLD_CSG_LIB_KIND=static`, que fazem o `manifold-csg-sys` pular o `git clone`
e o CMake. Comprovado em Linux com `cmake` e `git` substituídos por programas que
falham: o build termina normalmente.

## Caminho completo (gera as bibliotecas)
Requisitos: Rust estável, CMake, compilador C++17 (g++/clang/MSVC) e `git`.

```sh
cargo build --release          # baixa o Manifold v3.5.5 e compila
scripts/manifold-prebuilt.sh   # empacota as bibliotecas em prebuilt/manifold/<triple>/
```

`scripts/manifold-prebuilt.sh` também **verifica a cadeia de suprimentos**: o código
que o build baixou precisa ter exatamente o commit fixado em `manifold.pin`. Se a tag
`v3.5.5` for movida no repositório upstream, o script falha em vez de empacotar código
diferente do auditado.

## Atualizar o Manifold
1. Atualize a dependência `manifold3d` (e o `Cargo.lock`).
2. Rode `scripts/manifold-prebuilt.sh`; ele mostrará o novo SHA.
3. Confira o diff upstream, atualize `manifold.pin` e republique as bibliotecas.

## CI
O job `manifold-prebuilt` (`.github/workflows/ci.yml`) gera e publica as bibliotecas
como artefato por sistema operacional; os demais jobs podem usá-las para compilar
sem CMake. Linux é o caminho validado; Windows e macOS estão marcados como
experimentais até serem testados.
