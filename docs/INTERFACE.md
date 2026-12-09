---
instituicao: Projeto Modelador 3D
autor: Equipe de desenvolvimento do Modelador 3D
titulo: Interface do Modelador 3D
subtitulo: design, posição dos componentes e ícones
natureza: Documentação técnica da interface gráfica do programa Modelador 3D, parte integrante da documentação do software.
local: Brasil
ano: 2026
resumo: Descreve a interface gráfica do Modelador 3D, programa para projetar caixas e suportes impressos em 3D a partir de projetos de eletrônica. O documento apresenta os princípios de design, a paleta de cores, a tipografia e as medidas; o mapa numerado das dez regiões da tela; a barra de comandos de cada aba, com o catálogo dos 49 ícones; o painel lateral, as vistas bidimensionais e tridimensional, o painel de formas, a barra de status, as janelas e os menus. As imagens são geradas pelo próprio programa e verificadas por testes automáticos, de modo que o texto acompanha o que está implementado.
palavras_chave: interface gráfica; documentação de software; impressão 3D; projeto de caixas; ícones
fonte: Fonte: elaborado pela equipe do projeto (2026).
fonte_figuras: Fonte: captura de tela do programa Modelador 3D (2026).
---

# Interface do Modelador 3D: design, posição dos componentes e ícones

## Introdução

Este documento descreve toda a tela do programa: como ela é organizada, o desenho visual (cores, fontes, tamanhos), onde fica cada componente, o que cada botão e ícone faz e como as partes se comportam. As imagens são geradas pelo próprio programa (`scripts/capturas.sh`) e o texto é conferido por testes automáticos: se um ícone for criado sem ser descrito aqui, ou se o layout mudar, o teste falha e avisa.

A janela padrão tem 1500 por 900 pixels e usa tema escuro. Toda a interface é desenhada pela biblioteca egui (EGUI, 2026), sem imagens externas: os ícones são traços vetoriais do próprio programa. Os requisitos funcionais e não funcionais do sistema estão em documento próprio (`REQUISITOS.md`).

## 1. Princípios de design

- **Fluxo guiado, uso livre.** As abas da barra seguem as etapas do trabalho (Componentes, Caixa, Esboço, Recursos, Avaliar, Imprimir), mas nada impede de ir direto a qualquer uma.
- **Ferramentas à vista, desenho em primeiro lugar.** A barra de comandos começa aberta, para quem está começando ver as ferramentas. Quem quiser mais espaço para as vistas recolhe a barra: clicar de novo na aba ativa (ou na seta) a recolhe.
- **Clicar de novo desliga.** Ferramenta ativa, aba ativa, forma selecionada: um segundo clique tira a seleção.
- **Três vistas mais o 3D, sempre juntas.** O 3D só aparece quando as vistas desenhadas bastam para defini-lo.
- **Texto onde o ícone não basta.** Todo botão grande tem ícone e nome; a dica completa aparece ao passar o mouse.
- **Teclado como no AutoCAD.** Digitar comandos (REC, C, L, M, CO, ZE...) e medidas (40,20 ou 40x20) funciona sem clicar em campo nenhum.
- **Nada trava.** Tarefas lentas rodam em segundo plano com botão Cancelar na barra de status.

### Cores, fontes e medidas

Tabela: Cores, fontes e medidas da interface

| Item | Valor |
|---|---|
| Cor de destaque (selecionado, ferramenta ativa, texto de status) | azul `#569CEB` (86, 156, 235) |
| Fundo das vistas 2D | cinza 30; vista 3D cinza 38 |
| Grade 2D | linhas finas cinza 40; a cada 5 passos cinza 58 |
| Eixos 2D | linha horizontal vermelha (205, 90, 90) em y = 0; vertical verde (70, 160, 70) em x = 0; ambas com pelo menos 3:1 sobre o fundo |
| Eixos 3D | X vermelho, Y verde, Z azul (30 mm de comprimento) |
| Fonte | Ubuntu Light (do egui) com fontes de reserva do sistema para símbolos |
| Tamanhos de texto | mínimo de 12 px em qualquer texto: corpo 14 px, botões 14 px, pequeno 12 px, monoespaçada 13 px, rótulo de ícone 12 px, título de grupo 12 px |
| Cores do texto | comum cinza 208, fraco (títulos de grupo, dicas) cinza 160, desabilitado cinza 105; título das vistas cinza 210, dica do 3D cinza 165; todos com pelo menos 4,5:1 sobre o fundo em que aparecem (o desabilitado é dispensado pela WCAG) |
| Espaçamento | entre itens 8 × 5 px; preenchimento de botão 8 × 4 px |
| Botão de comando (barra) | 66 × 62 px (alarga se o rótulo de 12 px não couber): ícone de 26 px no alto, rótulo embaixo; selecionado = fundo azul translúcido e borda azul |
| Ladrilho de forma (painel Formas) | 96 × 66 px |
| Botão de aba | mínimo 84 × 24 px, texto em negrito 13 px |

Cores das formas nas vistas (menu **Legenda**), conforme a Tabela 2.

Tabela: Cores das formas nas vistas

| Cor | Significa |
|---|---|
| azul (80, 150, 255) | Base extrudada (volume da peça) |
| verde (90, 210, 120) | Saliência extrudada (une: pino ou reforço) |
| vermelho (255, 90, 90) | Corte extrudado (furo ou recorte) |
| amarelo (255, 220, 0) | forma selecionada ou sob o mouse |
| verde-acinzentado (110, 160, 110) | componente (molde de referência) |
| laranja (255, 170, 60) | conector ou furo de fixação |
| dourado (230, 200, 90) | pino do componente |
| ciano (120, 200, 220) | linha de construção |
| azul-acinzentado (92, 118, 170) | projeção de outra vista |

## 2. Mapa da tela

![Mapa da interface](capturas/interface-mapa.png)

Tabela: Regiões do mapa da tela

| # | Região | Posição | O que tem |
|---|---|---|---|
| 1 | Abas da barra | topo, à esquerda | botão de recolher/abrir (triângulo) e as seis abas |
| 2 | Atalhos | topo, à direita | Desfazer, Refazer, Salvar, **Formas** (mostra/oculta o painel da direita) e **Ajuda** |
| 3 | Barra de comandos | abaixo das abas | botões em grupos da aba ativa; começa aberta; pode ser recolhida |
| 4 | Painel lateral esquerdo | esquerda | árvore de recursos, propriedades e o conteúdo da aba lateral |
| 5 | Faixa de fluxo | topo da área central | etapas 1 a 4 e o botão "Próximo" |
| 6 | Barra de vistas | abaixo do fluxo | botões Superior, 3D, Frontal, Lateral, menus Layout, Perspectiva, Legenda e "Todas" |
| 7 | Faixa de dica | abaixo das vistas | ferramenta ativa, instrução, progresso, o que o Esc faz e o texto digitado |
| 8 | Área das vistas | centro | as vistas 2D e 3D em mosaico |
| 9 | Painel Formas | direita | tipo de extrusão, formas prontas e tamanho (só nas abas Esboço e Recursos) |
| 10 | Barra de status | rodapé | mensagem, tarefas em andamento e resumo do estado |

Os painéis laterais têm largura ajustável arrastando a borda. O esquerdo começa com cerca de 230 a 270 px (mínimo 200 px, máximo 45% da janela) e o conteúdo nunca o empurra: se algo não couber, aparece rolagem horizontal. O direito (Formas) começa com 230 px (200 a 320 px).

## 3. Barra de abas (região 1) e atalhos (região 2)

A seta à esquerda (triângulo para baixo = aberta, para a direita = recolhida) abre e fecha a barra de comandos. As abas, na ordem do fluxo: **Componentes**, **Caixa**, **Esboço**, **Recursos**, **Avaliar**, **Imprimir**.

- Clicar numa aba abre a barra nela e troca o conteúdo do painel lateral.
- Clicar de novo na aba ativa recolhe a barra.
- Na região 2: **Desfazer** e **Refazer** (com o nome da ação na dica), **Salvar** (Ctrl+S), **Abrir projeto** (ícone de pasta, abre o seletor de arquivos em qualquer aba), **Formas** e **? Ajuda** (F1).

## 4. Barra de comandos (região 3): botões e ícones por aba

Os botões ficam em **grupos** separados por uma linha vertical; o título do grupo aparece em letras pequenas sob os botões. Botão apagado = indisponível agora; botão com fundo azul = ativo.

### Aba Componentes

![Barra Componentes](capturas/interface-barra-components.png)

Tabela: Botões da aba Componentes

| Grupo | Botão | Ícone | O que faz |
|---|---|---|---|
| Componentes | Biblioteca | `Library` | busca peças do Fritzing e abre projetos `.fzz` e `.kicad_pcb` |
| Componentes | Moldes | `Chip` | posição, medidas, conectores e contorno dos componentes |
| Componentes | Objetos 3D | `Object` | importa STL, OBJ e FCStd; seleciona e transforma objetos |

### Aba Caixa

![Barra Caixa](capturas/interface-barra-enclosure.png)

Tabela: Botões da aba Caixa

| Grupo | Botão | Ícone | O que faz |
|---|---|---|---|
| Gerar | Nova caixa | `NewBox` | gera a caixa ao redor dos componentes marcados |
| Gerar | Nova tampa | `NewLid` | gera a tampa |
| Gerar | Marcar tudo | `Mark` | marca todos os componentes como "na caixa" |
| Gerar | Remover caixa gerada | `RemoveBox` | remove a caixa e a tampa geradas; o desenhado à mão fica (rótulo em duas linhas) |
| Parafusos da tampa | Livre | `FreeScrew` | ferramenta: clique na vista Superior para pôr um parafuso fora dos cantos |
| Parafusos da tampa | Remover parafusos | `RemoveScrews` | remove os parafusos livres; os dos cantos continuam |
| Tampa | Dobradiça | `Hinge` | liga a dobradiça de pino |
| Reforço | Cantos | `Corner` | reforços nos cantos |
| Fixação da caixa | Orelhas | `Ear` | orelhas para parafusar a caixa |
| Em volta de | Só este | `FocusChip` | caixa só em volta do componente selecionado |
| Em volta de | Todos | `AllChips` | volta a incluir todos |
| Peça ativa | Caixa / Tampa | `Box` / `Lid` | escolhe qual peça aparece e recebe as edições |
| Visualizar | Montagem | `Assembly` | mostra a outra peça montada, com explosão |

### Aba Esboço

![Barra Esboço](capturas/interface-barra-sketch.png)

Tabela: Botões da aba Esboço

| Grupo | Botão | Ícone | O que faz |
|---|---|---|---|
| Esboço | Selecionar | `Select` | clicar, Ctrl+clique, janela; arrastar move |
| Esboço | Retângulo | `Rect` | dois cliques ou arrastar |
| Esboço | Círculo | `Circle` | centro e borda |
| Esboço | Ranhura | `Slot` | centros das pontas; a largura fica no painel |
| Esboço | Polígono | `Polygon` | centro e vértice; os lados ficam no painel |
| Esboço | Polilinha | `Polyline` | pontos, com ângulo e trava em 90°; nasce oca |
| Esboço | Construção | `Guide` | linha de construção (não entra no sólido) |
| Extrusão | Base | `Base` | volume principal da peça |
| Extrusão | Saliência | `Join` | pino ou reforço unido ao volume |
| Extrusão | Corte | `Cut` | furo ou recorte que remove material |
| Editar | Girar 90° | `Rotate` | gira a forma selecionada (tecla R) |
| Editar | Excluir | `Delete` | apaga a seleção (Del) |

Clicar na ferramenta ativa a desliga e volta a Selecionar.

### Aba Recursos

![Barra Recursos](capturas/interface-barra-features.png)

Tabela: Botões da aba Recursos

| Grupo | Botão | Ícone | O que faz |
|---|---|---|---|
| Cortes e furos | Furo/corte | `HoleOnFace` | clique numa face do 3D para abrir furo ou corte |
| Cortes e furos | Fixação | `Screw` | poste ou furo de parafuso numa vista ou face |
| Detalhes | Texto | `Text` | texto gravado ou em relevo |
| Detalhes | Ventilação | `Vent` | grade de fendas |
| Detalhes | Textura | `Dots` | grade de pontos |

### Aba Avaliar

![Barra Avaliar](capturas/interface-barra-evaluate.png)

Tabela: Botões da aba Avaliar

| Grupo | Botão | Ícone | O que faz |
|---|---|---|---|
| Avaliar | Espessura | `Thickness` | mede a menor espessura de parede e marca regiões finas no 3D |
| Impressão | Verificar | `Checklist` | balanços, detalhes pequenos, folgas e interferências |
| Exibição | Arame | `Wireframe` | alterna o 3D em arame |
| Exibição | Projeções | `Projection` | mostra as formas de uma vista nas outras |
| Exibição | Enquadrar | `Fit` | enquadra tudo nas vistas |

### Aba Imprimir

![Barra Imprimir](capturas/interface-barra-print.png)

Tabela: Botões da aba Imprimir

| Grupo | Botão | Ícone | O que faz |
|---|---|---|---|
| Exportar | STL | `ExportStl` | grava o STL |
| Exportar | 3MF | `Export3mf` | grava o 3MF com cor |
| Projeto | Salvar | `Save` | salva o projeto (pergunta antes de substituir um arquivo que já existe) |
| Projeto | Abrir | `Open` | abre um projeto |

### A barra em três larguras de janela

Cada imagem empilha a barra das seis abas na ordem Componentes, Caixa, Esboço, Recursos, Avaliar e Imprimir. A 1000 px a barra da aba Caixa não cabe inteira e rola na horizontal (o botão Montagem fica fora da vista); a partir de 1366 px todos os botões aparecem.

![Barras a 1000 px de largura](capturas/interface-larguras-1000.png)

![Barras a 1366 px de largura](capturas/interface-larguras-1366.png)

![Barras a 1920 px de largura](capturas/interface-larguras-1920.png)

## 5. Catálogo de ícones

Todos os ícones do programa (49), cada ação com um desenho só dela, desenhados com traços simples (coordenadas de 0 a 1, redimensionáveis). Cor normal = texto; selecionado = azul de destaque; indisponível = cinza.

![Catálogo de ícones](capturas/interface-icones.png)

Tabela: Onde cada ícone aparece

| Ícone | Onde aparece |
|---|---|
| `Select` | ferramenta Selecionar |
| `Rect` | ferramenta Retângulo; tile "Caixa" do painel Formas |
| `Circle` | ferramenta Círculo; tile "Cilindro" |
| `Slot` | ferramenta Ranhura; tile "Ranhura" |
| `Polygon` | ferramenta Polígono; tiles "Hexágono" e "Polígono" do painel Formas |
| `Triangle` | tile "Triângulo" do painel Formas |
| `Polyline` | ferramenta Polilinha |
| `Guide` | ferramenta Construção |
| `Base` | extrusão Base |
| `Join` | extrusão Saliência |
| `Cut` | extrusão Corte |
| `Rotate` | Girar 90° (forma) e Girar em X, Y, Z (objetos) |
| `Delete` | Excluir (formas e objetos) |
| `Undo` | Desfazer (região 2) |
| `Redo` | Refazer (região 2) |
| `Save` | Salvar (região 2 e aba Imprimir) |
| `Open` | Abrir projeto: no acesso rápido do topo (seletor de arquivos, em qualquer aba) e na aba Imprimir (abre o caminho digitado) |
| `HoleOnFace` | Furo/corte na face |
| `Text` | acabamento de texto |
| `Vent` | acabamento de ventilação |
| `Dots` | acabamento de textura |
| `Screw` | Fixação (parafuso visto de lado) |
| `Box` | peça ativa Caixa (caixa aberta) |
| `Lid` | peça ativa Tampa |
| `Mark` | Marcar tudo (caixa de seleção marcada) |
| `Assembly` | Montagem |
| `Chip` | Moldes |
| `Library` | Biblioteca |
| `Thickness` | Espessura |
| `Wireframe` | Arame |
| `Projection` | Projeções |
| `Fit` | Enquadrar (todas as vistas) |
| `ExportStl` | Exportar STL |
| `Duplicate` | duplicar objeto 3D |
| `Floor` | assentar objeto no plano |
| `Object` | Objetos 3D (malha facetada) |
| `Hinge` | Dobradiça |
| `Ear` | Orelhas |
| `Corner` | reforço de Cantos |
| `Checklist` | Verificar (lista com vistos) |
| `AllChips` | "Todos" (volta a incluir todos os componentes) |
| `FocusChip` | "Só este" (caixa só em volta de um componente) |
| `NewBox` | Nova caixa (caixa com sinal de mais) |
| `NewLid` | Nova tampa (tampa com sinal de mais) |
| `RemoveBox` | Remover caixa gerada (caixa com X) |
| `RemoveScrews` | Remover parafusos (parafuso com X) |
| `FreeScrew` | parafuso Livre (alvo que marca a posição) |
| `Export3mf` | Exportar 3MF |
| `FitSel` | Enquadrar a seleção (painel de objetos) |

## 6. Painel lateral esquerdo (região 4)

De cima para baixo:

1. **Árvore de recursos** (sempre visível). Cada linha é clicável (clicar de novo no selecionado tira a seleção):
   - **Componentes (n):** lista com duas caixas por linha (visível e "na caixa") e o nome; clicar seleciona o componente.
   - **Caixa (peça ativa):** os esboços por vista (Superior, Frontal, Lateral) com cada forma e seu tipo (Base, Corte, Une); recursos agrupados (texto, ventilação, postes) aparecem como um item só; "Gerado automaticamente" reúne as formas da caixa.
   - **Tampa** e **Linhas de construção** (quando existem).
2. **Propriedades** da seleção (quando há): tipo (Base, Saliência, Corte), "Oca (só a parede)" com espessura, camada, profundidade (cego), posição e medidas, raio ou chanfro, girar, excluir, copiar e espelhar. Com várias formas selecionadas, um aviso azul diz que as ações valem para todas.
3. **Conteúdo da aba lateral**, que acompanha a aba da barra:
   - Esboço: **Camadas** (Ver, Trava, camada ativa, nova, excluir, "Selecionar formas da camada"), parâmetros do esboço (largura da ranhura, lados, parede da polilinha, snap) e ajuda de mouse e teclado;
   - Componentes: busca na biblioteca Fritzing, abrir `.fzz` e `.kicad_pcb`, moldes (contorno da placa, conectores, furos) e objetos 3D;
   - Caixa: paredes e folgas, parafusos, recortes de conectores, dobradiça, orelhas, reforços e encaixes;
   - Recursos: estilos prontos de texto, ventilação e textura, aparência do 3D;
   - Imprimir: perfil da impressora, verificação, exportar e projeto.

## 7. Faixa de fluxo, barra de vistas e dica (regiões 5, 6 e 7)

**Faixa de fluxo.** Quatro etapas com círculos numerados: 1 Componentes, 2 Caixa, 3 Detalhes (opcional), 4 Imprimir. Círculo azul = etapa atual; círculo verde com marca = concluída; cinza = pendente. O estado vem só do modelo (função `flow::etapas`): sem componentes na caixa nenhuma etapa aparece concluída, e Detalhes só conta depois que a caixa foi gerada. Clicar numa etapa abre a aba correspondente (clicar de novo recolhe a barra). O botão **Próximo: ...** à direita executa a próxima ação sugerida.

**Barra de vistas.**
- **Superior, 3D, Frontal, Lateral:** clique mostra só aquela vista (tecla 1 a 4); clicar de novo volta ao layout. Arrastar o botão para a borda de outra vista encaixa a vista ali; soltar no centro troca as duas de lugar.
- **Layout:** Grade 2×2, Em colunas, 3D grande e a lista de vistas visíveis.
- **Perspectiva:** 10 câmeras prontas para o 3D (4 isométricas, de cima, de baixo, frente, trás, direita, esquerda).
- **Legenda:** as cores das formas.
- **Todas:** volta a mostrar todas as vistas (tecla 0).

**Faixa de dica.** Nome da ferramenta em azul e negrito, a instrução, o progresso ("2 pontos marcados"), o que o Esc faz agora e, quando você digita, o texto do comando em fonte monoespaçada. Durante comandos de edição (M, CO, MI...), mostra o passo atual.

## 8. Área das vistas (região 8)

![Vistas 2D e 3D](capturas/esboco-tres-vistas.png)

Quatro painéis em mosaico: Superior e Frontal e Lateral (2D) e o 3D. Cada painel tem o nome no canto superior esquerdo e uma moldura cinza.

**Vistas 2D.**
- Grade com passo automático e eixos coloridos; coordenadas do mouse no canto inferior esquerdo (`x, y mm`).
- Formas coloridas pelo tipo; a selecionada fica amarela com alças quadradas brancas nos cantos e meios.
- Formas ocas mostram o contorno interno tracejado; camadas travadas aparecem apagadas.
- Projeções das formas das outras vistas em linhas finas; linhas de construção tracejadas em ciano.
- Marcador de snap ao aproximar o mouse de pontos notáveis: quadrado = ponto final, triângulo = ponto médio, círculo = centro, losango = quadrante, X = interseção, ângulo reto = perpendicular. O nome do tipo aparece ao lado.
- Caixa **Dimensões (vista)** no canto inferior esquerdo, com largura e altura editáveis da forma selecionada.
- Roda do mouse dá zoom no ponto sob o cursor; botão do meio ou direito arrasta a vista; duplo clique no botão do meio enquadra tudo.
- Botão direito abre o menu da forma sob o mouse (duplicar, girar 90°, propriedades, excluir; para um componente: propriedades, duplicar, caixa só em volta dele, visível).

**Vista 3D.** Título "3D · nome da perspectiva", medidas `L × P × A mm` e volume em cm³ embaixo à esquerda e a dica "arrastar orbita · Shift move · roda zoom" embaixo à direita. Arrastar gira a câmera; Shift ou botão do meio move; a roda aproxima. Quando não há nada, um cartão convida a começar pela aba Componentes.

**Mosaico.** As divisórias entre as vistas arrastam; as que estão alinhadas se movem juntas; o quadradinho no cruzamento move as duas direções; Alt move só uma; botão direito ou duplo clique devolve ao padrão. A linha azul mostra o que vai se mover.

## 9. Painel Formas (região 9)

Aparece nas abas Esboço e Recursos (botão **Formas** liga e desliga). Mostra os três tipos de extrusão (**Base, Saliência, Corte**), os ladrilhos de formas prontas (Caixa, Cilindro, Ranhura, Hexágono, Triângulo, Polígono) e o **Tamanho** (L, A e profundidade). Clique num ladrilho e depois numa vista ou face do 3D, ou arraste o ladrilho até lá.

## 10. Barra de status (região 10)

À esquerda, a última mensagem (some para a dica da ferramenta depois de 12 s); durante tarefas em segundo plano aparece um indicador giratório, o nome da tarefa, o tempo e o botão **Cancelar**. À direita, em azul: `Ferramenta · Peça ativa · Snap · 3D` (o desenhista usado, por exemplo "CPU (z-buffer)").

## 11. Janelas, avisos e menus

- **Aviso flutuante:** a mensagem de status aparece por 4 s no centro, embaixo da área das vistas, e some com um esmaecer.
- **Ajuda rápida (F1 ou "? Ajuda"):** roteiro de uso, atalhos, comandos digitados, mouse e áreas da tela; Esc fecha.
- **Substituir arquivo?:** pergunta antes de salvar ou exportar por cima de um arquivo existente (Substituir, Cancelar ou Esc).
- **Recuperar trabalho:** ao abrir, se sobrou um autosave de uma sessão que não foi salva, oferece Recuperar ou Descartar.
- **Menus:** Layout, Perspectiva e Legenda (barra de vistas); menu de botão direito nas vistas.

## 12. Teclado e comandos

Atalhos de uma tecla e comandos digitados (REC, C, L, SL, POL, XL, M, CO, MI, O, F, CHA, TR, EX, ZE, ZW, U, DEL, OS, ISO...) estão na Ajuda (F1) e em `FUNCIONALIDADES.md`. Medidas digitadas com um desenho em andamento: `40,20` (também `40;20` e `40x20`), `15`, `10<45`, `D 12`. A vírgula separa os dois valores (largura e altura); o separador decimal é o ponto (`40.5`). Antes do Enter, a faixa de dicas mostra **Lido como:** com a interpretação (por exemplo, `40,5` aparece como "40 × 5 mm" num retângulo, "raio 12 mm" num círculo, "30 mm a 45°" numa linha), para que ninguém crie uma forma errada por engano.

## Manutenção deste documento

- As imagens `interface-*.png` e as telas citadas são geradas por `scripts/capturas.sh`, desenhadas fora da tela (sem abrir janela e sem usar teclado nem mouse).
- O teste `documento_da_interface_cobre_os_icones_e_as_imagens` exige que todo ícone esteja descrito aqui e que toda imagem citada exista.
- O gerador do mapa confere o layout: se as regiões mudarem de lugar, ele falha e pede para atualizar os números do mapa e a seção 2.
- A versão em PDF é `docs/INTERFACE.pdf`, gerada por `scripts/gerar_pdf_interface.py`.

## Considerações finais

A interface foi organizada para que o fluxo de trabalho (componentes, caixa, detalhes e impressão) fique à vista sem impedir o uso livre. Os mecanismos de verificação automática (testes que conferem o layout e a cobertura dos ícones) mantêm este documento fiel ao programa. Os recursos ainda por implementar, como a internacionalização e a acessibilidade da interface, constam do roteiro do projeto (`ROADMAP.md`).

## Referências

ASSOCIAÇÃO BRASILEIRA DE NORMAS TÉCNICAS. **ABNT NBR 14724**: informação e documentação: trabalhos acadêmicos: apresentação. Rio de Janeiro: ABNT, 2011.

EGUI. **egui**: an easy-to-use immediate mode GUI in Rust. 2026. Disponível em: https://github.com/emilk/egui. Acesso em: 8 dez. 2026.

MODELADOR 3D. **Funcionalidades**: capturas e descrição de cada recurso (docs/FUNCIONALIDADES.md). Brasil: Projeto Modelador 3D, 2026.

MODELADOR 3D. **Requisitos funcionais e não funcionais**: situação, histórico e próximos passos (docs/REQUISITOS.md). Brasil: Projeto Modelador 3D, 2026.

THE RUST PROJECT. **The Rust programming language**. 2026. Disponível em: https://www.rust-lang.org. Acesso em: 8 dez. 2026.
