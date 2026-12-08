# Estado atual do projeto (resumo para retomar o trabalho)

Atualizado em 2026-12-08, ao fim da sessão `27d8ef5b`. Detalhes e histórico: [`../INDEX.md`](../INDEX.md).

## O que é
CAD leve em Rust/egui (Linux): gerador de caixas a partir de projetos Fritzing (`.fzz`) e editor 3D com leitura direta de `.FCStd` (sem FreeCAD). Interface, mensagens e commits em **português**.

## Arquitetura
- Workspace: `m3d-core` (sólido, esboço, jobs, `meshguard`) → `m3d-scene` (FCStd, objetos, combinação) → `m3d-features` (caixa, impressão, Fritzing) → app (`src/app`, `src/render`).
- `core/` e `scene/` não conhecem egui. 3D = interseção das extrusões das vistas + junções/cortes (Manifold, C++).
- Render por CPU (`CpuRaster`) atrás do trait `Renderer`; GPU só acima de ~200 mil triângulos (`docs/05-renderizacao.md`).
- Tarefas lentas (importar, verificar, exportar) rodam em segundo plano com Cancelar e prazo de 90 s.

## Regras de trabalho
- **Capturas de tela nunca abrem janela nem usam teclado/mouse do usuário:** `scripts/capturas.sh` desenha a interface fora da tela (egui_kittest + wgpu). Não rode o programa com `MODELADOR_CAPTURA` para documentar.
- **Documentação viva:** toda funcionalidade visível tem um cenário (`src/app/cenarios.rs`), uma captura em `docs/capturas/` e uma seção em `docs/FUNCIONALIDADES.md`. Ao mudar/corrigir/acrescentar uma funcionalidade: atualizar o cenário e rodar `scripts/capturas.sh` (apaga as capturas antigas e reescreve o documento). As capturas de `docs/sessoes/capturas/` são só histórico.
- Pacotes pequenos, com teste e um commit por pacote; validar com `cargo fmt --all --check`, `cargo clippy --release --workspace --all-targets -- -D warnings` e `cargo test --release --workspace`.
- Não adicionar dependências sem justificativa; preservar a ordem CSG de Base/Une/Corta.
- Foco só em Linux, mas com caminhos e plataforma isolados para portar depois.
- Segurança: toda malha vira Manifold por `meshguard`; `manifold.pin` fixa o commit do Manifold.

## Feito nesta fase (interface e CAD)
- Barra de comandos recolhida por padrão; clicar de novo na aba ativa recolhe; abas na ordem do fluxo (Componentes, Caixa, Esboço, Recursos, Avaliar, Imprimir).
- Painel lateral estreito e redimensionável (o conteúdo não o empurra mais); vistas em mosaico (divisórias alinhadas andam juntas, cruzamento move as duas direções, botão direito volta ao padrão).
- Estilo AutoCAD: dois cliques para desenhar, snaps de objeto com marcadores, linha de comando (REC, C, L, SL, POL, XL, ZE, ZW, U, DEL, OS, ISO…), medidas digitadas (`40,20`, `10<45`, `D 12`, `#x,y`), polilinha com ângulos e travamento em 90° (Shift = ortogonal).
- 3D só nasce quando as vistas desenhadas definem os três eixos; polilinhas nascem ocas (parede ajustável); camadas (ocultar/travar/ativa) valem para todas as vistas; 10 perspectivas prontas da vista 3D.
- Clicar de novo no que está ativo desliga/tira a seleção (ferramentas, abas, formas, objetos, listas).
- `--help`/`--version` na linha de comando e tabela de comandos na ajuda (F1).

## Pendências e riscos conhecidos
- Seleção múltipla não existe (selecionar uma camada = torná-la ativa).
- Alguns widgets pedem ~265–279 px no painel lateral (aparece rolagem horizontal pequena).
- Aba inicial ainda é Esboço, não Componentes (o fluxo começa por Componentes) — decisão pendente.
- Perspectivas e camadas não têm captura de tela de verificação visual.
- Manifold: sem fuzz além de esferas mutadas; `cargo build` comum ainda clona por tag (o teste do pin detecta, não impede).
- Windows/macOS não validados; `.fzz` importa de forma síncrona.
- Travamentos do `modelador3d` registrados em `/var/lib/systemd/coredump/` (2026-12-08), não analisados.
- Próximas ideias: mover/copiar/espelhar/deslocar com ponto base, aparar/estender, filete/chanfro, fuzz de STL/OBJ/JSON, S-14/S-15 da auditoria, release com binários.
