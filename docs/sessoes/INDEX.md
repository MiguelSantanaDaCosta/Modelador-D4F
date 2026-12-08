# Sessões do projeto — índice central

Esta pasta reúne, num lugar só, o contexto de todas as sessões de trabalho do **Modelador 3D**: capturas de tela, planos, histórico e a linha do tempo dos commits. Quem chegar de fora (ou uma sessão nova) deve começar por aqui.

## Como a pasta está organizada

| Pasta | O que tem | No git? |
|---|---|---|
| `capturas/` | 56 capturas **históricas** numeradas em ordem cronológica (nome: `NNN_sessão_tema`), com origem e commit na tabela abaixo | sim |
| `contexto/` | `PLANO.md` (plano original) e `estado-atual.md` (resumo do estado, decisões e pendências) | sim |
| `historico/` | cópia bruta das conversas (`.jsonl`) das sessões relacionadas | **não** (ignorada; pode ter dados pessoais) |

Documentação técnica que continua em `docs/` (referenciada por README, CI e testes):

- [`01-arquitetura-e-situacao-atual.md`](../01-arquitetura-e-situacao-atual.md) — arquitetura e situação atual
- [`02-requisitos-e-comparativo.md`](../02-requisitos-e-comparativo.md) — requisitos e comparativo com outros CADs
- [`03-seguranca.md`](../03-seguranca.md) — auditoria de segurança (achados S-01…S-15 e mitigações)
- [`03-seguranca-audit.txt`](../03-seguranca-audit.txt) — saída bruta da auditoria de dependências
- [`04-mercado-e-comercializacao.md`](../04-mercado-e-comercializacao.md) — mercado e comercialização
- [`05-renderizacao.md`](../05-renderizacao.md) — decisão de renderização (CPU × GPU)
- [`BUILD.md`](../BUILD.md) — como compilar, inclusive com o Manifold pré-compilado

Na raiz do repositório: `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE-*`, `manifold.pin`. Os arquivos `peca.stl` e `projeto.modelador.json` da raiz são saídas de teste geradas pelo programa (o app grava no diretório atual).

## Sessões

| Sessão (id) | Período | Assunto | Histórico bruto |
|---|---|---|---|
| `47ef7f20` | 2026-12-07 23:25 | Origem: aprender Rust (rustlings); só menciona o projeto | `historico/47ef7f20-a0f1-4fa4-bbc2-dc6690fa59bf.jsonl` |
| `04f7b01b` | 2026-11-30 19:02 – 19:49 | Criação do software: editor 3D local, vistas 2D, caixa a partir do Fritzing | `historico/04f7b01b-b5dc-4c47-994e-20c59edb86db.jsonl` |
| `fdba0abb` | 2026-12-01 04:10 – 12-02 16:10 | Evolução: caixa, tampa, dobradiça, orelhas, texto gravado, ajuda, faixa de fluxo, verificação de impressão | `historico/fdba0abb-5c4e-4043-976c-d241418fa442.jsonl` |
| `99d8681a` | 2026-12-02 16:10 – 18:26 | Objetos 3D importados (STL/OBJ/FCStd): painel, posição, escala, furos, combinação com a caixa | `historico/99d8681a-4c43-4b5b-8c96-918ce58092eb.jsonl` |
| `2f5552ef` | 2026-12-08 00:00 – 00:02 | Cópia de histórico (checkpoint) que antecede a sessão 0bcd395d | `historico/2f5552ef-18c6-4d1b-843f-31cdd2eb9ed6.jsonl` |
| `0bcd395d` | 2026-12-08 00:14 – 16:47 | Auditoria e endurecimento: docs 01–05, segurança, workspace de crates, Manifold (pin, meshguard, ASan), tarefas em segundo plano | `historico/0bcd395d-70d1-4327-baec-91e5e69f2b63.jsonl` |
| `27d8ef5b` | 2026-12-08 19:18 – (em andamento) | Interface e CAD: barra recolhida, painel, mosaico, estilo AutoCAD, camadas, polilinha oca, perspectivas, clicar de novo desliga, abas no fluxo | `historico/27d8ef5b-de25-4458-b9b1-a9fd09c16c5c.jsonl` |

Notas: `2f5552ef` é uma cópia de histórico que antecede a `0bcd395d`; a `27d8ef5b` ainda estava aberta quando esta cópia foi feita (copie de novo ao fim). Existe também a sessão `727e02c9` em `~/.claude/projects/-home-santana/` com 10 imagens, mas ela não cita o projeto e ficou de fora.

## Linha do tempo (commits)

### 2026-11-30 — 10 commits

- `4918f94` feat(fritzing): conclui fluxo de peças, prévias e drop
- `c57cf32` refactor(app): move estado, ações, vistas, painéis e fritzing para app/
- `878775a` refactor(enclosure): move gerador e aba da caixa para features/enclosure
- `124c21b` refactor(fritzing): move biblioteca e importação para features/fritzing
- `a89bb1b` refactor(scene): move moldes e picking para scene/
- `cba08d7` refactor(core): move sketch, solid e circuit para core/
- `b7910d7` refactor(render): move rasterizador e vista 3D para render/
- `2601057` refactor(fritzing): move interface de peças para features/fritzing
- `e07c934` refactor(app): move interação 2D/3D para app/interaction
- `19700a2` docs: registra a nova estrutura em app, features, scene, core e render

### 2026-12-01 — 34 commits

- `34f5a7a` fix(fritzing): torna adição de peças e reindexação consistentes
- `25a28f7` feat(caixa): adiciona perfis de saída e paleta arrastável
- `81e8e06` feat(vistas): projeta formas entre vistas com snap e destaque
- `4214b5b` feat(desenho): adiciona slot, polígono regular e linhas-guia
- `002c1db` perf(painel): serializa o projeto só quando há entrada de edição
- `3186801` feat(vistas): foco em uma vista, troca de ordem e divisórias arrastáveis
- `87dd5ef` feat(3d): corta furos e saídas clicando na face do sólido
- `b23b090` feat(caixa): marca portas, telas e parafusos dos componentes na caixa
- `2da52c6` feat(acabamentos): adiciona texto, ventilação e textura aplicados na face
- `3b9248d` feat(vistas): painéis acopláveis com encaixe nas bordas, ocultar e presets
- `bf5971b` feat(caixa): arredonda ou chanfra as arestas da caixa e da tampa
- `3719111` feat(3d): cor e texturas procedurais do sólido na vista 3D
- `f3c2758` feat(impressao): analisa a espessura mínima de parede e marca no 3D
- `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corrige encaixe de vistas
- `4730a57` fix(render): oclusão ambiente para detalhes pequenos e vinco falso em lascas
- `ed697d5` perf(render): preenchimento por linhas e resolução simples durante a órbita
- `142d48f` chore(render): restringe o atalho render() aos testes
- `4bf69c5` feat(ui): barra de comandos em abas com ícones e barra de status
- `f0304f3` feat(ui): árvore de recursos, propriedades e nomes do CAD
- `0f71e7f` feat(ui): painel de formas estilo Tinkercad e caixa de dimensões
- `5f931aa` docs(plano): descarta o tema de cores do CAD
- `ea7a8f9` feat(ui): ajuda rápida com atalhos, mouse e roteiro de uso (F1)
- `45f5527` feat(caixa): parafusos livres da tampa
- `fb86c54` feat(caixa): orelhas de fixação com furo
- `7d77a31` feat(caixa): reforços triangulares nos cantos internos
- `f756243` feat(caixa): dobradiça de pino na parede de trás
- `bcd95de` fix(caixa): suportes e parafusos não invadem outros componentes; painel de formas sem repetições
- `3a34aa2` perf(ui): não regera a caixa durante o arrasto e usa 3D simples em qualquer arrasto
- `68bfd4f` feat(caixa): bordas bem mais redondas com estilos prontos
- `0f4ca33` feat(caixa): moldar a caixa só em volta dos componentes escolhidos
- `b14dd60` docs(plano): revisão de usabilidade e pacotes U1 a U5
- `5d32028` feat(ui): painel limpo e vistas legíveis (U1 e U5)
- `6b0ed08` feat(ui): fluxo guiado em etapas e retorno das ferramentas (U2 e U3); fixa o ambiente do cargo
- `256e9d7` feat(ui): edição direta com alças, menu de contexto, Ctrl+D, setas e duplo clique (U4)

### 2026-12-02 — 24 commits

- `c55c7e1` feat(impressao): verificações de impressão, orientação sugerida e cor no 3MF
- `9b7634f` docs(plano): objetos 3D importados em quatro pacotes
- `13ec0d4` feat(objetos): importar STL/OBJ, selecionar em grupo e transformar
- `0d5a350` chore(objetos): is_model_file só nos testes
- `aaa295e` feat(objetos): furos, saídas de portas e corte por plano nos objetos
- `ab1257e` feat(objetos): combinar a caixa com objetos (cortar, fundir ou manter)
- `45a5eb5` feat(objetos): exportar e verificar a combinação caixa + objetos
- `32faec2` chore: funções usadas só nos testes
- `a7065ec` perf(objetos): prévia simplificada ao arrastar objetos e a caixa
- `8c6a3d1` refactor(app): dividir objects_ui, interaction e panels por assunto
- `48d2e7a` refactor(app): agrupar o estado dos objetos em ObjectsState
- `ef82f5d` refactor(app): agrupar o estado de impressão em PrintState
- `4415a98` refactor(app): agrupar a vista 3D em ViewState
- `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulos
- `bd2cf0c` feat(ui): painel de objetos em seções recolhíveis e símbolos legíveis
- `d9f9e06` feat(ui): ícones nas ações de objetos e pré-visualização exata do furo
- `d72a5bc` fix(ui): ícone de cubo no botão Objetos 3D
- `4f3ae1f` feat(arquivos): seletor de arquivos do sistema nas importações
- `df1b3aa` feat(fcstd): leitor do contêiner, do documento e do BREP do OpenCASCADE
- `96b6ae7` feat(fcstd): avaliação de curvas e superfícies do BREP
- `8dc2aba` feat(fcstd): malha a partir do BREP, validada contra o FreeCAD
- `ef33d7e` feat(fcstd): importar arquivos FreeCAD como objetos 3D
- `f4977c7` feat(fcstd): importar montagens e abrir arquivos pela linha de comando
- `2a3fe53` fix(fcstd): soldar vértices quase coincidentes e fechar as pernas da montagem

### 2026-12-04 — 2 commits

- `074d5c0` feat(app): enquadrar a seleção e listar as malhas abertas
- `7ec083f` fix(fcstd): fechar as malhas com triângulos de área zero

### 2026-12-07 — 6 commits

- `f9f87d5` fix(app): manter as quatro vistas dentro de janelas estreitas
- `49782b0` feat(fcstd): importar arrays e subelementos de link
- `f5d0928` feat(app): barra de comandos retrátil para dar mais espaço à malha
- `a7a9e65` fix(seguranca): endurecer os leitores de arquivo contra entradas forjadas
- `2e641b8` docs: avaliação de arquitetura, requisitos, segurança e mercado; atualiza serde_json (RUSTSEC-2026-0650)
- `018c59a` feat(app): importação de FCStd em segundo plano, cancelável e à prova de pânico

### 2026-12-08 — 30 commits

- `e4f454d` chore: licença MIT/Apache-2.0, SECURITY, CHANGELOG, CI e clippy sem avisos
- `43ea8c9` feat(projeto): formato versionado com migrações, gravação atômica e autosave com recuperação
- `776d6b7` ci: deny.toml aceita a licença das fontes embutidas do egui
- `5c78171` feat(tarefas): executor em segundo plano; verificação, exportação e abertura de projeto fora da interface
- `2226109` build: bibliotecas do Manifold pré-compiladas (sem CMake nem git clone) e pin verificado
- `6d629c8` refactor: circuit vai para scene e printcheck para features/printing (core fica puro)
- `a8c99ec` refactor: interfaces das features vão para app/feature_ui; features/ fica sem egui nem App
- `e5dd912` test: remove auxiliar sem uso
- `ca3de30` refactor: workspace Cargo com m3d-core, m3d-scene e m3d-features
- `c46fe67` refactor(app): agrupa 30 campos do App em FritzingUi, CopyMirror e Chrome
- `6a7771d` feat(historico): desfazer com ações nomeadas, fusão de micro-edições e dicas na barra
- `1ee7612` feat(render): trait Renderer/Frame com backend CPU e medição para decidir a GPU
- `1532c78` feat(seguranca): portão meshguard para o Manifold, fuzz com ASan, pin verificado e prazo automático nas tarefas
- `44eecb2` feat(ui): barra de comandos começa recolhida
- `af8017c` feat(ui): painel lateral mais estreito e redimensionável
- `9c7bd72` feat(ui): divisórias das vistas no estilo mosaico
- `86d1408` feat(desenho): criar formas com dois cliques, como no AutoCAD
- `c511295` feat(desenho): snap de objeto com tipos e marcadores do AutoCAD
- `afb7cef` feat(desenho): linha de comando e medidas digitadas, estilo AutoCAD
- `f2fbdd6` feat(vistas): zoom janela (ZW), duplo clique do meio enquadra e cursor de pan
- `6b4fdf7` feat(ajuda): --help/--version na linha de comando e tabela de comandos na ajuda
- `8b5bfbf` feat(ui): botão direito nas divisórias das vistas volta ao padrão
- `63150dc` feat(desenho): polilinha mostra ângulos e puxa o ponto para 90°
- `989e6ca` feat(3d): só gera o sólido quando as vistas desenhadas bastam
- `ffc72f7` feat(esboço): polilinhas nascem ocas, com espessura de parede ajustável
- `7c28469` feat(camadas): camadas que valem para todas as vistas, com ocultar e travar
- `87d034b` feat(3d): perspectivas prontas para a vista 3D (uma por vez)
- `bd58d11` fix(ui): painel lateral não cresce com o conteúdo; clicar na aba ativa recolhe a barra
- `7b4b0f9` feat(ui): clicar de novo no que está ativo desliga ou tira a seleção
- `5085889` fix(ui): abas da barra de comandos na ordem do fluxo

## Capturas históricas (origem e commit representado)

Cada captura mostra o programa **como estava no último commit anterior ao momento em que ela foi tirada** (coluna "Último commit"); é uma aproximação, pois a captura pode incluir trabalho ainda não commitado. Elas são **históricas**: a referência atual das funcionalidades é [`../FUNCIONALIDADES.md`](../FUNCIONALIDADES.md).

Origem: *sessão anterior* = imagem lida pelo assistente numa sessão passada (guardada em `~/.claude/projects/-home-santana/<sessão>/tool-results/`); *sua (colada)* = colada por você no chat (em `/tmp/claude-1000/-home-santana/27d8ef5b…/images/`); *minha* = gerada com `MODELADOR_CAPTURA` (`…/scratchpad/c.png`).

| # | Arquivo | Sessão | Origem | Arquivo original | Tirada em | Último commit |
|---|---|---|---|---|---|---|
| 1 | [`001_04f7b01b_caixa-com-furo-e-abertura.png`](capturas/001_04f7b01b_caixa-com-furo-e-abertura.png) | `04f7b01b` | sessão anterior (captura do app) | `mcp-opencode-blob-1796067101611-wy4kvv.png` | 2026-11-30 16:31 | anterior ao 1º commit |
| 2 | [`002_04f7b01b_caixa-com-componente-acima.png`](capturas/002_04f7b01b_caixa-com-componente-acima.png) | `04f7b01b` | sessão anterior (captura do app) | `mcp-opencode-blob-1796067118740-ysq2jm.png` | 2026-11-30 16:31 | anterior ao 1º commit |
| 3 | [`003_04f7b01b_caixa-aberta-com-componentes-dentro.png`](capturas/003_04f7b01b_caixa-aberta-com-componentes-dentro.png) | `04f7b01b` | sessão anterior (captura do app) | `mcp-opencode-blob-1796068117449-17ut4j.png` | 2026-11-30 16:48 | anterior ao 1º commit |
| 4 | [`004_fdba0abb_texto-echoes-gravado-parede.png`](capturas/004_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164034266-g251r0.png` | 2026-12-01 19:27 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 5 | [`005_fdba0abb_texto-echoes-gravado-parede.png`](capturas/005_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164034263-gdwi2z.png` | 2026-12-01 19:27 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 6 | [`006_fdba0abb_texto-echoes-gravado-parede.png`](capturas/006_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164065791-92zcb5.png` | 2026-12-01 19:27 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 7 | [`007_fdba0abb_texto-echoes-gravado-parede.png`](capturas/007_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164118767-dyj7tw.png` | 2026-12-01 19:28 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 8 | [`008_fdba0abb_texto-echoes-gravado-parede.png`](capturas/008_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164118767-h3xx9p.png` | 2026-12-01 19:28 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 9 | [`009_fdba0abb_texto-echoes-gravado-parede.png`](capturas/009_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164142923-nkrle7.png` | 2026-12-01 19:29 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 10 | [`010_fdba0abb_texto-echoes-gravado-parede.png`](capturas/010_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164142923-3jebxv.png` | 2026-12-01 19:29 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 11 | [`011_fdba0abb_texto-echoes-gravado-parede.png`](capturas/011_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164172634-t6boc3.png` | 2026-12-01 19:29 | `db3e9cd` test(e2e): valida o fluxo completo com projetos reais e corr |
| 12 | [`012_fdba0abb_texto-echoes-gravado-parede.png`](capturas/012_fdba0abb_texto-echoes-gravado-parede.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796164685217-f1y6zd.png` | 2026-12-01 19:38 | `4730a57` fix(render): oclusão ambiente para detalhes pequenos e vinco |
| 13 | [`013_fdba0abb_esboco-tela-inteira.jpg`](capturas/013_fdba0abb_esboco-tela-inteira.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796165315744-l15g7w.jpg` | 2026-12-01 19:48 | `142d48f` chore(render): restringe o atalho render() aos testes |
| 14 | [`014_fdba0abb_caixa-tela-inteira-3d-branco.jpg`](capturas/014_fdba0abb_caixa-tela-inteira-3d-branco.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796165322782-e9nrho.jpg` | 2026-12-01 19:48 | `142d48f` chore(render): restringe o atalho render() aos testes |
| 15 | [`015_fdba0abb_barra-aba-avaliar-projecoes.png`](capturas/015_fdba0abb_barra-aba-avaliar-projecoes.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796165359381-kjhqqy.png` | 2026-12-01 19:49 | `142d48f` chore(render): restringe o atalho render() aos testes |
| 16 | [`016_fdba0abb_barra-aba-caixa.png`](capturas/016_fdba0abb_barra-aba-caixa.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796165359380-i7yq07.png` | 2026-12-01 19:49 | `142d48f` chore(render): restringe o atalho render() aos testes |
| 17 | [`017_fdba0abb_barra-aba-recursos.png`](capturas/017_fdba0abb_barra-aba-recursos.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796165359381-9vwqe1.png` | 2026-12-01 19:49 | `142d48f` chore(render): restringe o atalho render() aos testes |
| 18 | [`018_fdba0abb_caixa-texto-3d-branco.jpg`](capturas/018_fdba0abb_caixa-texto-3d-branco.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796165607898-bwu0wj.jpg` | 2026-12-01 19:53 | `4bf69c5` feat(ui): barra de comandos em abas com ícones e barra de st |
| 19 | [`019_fdba0abb_esboco-texto-e-arvore.jpg`](capturas/019_fdba0abb_esboco-texto-e-arvore.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796165607898-nxsg5f.jpg` | 2026-12-01 19:53 | `4bf69c5` feat(ui): barra de comandos em abas com ícones e barra de st |
| 20 | [`020_fdba0abb_componentes-biblioteca.jpg`](capturas/020_fdba0abb_componentes-biblioteca.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796165613279-akndyt.jpg` | 2026-12-01 19:53 | `4bf69c5` feat(ui): barra de comandos em abas com ícones e barra de st |
| 21 | [`021_fdba0abb_arvore-perfil-impressao-exportar.png`](capturas/021_fdba0abb_arvore-perfil-impressao-exportar.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796165673863-w4e79t.png` | 2026-12-01 19:54 | `4bf69c5` feat(ui): barra de comandos em abas com ícones e barra de st |
| 22 | [`022_fdba0abb_esboco-painel-formas.jpg`](capturas/022_fdba0abb_esboco-painel-formas.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796166004872-alve6l.jpg` | 2026-12-01 20:00 | `f0304f3` feat(ui): árvore de recursos, propriedades e nomes do CAD |
| 23 | [`023_fdba0abb_ajuda-rapida-janela.jpg`](capturas/023_fdba0abb_ajuda-rapida-janela.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796166193245-779jvw.jpg` | 2026-12-01 20:03 | `5f931aa` docs(plano): descarta o tema de cores do CAD |
| 24 | [`024_fdba0abb_ajuda-rapida-sobreposta.png`](capturas/024_fdba0abb_ajuda-rapida-sobreposta.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796166216461-j40l7g.png` | 2026-12-01 20:03 | `5f931aa` docs(plano): descarta o tema de cores do CAD |
| 25 | [`025_fdba0abb_ajuda-rapida-aberta.png`](capturas/025_fdba0abb_ajuda-rapida-aberta.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796166256170-i5mm6p.png` | 2026-12-01 20:04 | `5f931aa` docs(plano): descarta o tema de cores do CAD |
| 26 | [`026_fdba0abb_caixa-postes-e-orelhas-a.png`](capturas/026_fdba0abb_caixa-postes-e-orelhas-a.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796166737176-9cytnm.png` | 2026-12-01 20:12 | `45f5527` feat(caixa): parafusos livres da tampa |
| 27 | [`027_fdba0abb_caixa-postes-e-orelhas-b.png`](capturas/027_fdba0abb_caixa-postes-e-orelhas-b.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796166866126-soazgc.png` | 2026-12-01 20:14 | `fb86c54` feat(caixa): orelhas de fixação com furo |
| 28 | [`028_fdba0abb_caixa-tampa-dobradica-aberta.png`](capturas/028_fdba0abb_caixa-tampa-dobradica-aberta.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796167162043-azp6y1.png` | 2026-12-01 20:19 | `7d77a31` feat(caixa): reforços triangulares nos cantos internos |
| 29 | [`029_fdba0abb_tampa-com-dobradica-a.png`](capturas/029_fdba0abb_tampa-com-dobradica-a.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796167162043-6jtoql.png` | 2026-12-01 20:19 | `7d77a31` feat(caixa): reforços triangulares nos cantos internos |
| 30 | [`030_fdba0abb_tampa-com-dobradica-b.png`](capturas/030_fdba0abb_tampa-com-dobradica-b.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796168836315-9onkgz.png` | 2026-12-01 20:47 | `3a34aa2` perf(ui): não regera a caixa durante o arrasto e usa 3D simp |
| 31 | [`031_fdba0abb_caixa-dobradica-lateral.png`](capturas/031_fdba0abb_caixa-dobradica-lateral.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796168836315-o65y09.png` | 2026-12-01 20:47 | `3a34aa2` perf(ui): não regera a caixa durante o arrasto e usa 3D simp |
| 32 | [`032_fdba0abb_caixa-detalhe-orelha-a.png`](capturas/032_fdba0abb_caixa-detalhe-orelha-a.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796168894196-1e2z0r.png` | 2026-12-01 20:48 | `3a34aa2` perf(ui): não regera a caixa durante o arrasto e usa 3D simp |
| 33 | [`033_fdba0abb_caixa-detalhe-orelha-b.png`](capturas/033_fdba0abb_caixa-detalhe-orelha-b.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796168979779-4i70oz.png` | 2026-12-01 20:49 | `3a34aa2` perf(ui): não regera a caixa durante o arrasto e usa 3D simp |
| 34 | [`034_fdba0abb_barra-caixa-com-arvore.png`](capturas/034_fdba0abb_barra-caixa-com-arvore.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796169171889-9xnj38.png` | 2026-12-01 20:52 | `68bfd4f` feat(caixa): bordas bem mais redondas com estilos prontos |
| 35 | [`035_fdba0abb_caixa-dois-componentes.jpg`](capturas/035_fdba0abb_caixa-dois-componentes.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796170013872-vzxe71.jpg` | 2026-12-01 21:06 | `0f4ca33` feat(caixa): moldar a caixa só em volta dos componentes esco |
| 36 | [`036_fdba0abb_sensor-dht22-vistas.jpg`](capturas/036_fdba0abb_sensor-dht22-vistas.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796170013873-2olw2y.jpg` | 2026-12-01 21:06 | `0f4ca33` feat(caixa): moldar a caixa só em volta dos componentes esco |
| 37 | [`037_fdba0abb_componentes-busca-pecas.jpg`](capturas/037_fdba0abb_componentes-busca-pecas.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796170013873-4x61mx.jpg` | 2026-12-01 21:06 | `0f4ca33` feat(caixa): moldar a caixa só em volta dos componentes esco |
| 38 | [`038_fdba0abb_texto-echoes-esboco.jpg`](capturas/038_fdba0abb_texto-echoes-esboco.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796170349506-rj3c19.jpg` | 2026-12-01 21:12 | `b14dd60` docs(plano): revisão de usabilidade e pacotes U1 a U5 |
| 39 | [`039_fdba0abb_caixa-parametros-paredes.jpg`](capturas/039_fdba0abb_caixa-parametros-paredes.jpg) | `fdba0abb` | sessão anterior (captura da janela inteira) | `mcp-opencode-blob-1796170349508-s6lucb.jpg` | 2026-12-01 21:12 | `b14dd60` docs(plano): revisão de usabilidade e pacotes U1 a U5 |
| 40 | [`040_fdba0abb_faixa-fluxo-etapas.png`](capturas/040_fdba0abb_faixa-fluxo-etapas.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796171425057-5cmpz8.png` | 2026-12-01 21:30 | `5d32028` feat(ui): painel limpo e vistas legíveis (U1 e U5) |
| 41 | [`041_fdba0abb_faixa-fluxo-e-vista-superior.png`](capturas/041_fdba0abb_faixa-fluxo-e-vista-superior.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796172181459-en3bgj.png` | 2026-12-01 21:43 | `6b0ed08` feat(ui): fluxo guiado em etapas e retorno das ferramentas ( |
| 42 | [`042_fdba0abb_painel-verificacao-impressao.png`](capturas/042_fdba0abb_painel-verificacao-impressao.png) | `fdba0abb` | sessão anterior (captura do app) | `mcp-opencode-blob-1796227459121-7o2ntt.png` | 2026-12-02 13:04 | `256e9d7` feat(ui): edição direta com alças, menu de contexto, Ctrl+D, |
| 43 | [`043_99d8681a_objeto3d-painel-completo.png`](capturas/043_99d8681a_objeto3d-painel-completo.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232321319-ypa03q.png` | 2026-12-02 14:25 | `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulo |
| 44 | [`044_99d8681a_objeto3d-barra-abas.png`](capturas/044_99d8681a_objeto3d-barra-abas.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232371283-iuc9y3.png` | 2026-12-02 14:26 | `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulo |
| 45 | [`045_99d8681a_objeto3d-acoes-girar-assentar.png`](capturas/045_99d8681a_objeto3d-acoes-girar-assentar.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232402083-ect40d.png` | 2026-12-02 14:26 | `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulo |
| 46 | [`046_99d8681a_objeto3d-posicao-tamanho.png`](capturas/046_99d8681a_objeto3d-posicao-tamanho.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232407750-7r2qdh.png` | 2026-12-02 14:26 | `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulo |
| 47 | [`047_99d8681a_objeto3d-campo-nome-glifos-faltando.png`](capturas/047_99d8681a_objeto3d-campo-nome-glifos-faltando.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232417676-plv4n9.png` | 2026-12-02 14:26 | `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulo |
| 48 | [`048_99d8681a_objeto3d-painel-operacoes.png`](capturas/048_99d8681a_objeto3d-painel-operacoes.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232556831-zmsnzu.png` | 2026-12-02 14:29 | `9e87620` refactor(enclosure): dividir o gerador da caixa em submódulo |
| 49 | [`049_99d8681a_objeto3d-furo-redondo-na-vista.png`](capturas/049_99d8681a_objeto3d-furo-redondo-na-vista.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232746490-x4bd19.png` | 2026-12-02 14:32 | `bd2cf0c` feat(ui): painel de objetos em seções recolhíveis e símbolos |
| 50 | [`050_99d8681a_objeto3d-painel-com-icones.png`](capturas/050_99d8681a_objeto3d-painel-com-icones.png) | `99d8681a` | sessão anterior (captura do app) | `mcp-opencode-blob-1796232746490-pp2agu.png` | 2026-12-02 14:32 | `bd2cf0c` feat(ui): painel de objetos em seções recolhíveis e símbolos |
| 51 | [`051_27d8ef5b_barra-de-comandos-e-vistas-pequenas.png`](capturas/051_27d8ef5b_barra-de-comandos-e-vistas-pequenas.png) | `27d8ef5b` | sua (colada) | `1.png` | 2026-12-08 16:18 | `1532c78` feat(seguranca): portão meshguard para o Manifold, fuzz com  |
| 52 | [`052_27d8ef5b_painel-lateral-objetos3d-grande-demais.png`](capturas/052_27d8ef5b_painel-lateral-objetos3d-grande-demais.png) | `27d8ef5b` | sua (colada) | `2.png` | 2026-12-08 16:20 | `1532c78` feat(seguranca): portão meshguard para o Manifold, fuzz com  |
| 53 | [`053_27d8ef5b_polilinha-na-superior-e-projecao-amarela.png`](capturas/053_27d8ef5b_polilinha-na-superior-e-projecao-amarela.png) | `27d8ef5b` | sua (colada) | `3.png` | 2026-12-08 17:07 | `63150dc` feat(desenho): polilinha mostra ângulos e puxa o ponto para  |
| 54 | [`054_27d8ef5b_painel-componentes-largo-demais.png`](capturas/054_27d8ef5b_painel-componentes-largo-demais.png) | `27d8ef5b` | sua (colada) | `4.png` | 2026-12-08 17:22 | `87d034b` feat(3d): perspectivas prontas para a vista 3D (uma por vez) |
| 55 | [`055_27d8ef5b_abas-fora-da-ordem-do-fluxo.png`](capturas/055_27d8ef5b_abas-fora-da-ordem-do-fluxo.png) | `27d8ef5b` | sua (colada) | `5.png` | 2026-12-08 17:33 | `7b4b0f9` feat(ui): clicar de novo no que está ativo desliga ou tira a |
| 56 | [`056_27d8ef5b_painel-lateral-apos-ajuste.png`](capturas/056_27d8ef5b_painel-lateral-apos-ajuste.png) | `27d8ef5b` | minha (MODELADOR_CAPTURA) | `c.png` | 2026-12-08 16:21 | `1532c78` feat(seguranca): portão meshguard para o Manifold, fuzz com  |

Limites: foram guardadas só as capturas que ainda existiam nas pastas das sessões. Capturas antigas gravadas em `/tmp/opencode/` (`diag*.png`, `current.png`, `x11.png`, `montagem_layout.png`, `stethoscope_layout.png`) e em `/tmp/claude-1000/cap/` (`ws.png`, `m.png`, `m2.png`) já não existem. As funcionalidades atuais estão em [`../FUNCIONALIDADES.md`](../FUNCIONALIDADES.md), com capturas em `../capturas/` regeneradas por `scripts/capturas.sh`.

## Fora do repositório

Três arquivos de *core dump* do `modelador3d` (travamentos de 2026-12-08) estão em `/var/lib/systemd/coredump/` (`core.modelador3d-b66.*.zst`). Não foram copiados (grandes e do sistema). Vale analisá-los com `coredumpctl` se o travamento voltar.

## Como manter
- **Funcionalidades novas, mudadas ou corrigidas:** ajuste/acrescente o cenário em `src/app/cenarios.rs` e rode `scripts/capturas.sh`. Ele refaz as capturas de `docs/capturas/`, **apaga as antigas** e reescreve `docs/FUNCIONALIDADES.md`; commite junto com a mudança. O teste `documentacao_tem_todos_os_cenarios_e_nenhuma_captura_velha` falha se a documentação ficar para trás.
- Capturas novas: copie para `capturas/` com o próximo número e acrescente a linha na tabela acima.
- Ao fim de cada sessão: atualize `contexto/estado-atual.md` e recopie o `.jsonl` da sessão para `historico/`.
