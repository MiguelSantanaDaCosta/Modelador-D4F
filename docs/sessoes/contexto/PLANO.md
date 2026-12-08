# Modelador 3D para caixas e suportes IoT (impressão Bambu)

## Objetivo
Uso pessoal. Desenhar peças em 2D (como CAD) e ver o 3D se montar sozinho. Exportar para o Bambu Studio.

## Interface
- 4 painéis: Frontal, Superior, Lateral (2D) + 3D.
- Interface mista: formas prontas (Tinkercad) + desenho linha a linha com cotas digitadas (AutoCAD).
- Unidade: mm. Snap em grade e em pontos.

## Modelo de dados
- Cada forma 2D (retângulo, círculo, slot, polígono/linha) pertence a uma vista e tem modo **soma** ou **corta**.
- 3D = interseção das extrusões das vistas, com soma/corta aplicados por booleana em malha (não voxels).
- Edição estilo CAD: furos, ângulos, circunferências, chanfro/raio ("dobras"), mover/copiar/espelhar.

## Componentes-molde (referência)
- Importar placas (ESP32, Arduino, sensores, displays) como **moldes**: aparecem translúcidos nas vistas e no 3D.
- Servem só para dimensionar; não entram no export.
- Biblioteca de moldes em arquivos simples (nome, dimensões, furos, conectores) + import STL/STEP depois.

## Tolerâncias por impressora/material
- Perfil: modelo Bambu (A1, P1S, X1C...), bico (0.2/0.4/0.6), material (PLA, PETG, ABS, ASA...).
- Perfil define folga para encaixes/furos, espessura mínima de parede, compensação de furo.
- Aplicado na exportação, sem alterar o desenho nominal.

## Exportação
- STL e 3MF em mm, malha fechada (watertight).

## Etapas
1. Base: 3 vistas 2D + 3D, formas básicas, snap, interseção, export STL.
2. Soma/corta, edição CAD (cotas, raio, chanfro, mover/copiar).
3. Moldes de componentes (biblioteca + import).
4. Perfis de impressora/material e tolerâncias.
5. Gerador de caixa com tampa, furos de parafuso e recortes de conector.
6. Export 3MF, desfazer/refazer, salvar projeto.

## Estrutura do código
- `main.rs`: entrada do aplicativo e reexportações usadas pelos testes.
- `app/`: interface e estado (`state`, `views`, `panels`, `actions`, `interaction`).
- `features/`: `printing` (perfil/exportação), `enclosure` (caixa/tampa e aba) e
  `fritzing` (biblioteca, importação e aba).
- `scene/`: moldes, perfis de saída (`ports`), linhas-guia (`guides`), cortes por face (`cuts`), acabamentos (`finish`) e picking,
  sem dependência de egui.
- `core/`: `sketch`, `solid` e `circuit`, geometria e modelo de dados puros.
- `render/`: rasterizador por software e vista 3D.

A ordem CSG e a semântica de `Op::Add`/`Join`/`Cut` em `core/solid.rs` foram
mantidas na refatoração, assim como os testes originais de `sketch`/`solid`.

## Status
- [x] Etapa 1: 3 vistas 2D + 3D, snap, interseção, export STL
- [x] Etapa 2: Base/Une/Corta, furo cego, raio/chanfro, copiar (matriz), espelhar, desfazer/refazer
- [x] Etapa 3: moldes (biblioteca interna, componente em branco, import STL, recorte a partir de conector)
- [x] Etapa 4: perfis Bambu (impressora/bico/material), folga nos cortes, compensação de encolhimento, checagem de mesa
- [x] Export 3MF, salvar/abrir projeto (.json), renderizador 3D com z-buffer
- [x] Gerador de caixa e tampa separadas, postes, recortes e borda de encaixe
- [x] Furos de montagem dos moldes -> postes/furos automáticos
- [x] Biblioteca Fritzing pesquisável, pacotes .fzpz persistentes e projetos .fzz
- [x] Redes elétricas de referência nas vistas 2D e 3D
- [x] Arrastar componentes/recursos da biblioteca e colocar em faces 3D
- [x] Grupos de recursos: mover, copiar, espelhar, excluir e desfazer/refazer
- [x] Montagem com tampa translúcida e separação ajustável
- [x] Prévia de aparência, esquema elétrico, ícone e pegada PCB na escolha
- [x] Janela ampliada de prévia com navegação entre as vistas da peça
- [x] Painel em três passos (Componentes → Caixa → Imprimir) e estado vazio no 3D
- [x] Perfis de saída (HDMI, USB, mini/micro USB, RJ45, jack, sensores e tela)
- [x] Paleta arrastável de saídas, peça ativa explícita e janela de tela na tampa
- [x] Projeções entre vistas, destaque da selecionada/sob o mouse e snap nas linhas
- [x] Slot/oblongo, polígono regular, girar 90° e linha-guia avulsa
- [x] Painéis acopláveis (encaixe nas bordas, ocultar, presets), foco e corte por clique na face do 3D
- [x] Marcar na caixa: portas, telas e parafusos por componente
- [x] Acabamentos: texto gravado/relevo, ventilação e textura de pontos
- [x] Arestas arredondadas ou chanfradas na caixa e na tampa (fundo da caixa e topo
  da tampa, raio limitado pela espessura; estilos prontos até Muito redondo)
- [x] Aparência 3D: cor e texturas procedurais (só visual)
- [x] Refatoração em `app/`, `features/`, `scene/`, `core/` e `render/`
- [x] Análise de espessura mínima de parede (amostragem por raios, marcação no 3D)

## Redesenho da interface (SolidWorks + Tinkercad)
Meta: facilitar a adoção por quem já usa CAD tradicional. Estrutura do
SolidWorks (barra de comandos em abas, árvore de recursos, propriedades) com a
simplicidade do Tinkercad (formas prontas arrastáveis, ícones grandes, poucos
termos técnicos). Português com termos do CAD; ícones desenhados em código
(sem dependência nova). Toda a funcionalidade atual é mantida.

- **R1 – Barra de comandos e barra de status** (concluído; os botões duplicados
  do cabeçalho do painel lateral foram removidos)
  - [x] Ícones vetoriais desenhados com o painter do egui (`app/icons.rs`).
  - [x] Barra no topo com abas Esboço, Recursos, Caixa, Componentes, Avaliar e
    Imprimir; botões grandes com ícone e rótulo, agrupados.
  - [x] Acesso rápido (salvar, desfazer, refazer) e barra de status inferior
    (mensagem, ferramenta, peça ativa, snap).
- **R2 – Árvore de recursos e propriedades** (concluído; o painel antigo com abas
  repetidas foi removido)
  - [x] Painel esquerdo com árvore: componentes, caixa/tampa e esboços por vista,
    linhas-guia; clicar seleciona; a caixa de seleção mostra/oculta componentes.
  - [x] Painel de propriedades da seleção (medidas, operação, profundidade).
- **R3 – Biblioteca de formas (estilo Tinkercad)** (concluído)
  - [x] Painel direito com formas prontas e componentes; arrastar para uma vista.
  - [x] Caixa de dimensões ao selecionar uma forma.
- **R4 – Terminologia, tema e ajuda** (concluído; tema de cores descartado)
  - [x] Nomes do CAD: Esboço, Extrusão base/boss/corte, Plano, Recurso.
  - [-] Tema de cores do CAD: descartado a pedido (a aparência atual fica).
  - [x] Atalhos visíveis.
  - [x] Dicas ao passar o mouse e tela de ajuda rápida.

## Revisão de usabilidade (uso das ferramentas, fluxo e edição)
Achados da revisão visual das telas (todas as abas, projeto com 2 componentes):

**Painel esquerdo lotado**
- A árvore ocupa ~45% da altura e lista as peças geradas ("Recurso 1 · 2 formas",
  "Polígono (4 pontos)") que não dizem nada ao usuário e escondem o que importa.
- Selecionar uma peça gerada abre um editor avançado longo (copiar em matriz,
  espelhar, raio/chanfro) que empurra as configurações da aba para fora da tela.
- Muito texto pequeno e cinza (dicas de 9–10 px) e campos soltos sem agrupamento.
- O painel direito "Formas" fica aberto em todas as abas, mesmo onde não serve.

**Sem caminho claro**
- Nada indica a ordem de trabalho (componentes → caixa → detalhes → imprimir) nem
  o que falta; o estado vazio do 3D ainda cita "1 Componentes" (nome antigo).

**Edição pouco direta**
- Nas vistas não há alças para redimensionar/girar; a caixa de dimensões aparece
  até para recursos agrupados (texto) e cobre a base das vistas.
- Sem menu de contexto (botão direito), sem duplicar (Ctrl+D), sem mover com setas.

**Visual das vistas**
- Cada forma gerada escreve seu rótulo ("cego Y-3→16", "une X89→81"); os textos
  se sobrepõem num borrão vermelho (55 formas do texto gravado).
- Os "✕" ao lado de cada vista parecem fechar a janela; na verdade só ocultam.

**Ferramentas sem retorno**
- A mensagem da barra de status fica velha ("Texto aplicado...") enquanto outra
  ferramenta está ativa; não há dica do que fazer com a ferramenta escolhida.

Pacotes propostos (cada um com testes e commit):
- **U1 – Painel limpo (concluído):** árvore só com o que é do usuário (gerado fica recolhido
  num único item); propriedades compactas e recolhíveis; textos legíveis; painel
  Formas só nas abas de desenho.
- **U2 – Fluxo guiado + livre (concluído):** faixa de etapas (Componentes → Caixa → Detalhes →
  Imprimir) com o que já está feito, botão "Próximo passo" e estados vazios; as
  abas livres continuam acessíveis.
- **U3 – Retorno das ferramentas (concluído):** faixa de dica da ferramenta ativa (o que
  fazer, Esc cancela), cursor por ferramenta, mensagens que expiram, Esc volta a
  Selecionar.
- **U4 – Edição direta (concluído):** alças de redimensionar nas formas simples, menu de
  contexto, Ctrl+D, setas movem, duplo clique edita; caixa de dimensões só onde
  faz sentido.
- **U5 – Vistas legíveis (concluído):** rótulos só na seleção/passagem do mouse e agrupados,
  legenda de cores, ocultar vistas pelo menu Layout em vez de "✕".

## Objetos 3D importados (próximo recurso grande)
Meta: importar modelos 3D (STL e OBJ), selecioná-los um a um, em grupo ou todos,
editá-los (furos, saídas de portas, cortes) e combiná-los com a caixa que o
programa gera, escolhendo por par: manter separados, subtrair ou fundir.
Decisões: o objeto é um tipo novo ("Objeto 3D", malha real, exportável);
moldes continuam só de referência. Edição mínima: mover/girar/escalar, furos e
saídas pela paleta atual, corte por plano. A edição é não destrutiva: o objeto
guarda a malha original e uma lista de operações, reaplicadas com o Manifold.

- **O1 – Importar, ver, selecionar e transformar**
  - [x] Leitura de STL (já existe para moldes) e OBJ; arrastar o arquivo para a janela.
  - [x] Objeto com posição, rotação e escala; desenhado no 3D e como silhueta nas vistas 2D.
  - [x] Seleção de um, vários (Ctrl) ou todos; árvore "Objetos 3D"; mover arrastando no 3D.
  - [x] Propriedades numéricas e ações em grupo (girar 90°, escalar, assentar no plano).
  - [x] Salvar no projeto (caminho do arquivo + transformação) e desfazer.
- **O2 – Edição** (feito)
  - [x] Furos, fendas e saídas (USB, HDMI, RJ45...) clicando na face do objeto com a ferramenta Corte 3D.
  - [x] Corte por plano (X, Y ou Z) e lista de operações por objeto com ajustar profundidade e posição, reordenar e remover.
  - [x] Edição não destrutiva: a malha original fica guardada e as operações são reaplicadas pelo Manifold; salvas no projeto e com desfazer.
  - Limites: exige malha fechada; a pré-visualização do furo em faces inclinadas é aproximada (o corte em si é exato).
- **O3 – Caixa × objeto** (feito)
  - [x] Sobreposição por objeto: volume, sombra vista de cima (área e perímetro) e medidas da região.
  - [x] Escolha por objeto: manter separados, a caixa fura o objeto, o objeto fura a caixa ou fundir; o resultado aparece no 3D na hora, com desfazer.
  - [x] Posição da caixa no mundo (numérica ou arrastando no 3D com "Arrastar a caixa"); componentes e esboços acompanham.
  - Limites: a combinação vale para a peça ativa da caixa; fundir não gera objeto novo (isso entra na exportação, O4).
- **O4 – Exportação e verificações** (feito)
  - [x] Escolha do que exportar: só a caixa, caixa combinada + objetos, ou só os objetos.
  - [x] 3MF com uma peça por objeto e cor própria; STL com tudo numa malha; a face na mesa gira o conjunto.
  - [x] Verificação de impressão sobre o conjunto exportado, com aviso de objetos que se interpenetram (modo Manter).
  - Limites: a espessura de parede analisa só a caixa; o 3MF não agrupa os objetos num conjunto único para o fatiador.

## Leitor de arquivos FreeCAD (.FCStd), sem depender do FreeCAD

Meta: importar `.FCStd` como objetos 3D, lendo o formato por conta própria. O
arquivo é um zip com `Document.xml` e, por objeto, a forma em BREP de texto do
OpenCASCADE (`*.brp`): superfícies exatas, sem malha pronta. É preciso medir o
que os arquivos reais usam (planos, cilindros, cones, esferas, toros, extrusões
de B-splines, curvas retas, círculos, B-splines e curvas recortadas) e construir
a malha como o OpenCASCADE faz: discretizar as arestas e triangular cada face
no espaço (u, v), com os recortes. Importa só os objetos visíveis.
Decisões: leitor próprio em Rust (`scene/fcstd/`); malha por triangulação
Delaunay com restrições (crate `spade`); tolerância configurável no painel.

- **F1 – Contêiner, documento e BREP**
  - [x] Zip + `Document.xml`: objetos, rótulo, visibilidade e arquivo da forma.
  - [x] Analisador do BREP de texto (localizações, curvas 2D e 3D, superfícies,
    formas topológicas e suas orientações). Validado em 302 BREPs reais.
- **F2 – Geometria** (feito; validado em 29.163 pares aresta/curva 2D de arquivos reais, 99,97% coerentes): avaliar curvas e superfícies (reta, círculo, elipse,
  hipérbole, parábola, B-spline racional, recortada, deslocada; plano, cilindro,
  cone, esfera, toro, extrusão, revolução, B-spline, recortada).
- **F3 – Malha** (feito; 221 de 229 malhas dos arquivos reais fecham, volumes a 0,02% a 2% do FreeCAD, 1 a 200 ms por objeto): discretizar arestas, ordenar os laços de cada face, triangular
  com restrições, soldar vértices e orientar para fora; verificar volume.
- **F4 – Integração** (feito): importar `.FCStd` (seletor e arrastar), um objeto por
  forma visível, tolerância no painel, salvar no projeto.
- **F5 – Montagens** (em andamento): hierarquia de `App::Part`, `PartDesign::Body`
  e grupos; `App::Link` interno e externo, com `Placement`/`LinkPlacement`,
  `LinkTransform`, escala uniforme e vetorial, reflexão e instâncias com nome
  próprio; visibilidade do `GuiDocument.xml`; o Body e sua operação final não
  duplicam a peça. Validado em `Montagem.FCStd` (37 objetos, 37 fechados) e
  `modelo3d_cachorro.FCStd` (42 objetos, 42 fechados). A solda de vértices
  quase coincidentes fechou as pernas `Perna T1`/`Perna T3`; o descarte de
  triângulos de área zero e a projeção das curvas planas fecharam a cópia
  `Scale` (8×), que veio do FreeCAD com falhas antigas. Arrays
  (`ElementCount`/`ElementList`) viram uma instância por elemento e `Sub`/`sub`
  restringe a malha às faces indicadas; validado com arquivos gerados pelo
  FreeCAD 1.1.4 (arrays com posição e escala, links para Face1..Face7 de um
  corte). Ainda falta: subelementos que não sejam faces (arestas/vértices).

## Próximas implementações
Ordem de prioridade (o pacote 1 vem antes de qualquer recurso novo):

1. **Validação em uso real**
   - [x] Fluxo completo automatizado sobre os projetos `.fzz` reais (importar,
     gerar caixa e tampa, marcar, cortar, acabamentos, espessura, exportar,
     salvar/abrir e desfazer). Os testes `app/e2e_tests.rs` cobrem os primeiros 6
     projetos que completam o fluxo; o primeiro achado foi um bug de encaixe de
     vistas (corrigido).
   - [x] Interações simuladas: encaixar vistas arrastando e cortar clicando na face.
   - [x] Abrir o aplicativo e confirmar que inicia sem falhas.
   - [x] Uso assistido dos quatro pontos (sem janela interativa; o uso manual
     pelo autor continua bem-vindo):
     - Encaixe das vistas: arrastar para a borda funciona; havia um bug de
       payload descartado (corrigido). Testado com eventos de mouse simulados.
     - Clique na face do 3D: cria corte e acabamento e mostra a pré-visualização
       (testado com eventos simulados).
     - Painel lateral: cerca de 0,5 ms por quadro com projeto real, parado ou com
       o mouse se movendo; não pesa.
     - Texto gravado: legível a 4 e 6 mm, mas o fundo gravado tinha a mesma cor
       da superfície. Adicionada oclusão ambiente em espaço de tela
       (escurece rebaixos e bases de relevo). Também havia um vinco falso
       atravessando faces planas (lascas de triângulo); corrigido.
   - [x] Renderizador 3D otimizado (1400×900, projeto real de 2518 triângulos):
     182 ms → 63 ms com suavização e 26 ms em movimento. Preenchimento por
     linhas (antes varria o retângulo inteiro de cada triângulo), oclusão
     ambiente e redução feitas na resolução final, e resolução simples enquanto
     a câmera se move, com quadro final suavizado ao parar.
2. **Montagem e impressão**
   - [x] Caixa moldada só em volta dos componentes escolhidos (coluna "na caixa"
     na árvore; botões Só este / Todos).
   - [x] Parafusos da tampa em posições livres (ferramenta Livre na aba Caixa;
     clique na vista Superior ou numa face do 3D; lista editável no painel).
   - [x] Orelhas de fixação para parafusar a caixa numa superfície (2 ou 4 abas
     com furo; saída, largura, espessura e furo configuráveis).
   - [x] Dobradiças de pino (dois apoios na caixa e um nó com pino na tampa; a
     tampa gira até 90° sem interferência, verificado por rotação).
   - [x] Reforços de canto (cotovelos triangulares dentro da caixa; o tamanho se
     reduz para não tocar nos componentes nem na borda da tampa).
   - [x] Análises extras na aba Imprimir ("Verificar tudo"): balanços sem apoio
     (pontes até 10 mm e 45° da vertical), furos/pinos pequenos para o bico,
     folgas do encaixe e da dobradiça e interferência entre caixa e tampa.
   - [x] Cor no 3MF (material base com `displaycolor`; opção ligada por padrão).
   - [x] Orientação de impressão sugerida entre as seis faces, aplicada na
     exportação (STL e 3MF saem girados e apoiados em Z = 0).
3. **Edição no 3D**
   - [ ] Rotação do contorno de corte e acabamento antes do clique; texto em ângulo.
   - [ ] Arrastar um corte já criado pelo 3D.
   - [ ] Chanfro/arredondamento por aresta individual.
4. **Acabamentos**
   - [ ] Fonte vetorial opcional (exige dependência nova; justificar antes).
   - [ ] Logo a partir de imagem, transformado em relevo.
   - [ ] Mais padrões de ventilação (colmeia, círculos).
5. **Desempenho e estrutura**
   - [x] Arrastar componentes: a caixa deixa de ser regerada a cada movimento do
     mouse (só ao soltar o botão) e o 3D usa resolução simples durante qualquer
     arrasto. Medido com 5 componentes: 14,8 ms → 0,8 ms por quadro numa vista;
     10,8 ms → 5,0 ms com as quatro vistas.
   - [ ] Trocar a serialização do painel lateral por um contador de alterações.
   - [ ] Limpar os avisos do `clippy` num único commit.
   - [ ] Dividir `interaction.rs` e `panels.rs` por assunto.

## Precisão e limites da importação
- O Fritzing descreve footprints 2D. A pegada extraída pode incluir pads e
  silkscreen; não é uma medida garantida da carcaça do componente.
- Alturas são estimadas por categoria e ficam identificadas na interface.
- As prévias vêm dos SVGs do Fritzing. Quando a fonte original não está
  instalada, a interface usa uma fonte substituta; detalhes tipográficos podem
  variar em relação ao Fritzing.
- Protoboards aparecem na biblioteca e nas prévias, mas não viram moldes
  físicos ao importar um `.fzz`; suas ligações continuam no grafo elétrico.
- Referências 3D do Fritzing são volumes simplificados. STL permite usar
  geometria detalhada como molde.
- A montagem usa o posicionamento da vista PCB; a placa gerada usa o retângulo
  de dimensões informado no projeto. Contornos arbitrários de PCB ainda não
  são reproduzidos.
- Redes elétricas preservam terminais conectados e barramentos declarados.
  Linhas indicam conectividade lógica, não o trajeto físico de fios.
- Ao regenerar, formas automáticas da peça ativa são substituídas.
  Formas manuais e a outra peça são armazenadas separadamente.
- A montagem e os encaixes são verificados geometricamente; resistência e
  flexibilidade dependem do material e das medidas escolhidas.
