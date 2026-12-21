# Componentes de terceiros

O Modelador 3D é licenciado sob MIT ou Apache-2.0 (ver [LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE) e [NOTICE](NOTICE)). Este arquivo lista os
componentes distribuídos junto com o programa e as respectivas licenças.

## Dependências diretas

| Componente | Licença | Uso |
|---|---|---|
| eframe / egui / epaint | MIT OR Apache-2.0 | janela e interface |
| glam | MIT OR Apache-2.0 | vetores e matrizes |
| manifold3d | Apache-2.0 OR MIT | geometria CSG (código nativo Manifold) |
| resvg | Apache-2.0 OR MIT | rasterização de SVG |
| rfd | MIT | diálogos de arquivo do sistema |
| roxmltree | MIT OR Apache-2.0 | leitura de XML (FCStd, Fritzing) |
| serde / serde_json | MIT OR Apache-2.0 | persistência e JSON |
| sha2 | MIT OR Apache-2.0 | resumos de autosave |
| spade | MIT OR Apache-2.0 | triangulação |
| svgtypes | Apache-2.0 OR MIT | leitura de SVG |
| zip | MIT | pacotes `.fzpz`, `.FCStd` e `.3mf` |

As dependências de desenvolvimento (testes e capturas: `egui_kittest`) não são
redistribuídas em binários.

O grafo completo de dependências (diretas e transitivas, 480 pacotes no
`Cargo.lock`) usa apenas licenças permissivas: MIT, Apache-2.0, Apache-2.0 com
exceção LLVM, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unlicense,
CC0-1.0, MPL-2.0, BSL-1.0, OFL-1.1 e Ubuntu-font-1.0. Essa lista é verificada
por `deny.toml` no CI (`cargo deny check licenses`).

## Fontes embutidas pelo egui

O egui embute quatro famílias de fontes no binário:

| Fonte | Licença | Autoria |
|---|---|---|
| Ubuntu-Light | Ubuntu Font Licence 1.0 | Canonical Ltd. |
| Hack | MIT | Source Foundry Authors |
| NotoEmoji | SIL Open Font License 1.1 | Google LLC |
| emoji-icon-font (e o subconjunto `egui-icons`) | MIT | John Slegers |

Os textos completos das licenças estão no crate `epaint_default_fonts` 0.37.0
(`fonts/Hack-Regular.txt`, `fonts/OFL.txt`, `fonts/UFL.txt` e
`fonts/emoji-icon-font-mit-license.txt`).

## Dados de terceiros não redistribuídos

A biblioteca de peças do Fritzing não acompanha o programa: o aplicativo lê a
instalação local do usuário. A redistribuição dessas peças tem licença própria
e exigiria uma análise separada.
