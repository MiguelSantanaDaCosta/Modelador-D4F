# 1. Avaliação de arquitetura e situação atual

Data: 2026-12-07 · Versão avaliada: `master` @ `a7a9e65` · Autor da avaliação: revisão técnica assistida

## 1.1 Propósito e objetivo do projeto

**Propósito:** fechar a distância entre o *projeto eletrônico* (Fritzing, Arduino, ESP32, PCBs) e a *peça física impressa* (caixa, tampa, suportes). Quem faz IoT sabe montar o circuito, mas trava na hora de modelar a caixa em CAD mecânico.

**Objetivo:** a partir de um `.fzz` do Fritzing (ou de moldes de placas prontas), gerar a caixa e a tampa em torno dos componentes, com parafusos, encaixes, recortes de conectores e verificação de imprimibilidade, e exportar STL/3MF. Em paralelo, o app virou um **editor 3D leve**: importa STL, OBJ e `.FCStd` (sem FreeCAD instalado) como objetos editáveis e permite furar, combinar e exportar.

**Usuário-alvo:** maker/engenheiro de IoT que imprime em FDM. **Não é** um CAD paramétrico de uso geral.

## 1.2 Números do código

| Camada | Linhas | Papel |
|---|---:|---|
| `core/` | 2.502 | Esboços, sólidos (CSG via Manifold), verificação de impressão, espessura, circuito |
| `scene/` | 7.839 | Moldes, objetos 3D, picking, cortes, acabamentos, **leitor FCStd** (ZIP+XML+BREP+tesselação) |
| `features/` | 7.184 | Gerador de caixa, Fritzing (importação e biblioteca), impressão/exportação |
| `render/` | 1.362 | Rasterizador por software com z-buffer |
| `app/` | 13.514 | Interface egui, estado, interação, layout, testes ponta a ponta |
| **Total** | **~32,4 mil** | 335 testes passando, 25 ignorados (diagnósticos com arquivos reais, PoCs de segurança) |

Dependências diretas: 12 (`eframe`, `glam`, `manifold3d`, `resvg`, `rfd`, `roxmltree`, `serde`, `serde_json`, `spade`, `svgtypes`, `zip`). 467 pacotes no grafo, **todos com licenças permissivas** (MIT/Apache/Zlib/BSD/Unicode). Isso é um ativo comercial.

## 1.3 O que está bom

1. **Camadas de dentro para fora respeitadas no núcleo.** `core/` e `scene/` não usam egui nem `app/` (verificado: as únicas ocorrências de "egui" são comentários). Isso permite testar a geometria sem interface e, no futuro, rodar sem janela.
2. **Regras de negócio concentradas e testáveis.** Folgas, paredes, perfis de impressora/material, verificação de balanços, pontes, detalhes pequenos e interferência têm módulos próprios (`core/printcheck`, `features/printing/profile`, `features/enclosure/*`).
3. **Edição não destrutiva com reprodução da ordem CSG** (`objedit`, `combine`): operações `Add/Join/Cut` guardadas e reaplicadas, preservando a semântica. É o mesmo princípio do histórico de CAD paramétrico, em escala pequena.
4. **Leitor de FreeCAD próprio e verificável.** `scene/fcstd/` (BREP textual → superfícies → Delaunay com restrições) foi validado contra o FreeCAD 1.1.4 e arquivos reais (37/37, 42/42 e 4/4 objetos com malha fechada). Poucos concorrentes pequenos leem `.FCStd` sem o FreeCAD.
5. **Estado agrupado por assunto** (`ObjectsState`, `PrintState`, `ViewState`) com invalidação de cache própria; persistência de projeto separada da malha (`Rc<MeshData>` com `serde(skip)` reanexada).
6. **Cultura de teste forte para o porte:** testes ponta a ponta com projetos Fritzing reais e com interações simuladas, e agora fuzzer de mutação e PoCs de segurança versionados.
7. **Sem rede, sem telemetria, sem `unsafe` próprio.** Reduz muito a superfície de ataque (ver doc 3).

> **Atualização (2026-12-08):** os problemas A2, A3 (parcial), A4, A5, A6, A9 e A11
> foram tratados: dependência circular removida, workspace com 3 crates,
> tarefas em segundo plano, formato versionado com autosave, Manifold
> pré-compilado, `LICENSE`, CI e clippy limpo. Veja `CHANGELOG.md` e `docs/BUILD.md`.
> Seguem abertos A1 (App grande), A7 (desfazer por instantâneo) e A8 (render por
> software).

## 1.4 Problemas estruturais (por impacto)

| # | Problema | Evidência | Impacto |
|---|---|---|---|
| A1 | **`App` é um objeto-deus** | 93 campos `pub(crate)` em `App`; `app/` tem 13,5 mil linhas | Cada recurso novo toca o `App`; difícil testar partes isoladas e raciocinar sobre invariantes |
| A2 | **`features/*/ui.rs` depende de `app/`** | `printing/ui.rs`, `enclosure/ui.rs`, `fritzing/ui.rs` importam `crate::app` | Dependência cíclica de fato: `app` → `features` → `app`. Impede extrair `features` como crate |
| A3 | **Aliases em `main.rs`** (`pub(crate) use core::{…}`, `scene::{…}`) | `crate::fcstd`, `crate::mold`, `crate::solid` apontam para submódulos diferentes | Esconde a hierarquia real; imports "mágicos" dificultam navegação por novatos |
| A4 | **Sem workspace Cargo** | Um único crate binário | Compilação inteira a cada mudança; impossível reutilizar `fcstd` ou o gerador de caixa em CLI/biblioteca; testes de integração limitados |
| A5 | **Importação e geração rodam na thread da UI** | `import_fcstd`, `load_project`, regeneração de caixa são síncronos | Arquivo grande congela a janela; sem cancelamento nem barra de progresso; um pânico derruba o app e perde o trabalho |
| A6 | **Sem autosave e sem versão no formato de projeto** | `Project` usa `serde(default)` mas não tem `schema_version` | Qualquer mudança incompatível quebra projetos antigos; crash = perda de trabalho |
| A7 | **Desfazer por instantâneo do projeto inteiro** | `push_undo` serializa o projeto | Custo cresce com a cena; histórico não nomeia ações nem mescla arrastos |
| A8 | **Renderizador por software** | `render/mod.rs` z-buffer na CPU | Bom para ~100 mil triângulos; montagens grandes (80 mil triângulos já custam ~20 ms/quadro) não escalam; sem sombras/materiais reais |
| A9 | **Build depende de CMake + C++ e `git clone`** | `manifold-csg-sys` clona o Manifold na compilação | Barreira para contribuidores, builds não herméticos, risco de cadeia de suprimentos (doc 3) |
| A10 | **Arquivos grandes** | `e2e_tests.rs` 3,7 mil linhas; `fritzing/mod.rs` 1,6 mil; `tessellate.rs` 1,4 mil | Coesão baixa; revisão e merge mais difíceis |
| A11 | **Sem CI, sem LICENSE, sem CHANGELOG** | Árvore do repositório | Bloqueia colaboração externa e venda (licenciamento indefinido) |
| A12 | **Interface só em português, texto espalhado no código** | strings literais em `ui.rs` | i18n exigirá varredura completa; limita mercado fora do Brasil |

## 1.5 Padrões de projeto: o que existe e o que falta

| Padrão | Situação | Onde aplicar |
|---|---|---|
| **Memento** (instantâneos de undo) | Presente, ingênuo | Trocar por **Command** com `do/undo` e fusão de arrastos |
| **Strategy** (perfil de impressora/material, perfil de conector) | Presente em dados (`Profile`, `ports::profile`) | Manter; documentar como ponto de extensão |
| **Replay/Event sourcing leve** (operações CSG reaplicadas) | Presente em `objedit` | Estender aos recursos da caixa para histórico paramétrico real |
| **State** (ferramentas `Tool`, abas `Tab`, `EscAction`) | Presente como enums + `match` espalhados | Transformar em objetos `ToolHandler` com `on_click/on_drag/hint`; remove `match Tool` de vários arquivos |
| **Facade** (`fcstd::read_file`) | Presente | Modelo para os demais importadores |
| **Registry/Plugin** (importadores e exportadores) | **Ausente** | `trait Importer { fn extensions(); fn import(&[u8]) }` e registro; STL, OBJ, FCStd, FZZ, 3MF, STEP entram como plugins |
| **Observer/Event bus** | Ausente (o estado é mutado direto) | Mensagens (`enum Msg`) tratadas em um `update()` central; facilita testes e automação |
| **Worker/Actor** com cancelamento | Parcial (`thread::spawn` em 3 pontos) | Fila de trabalhos com `JobId`, progresso e cancelamento para importação/geração/verificação |
| **Anti-corruption layer** | Parcial (conversão Z-up→Y-up em `fc_to_model`) | Centralizar sistemas de coordenadas e unidades num tipo (`Mm`, `Frame`) |

## 1.6 Proposta de arquitetura-alvo

```
modelador3d/            (workspace)
├─ crates/
│  ├─ m3d-geom      core + solid + printcheck + thickness   (sem egui, sem IO)
│  ├─ m3d-formats   fcstd, stl, obj, 3mf, fritzing (parsers) + safeio + limites
│  ├─ m3d-scene     objetos, picking, cortes, acabamentos, objedit
│  ├─ m3d-enclosure gerador de caixa/tampa/mecânica (regras de negócio)
│  ├─ m3d-render    rasterizador atual + backend wgpu opcional
│  ├─ m3d-app       estado, mensagens, comandos, jobs
│  └─ m3d-ui        egui (única camada que conhece a janela)
└─ bin/
   ├─ modelador3d   GUI
   └─ m3d           CLI sem janela (gerar caixa, converter, verificar)
```

Benefícios: compilação incremental, testes por crate, **fuzzing por crate** (`cargo fuzz` em `m3d-formats`), reuso do motor em CLI/CI/serviço web, e fronteiras impostas pelo compilador (resolve A2 e A3).

### Sequência segura de migração (sem parar de entregar)
1. Criar o workspace e mover `core`/`scene` primeiro (já não dependem de `app`).
2. Extrair `m3d-formats` (junto de `safeio`, que já isola leitura de arquivos).
3. Quebrar `App` em sub-estados com mensagens (começando por `ObjectsState`, que já existe).
4. Introduzir a fila de jobs e mover importação/geração para ela.
5. Versionar o formato de projeto (`schema_version` + migrações) **antes** de qualquer venda.

## 1.7 Qualidade e manutenibilidade — metas mensuráveis

- Nenhum arquivo `.rs` de produção acima de ~800 linhas; nenhum `App` com mais de ~30 campos diretos.
- `cargo clippy -D warnings`, `cargo fmt --check`, `cargo test`, `cargo audit`, `cargo deny` em CI (GitHub Actions) em Linux/Windows/macOS.
- Tempo de importação de FCStd e geração de caixa medido em CI (regressão de desempenho).
- Cobertura dos parsers por fuzz contínuo (30 mil entradas já rodaram sem pânicos após as correções; ver doc 3).
- `unwrap/expect` fora de testes auditados (há centenas de ocorrências no repositório, boa parte em módulos de teste inline; a contagem precisa separar produção de teste).

## 1.8 Viabilidade para implementações futuras

| Evolução | Viabilidade com a arquitetura atual | Pré-requisito |
|---|---|---|
| Importar KiCad (`.kicad_pcb`) | Alta | Importador novo; o contorno real da PCB resolve a limitação "só retângulo" |
| STEP/IGES | Média | Parser BREP próprio já existe para OCC textual; STEP precisa de leitor novo ou crate externa |
| Parametrização real (cotas editáveis que regeneram) | Média | Histórico de operações generalizado (hoje só `objedit`) |
| Renderização GPU | Média | Isolar `render/` atrás de `trait Renderer` (já é uma camada própria) |
| Versão web (WASM) | Média | Manifold compila para WASM; `rfd`/threads precisam de adaptação |
| Plugins de terceiros | Baixa hoje | Registry de importadores + API estável + sandbox (WASM) |
| Colaboração em nuvem | Baixa | Formato versionado, IDs estáveis, serviço de armazenamento |
| CLI/Automação | **Alta** | Separar `m3d-app` da UI; o núcleo já roda sem janela |

## 1.9 Riscos de negócio relacionados à arquitetura

1. **Licença indefinida** (sem `LICENSE`): ninguém pode legalmente usar, contribuir ou comprar. Definir antes de qualquer divulgação.
2. **Dados da biblioteca Fritzing:** as peças (`fritzing-parts`) têm licença própria (a documentação do Fritzing indica Creative Commons para as peças/gráficos e GPL para o app). O app **lê** a biblioteca do usuário e não a redistribui; manter assim, ou obter parecer antes de empacotar a biblioteca.
3. **Dependência de C++ (Manifold):** única parte não-Rust e a mais sensível a segurança de memória e à manutenção do build.
4. **Marca "Fritzing/FreeCAD":** usar os nomes apenas descritivamente ("lê arquivos FCStd").
