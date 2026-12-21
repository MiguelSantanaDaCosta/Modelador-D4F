# Modelador 3D para IoT

Aplicativo Rust local para desenhar caixas e suportes em mm, usando três vistas
2D e uma vista 3D sincronizada.

## Executar

```sh
cd ~/Projetos/rust/modelador3d
cargo run --release
```

O arquivo `.cargo/config.toml` fixa `GIT_CONFIG_GLOBAL=/dev/null` na compilação.
A dependência nativa (Manifold) baixa o código com `git clone`; com a
configuração global do Git (URLs reescritas para SSH) isso trava, e qualquer
diferença de ambiente entre duas execuções do cargo recompila todo o C++. Com a
variável fixada, `cargo run --release` funciona do mesmo jeito em qualquer
terminal e reaproveita o cache.
A dependência nativa requer CMake e compilador C++, **ou** as bibliotecas já
prontas do Manifold: veja [`docs/BUILD.md`](docs/BUILD.md) (`scripts/build-prebuilt.sh`).

## Fluxo rápido: projeto Fritzing → caixa

O painel segue três passos: **1 Componentes → 2 Caixa → 3 Imprimir**.

1. Abra **1 Componentes**, aguarde a indexação e informe o caminho de um `.fzz`
   (ou arraste o arquivo para a janela). Marque **Gerar a caixa ao redor
   automaticamente** e importe.
3. Pesquise peças para ver **Aparência** e **Esquema elétrico** antes de
   adicionar. Clique numa prévia para ampliar e navegar entre as vistas da peça.
4. Em **Moldes**, confira as dimensões e alturas dos componentes.
5. Em **2 Caixa**, ajuste paredes, folgas, suportes, parafusos e encaixes.
6. Ative **Ver caixa e tampa montadas** para conferir a montagem. A separação
   pode ficar em zero ou abrir a tampa para inspeção.
7. Em **2 Caixa**, use **Peça ativa: Caixa / Tampa** para escolher qual desenho
   recebe os recortes manuais e a exportação. **Gerar caixa** / **Gerar tampa**
   regeneram a peça correspondente. Em **3 Imprimir**, exporte cada peça para
   STL ou 3MF com nomes diferentes. A tampa é virada para imprimir com o lado
   plano na mesa.

A biblioteca preparada neste computador fica em
`~/.local/share/modelador3d/fritzing-parts`.
Exemplos ficam em `~/.local/share/modelador3d/exemplos/sketches/core/`.
É possível indexar outra pasta do `fritzing-parts` pela interface. Pacotes
`.fzpz` importados são guardados em `packages/` dessa pasta.

As prévias usam os SVGs `breadboard/`, `schematic/`, `icon/` e `pcb/` da
biblioteca. Se a pasta tiver só os SVGs de PCB, a interface mostra a pegada como
alternativa e avisa que não há imagem de aparência ou esquema.

## Escolher componentes

- A busca aceita nome, tag, família e pacote. O primeiro resultado já aparece
  com prévia; clique em outro para comparar.
- **Adicionar ao projeto** usa a altura informada no campo **Altura**. O valor
  começa estimado e fica marcado como tal até você conferir a peça física.
- Arraste a linha do resultado ou o texto “Arraste para uma vista” para qualquer
  vista 2D ou para uma face 3D. A peça entra centrada no ponto onde foi solta.
- Também é possível arrastar um `.fzz` para a janela para importar o projeto e
  um `.fzpz` para acrescentar a peça à biblioteca.
- **Moldes** oferece componentes prontos, um componente em branco e importação
  de STL. O texto “Arraste o componente” coloca o item escolhido na biblioteca.
- Selecione **Selecionar / mover** para reposicionar.
- Nas abas **Moldes** e **Fritzing**, a seleção prioriza componentes mesmo dentro
  da caixa. No 3D, eles se movem no plano horizontal; as alturas são editáveis
  pelo painel e nas vistas frontal/lateral.

## Recursos mecânicos

Na aba **Caixa**, escolha parafuso em mm (M2, M2.5, M3, M4 ou diâmetro livre),
tipo de furo e dimensões. Há postes, furos passantes, rebaixos de cabeça,
nervuras, ganchos em L, pinos e alojamentos de encaixe.

Arraste o recurso para uma vista ou ative **Colocar com o mouse**. No 3D,
a face clicada define a orientação/profundidade. No 2D, use as cotas do painel.
Um poste e seu furo formam um grupo: mover, copiar, espelhar e excluir preservam
o conjunto. A opção “Gancho flexível” do gerador cria fendas na borda da tampa
e rebaixos correspondentes na caixa.

Ao **regenerar**, as formas automáticas são recalculadas. Para ajustes manuais
dessas formas, desative a atualização automática; cópias são formas manuais.

## Saídas e janelas

A seção **Saídas e janelas prontas** traz HDMI, USB-A/B/C, mini/micro USB,
RJ45, jack, slots de sensor e janela de tela. Arraste um ícone para uma vista
2D ou para uma parede no 3D; o recorte cego entra na peça ativa e usa as
medidas nominais do perfil (editáveis depois nas propriedades da forma).

Nos conectores dos moldes, o perfil **Automático** é descoberto pelo nome
(“micro-USB”, “HDMI”, “Janela do display”...) e o recorte automático usa a
medida real do conector, com a margem configurada. Um conector de display
voltado para cima abre a janela na tampa; a paleta também permite desenhá-la
manualmente.

## Projeções entre vistas

Na aba **Desenho**, a opção **Linhas-guia das outras vistas** mostra as formas
manuais das demais vistas em linha fina. A projeção da forma selecionada ou sob
o mouse fica em negrito, e o snap adere às bordas das guias. Formas geradas
automaticamente pela caixa/tampa não entram. Desligue a opção para limpar as
vistas; o snap volta a usar só pontos e a grade.

## Verificação de impressão

Na aba **Imprimir** (ou pelo botão **Verificar** da aba Avaliar), **Verificar
tudo** analisa o sólido atual:

- **Balanços sem apoio:** partes inclinadas além de 45° da vertical e pontes com
  vão maior que 10 mm. Cada região aparece como um círculo laranja na vista 3D
  (opção "Marcar balanços no 3D"). Pontes curtas e o fundo apoiado na mesa não
  contam.
- **Detalhes pequenos:** furos, fendas e pinos menores que o limite do bico
  (2 larguras de linha, nunca menos de 1 mm). Recursos como um texto aparecem
  agrupados ("Texto "ECHOES": 55 traços de até 0,86 mm").
- **Folgas:** a folga do encaixe da tampa e a da dobradiça contra a faixa
  recomendada para o perfil.
- **Interferência:** o volume em que a caixa e a tampa montadas se sobrepõem
  (deve ser zero).
- **Espessura de parede:** a análise de espessura roda junto.
- **Orientação:** as seis faces são comparadas (menos apoio primeiro, depois mais
  contato com a mesa). A face escolhida em **Face na mesa** vale na exportação:
  o STL/3MF sai girado e apoiado em Z = 0. **Aplicar** adota a sugestão quando
  ela é claramente melhor. A opção "Automática" mantém o comportamento antigo
  (tampa virada).

O 3MF leva a cor da aparência como material base (`displaycolor`), que
visualizadores padrão mostram; o Bambu Studio pode preferir o filamento
escolhido nele. A caixa "Incluir a cor da aparência no 3MF" desliga isso.

## Escolher arquivos

Os botões **Escolher arquivo…** (modelo 3D e STL de molde), **Escolher projeto…**
(.fzz), **Escolher peça…** (.fzpz), **Escolher pasta…** (biblioteca do Fritzing),
**Abrir…** e **Salvar como…** (projeto) abrem o gerenciador de arquivos do
sistema e, ao escolher, já importam. A janela abre à parte, sem travar o
aplicativo. No Linux usa o portal `xdg-desktop-portal` (no Hyprland, instale
`xdg-desktop-portal-gtk`). Os campos de caminho continuam valendo para colar um
caminho, e arrastar um arquivo para a janela também funciona.

## Objetos 3D importados

Na aba **Componentes → Objetos 3D** (ou arrastando o arquivo para a janela) dá
para importar modelos **STL**, **OBJ** e **FreeCAD (.FCStd)**. Cada arquivo vira um objeto com
posição, rotação e escala; eles convivem com a caixa gerada e os moldes
continuam sendo só referência.

- **Arquivos do FreeCAD (.FCStd):** o programa lê o formato por conta própria,
  sem precisar do FreeCAD instalado: abre o zip, lê o `Document.xml` e o BREP do
  OpenCASCADE de cada objeto **visível** e gera a malha (arestas amostradas uma
  vez e compartilhadas entre as faces, faces triangularizadas com restrições, malha
  reparada). Cada peça vira um objeto, na posição relativa do arquivo, com o
  nome (rótulo) do FreeCAD. O campo **Tolerância** da seção Importar (padrão
  0,1 mm) controla a finura: menor = mais triângulos e mais fiel. O projeto
  guarda a peça e a tolerância e relê o `.FCStd` ao abrir. Medido contra o
  FreeCAD em arquivos reais: volumes entre 0,02% e 2% abaixo do exato com 0,1 mm
  (a malha é um polígono inscrito), com as abertas avisadas na importação
  (furos e combinações podem falhar nelas). Antes de reparar, o importador
  solda vértices quase coincidentes (até 5% da tolerância), o que fecha quinas
  em que duas faces chegam à mesma borda por caminhos numéricos diferentes.
  Montagens também são lidas: a hierarquia de `App::Part`/`Body` posiciona os
  filhos, e `App::Link` interno ou para outro `.FCStd` aplica posição, escala
  (uniforme ou vetorial), reflexão e `LinkTransform`; cada instância mantém o
  próprio nome, e o Body não duplica a operação final. A visibilidade do
  `GuiDocument.xml` complementa a do documento. Nos arquivos de validação,
  `modelo3d_cachorro.FCStd` fecha as 42 peças e `Montagem.FCStd` fecha as
  37 (inclusive a cópia `Scale`, 8×, depois de descartar triângulos de área
  zero e projetar as curvas planas direto do 3D). Arrays (`ElementCount`/
  `ElementList`) viram uma instância por elemento, e links com `Sub` importam
  só as faces indicadas (`Face1`, `Face2`, ...); subelementos que não sejam
  faces são recusados com aviso. Ficam de fora por enquanto: B-splines
  periódicas e BREP com malha embutida. Esboços e objetos ocultos são
  ignorados.
- **Seleção:** clique no 3D ou na árvore; Ctrl+clique soma ou remove; "Todos".
  Mover (arrastando, setas ou números), girar 90°, escalar e assentar no plano
  valem para o conjunto selecionado. Ctrl+D duplica, Del exclui.
- **Edição não destrutiva:** o objeto guarda a malha original e uma lista de
  operações. Com a ferramenta **Corte 3D**, clicar na face do objeto faz um
  furo, janela, slot ou saída de porta (USB, HDMI, RJ45...); também há corte por
  plano (X, Y ou Z). Cada operação pode ser ajustada (profundidade, posição),
  reordenada ou removida. Exige malha fechada.
- **Pré-visualização do furo:** com o Corte 3D, passar o mouse numa face do
  objeto mostra o contorno exato do furo no plano da face (também com o objeto
  girado) e uma linha com a profundidade para dentro.
- **Caixa × objeto:** o painel **Caixa e objetos** mostra, por objeto, o volume
  que invade a caixa, a sombra vista de cima (área e perímetro) e deixa
  escolher: manter separados, a caixa fura o objeto, o objeto fura a caixa ou
  fundir. A caixa tem posição própria (números, ou "Arrastar a caixa no 3D") e
  seus componentes a acompanham.
- **Exportação:** em **Imprimir → O que exportar e verificar**: só a caixa
  (como sempre), a caixa combinada com os objetos, ou só os objetos
  (selecionados, ou todos). O 3MF leva uma peça por objeto, cada uma com sua cor;
  o STL junta tudo numa malha. A face na mesa gira o conjunto inteiro. Na
  combinação a caixa sai montada (sem virar a tampa nem compensar escala), e
  objetos que invadem a caixa em modo Manter geram um aviso, porque as peças se
  interpenetrariam na impressão.
- **Verificação:** *Verificar tudo* analisa o mesmo conjunto que será exportado
  (balanços, detalhes pequenos, folgas, orientação). A análise de espessura
  continua só na caixa.

## Espessura de parede

Na aba **Imprimir**, defina a espessura **Mínimo** e clique em **Analisar**. O
programa lança um raio para dentro do material em até 3000 pontos da superfície
e mede a distância até a face oposta. O resultado mostra a menor espessura e
quantas regiões ficam abaixo do mínimo; elas aparecem como pontos laranja e
vermelhos na vista 3D (mais vermelho = mais fino). A marcação some quando o
sólido muda, e é preciso analisar de novo. É uma amostragem: detalhes menores
que o espaçamento entre pontos podem passar despercebidos.

## Caixa em volta dos componentes escolhidos

Na árvore de recursos cada componente tem duas caixas de seleção: **visível** e
**na caixa**. A caixa e a tampa são moldadas só em volta dos componentes
marcados como "na caixa"; os outros continuam visíveis, em cinza-azulado, mas
ficam de fora: não entram nas medidas, nos recortes de conectores nem nos
suportes. No grupo **Em volta de** da aba Caixa, **Só este** deixa só o
componente selecionado dentro da caixa e **Todos** marca todos de novo, ambos
regerando a caixa e com desfazer. Se nenhum componente estiver marcado, o
programa avisa em vez de gerar.

## Suportes e componentes

Os suportes sob as placas (postes nos furos de fixação e nervuras) e os
parafusos da tampa nunca entram dentro de outro componente. Quando uma coluna
de suporte cairia dentro de um componente que está mais embaixo (por exemplo um
display sobreposto a uma placa em outra altura), esse suporte é dispensado e a
barra de status avisa quantos foram ignorados. Se o componente de cima ficar sem
apoio, mude a altura ou a posição dele na aba Moldes. Os testes verificam, nos
44 projetos de exemplo do Fritzing, que a caixa não invade nenhum componente.

## Parafusos livres da tampa

Além dos postes dos 4 cantos, a tampa pode ser parafusada em qualquer posição:
na aba **Caixa**, escolha **Livre** (grupo Parafusos da tampa) e clique na vista
Superior (ou numa face do 3D). Cada clique cria um poste com furo piloto na
caixa e o furo passante com rebaixo na tampa. As posições aparecem como círculos
na vista Superior, podem ser editadas ou removidas na lista da seção Parafusos
do painel e são trazidas para dentro da cavidade se ficarem fora. **Remover parafusos**
remove os parafusos livres. Dá para desligar os postes de canto e usar só os seus.

## Dobradiça

Na seção **Dobradiça** (aba Caixa) ou pelo botão **Dobradiça** da barra, a caixa
e a tampa ganham uma dobradiça de pino atrás da parede traseira: dois apoios
com furo cego na caixa e, na tampa, um nó cilíndrico com o pino. Ajuste o
diâmetro do pino, a folga entre as peças que se movem e a largura máxima. A
tampa gira até 90° sem bater (os testes giram a tampa de 0° a 90° contra a
caixa). Monte flexionando levemente os apoios. Postes de parafuso muito perto
da parede de trás deixam de ser gerados, porque a borda da tampa bateria neles
ao girar; parafuse a tampa pela frente. Em caixas estreitas demais a seção avisa
e a dobradiça não é gerada.

## Reforços de canto

Na seção **Reforços de canto** (aba Caixa) ou pelo botão **Cantos** da barra,
os 4 cantos internos da caixa recebem cotovelos triangulares que reforçam as
paredes. Ajuste o cateto e a altura. O programa reduz sozinho o tamanho para
não tocar nos componentes (um canto tomado por um componente fica sem reforço)
e a altura para não bater na borda de encaixe da tampa.

## Orelhas de fixação

Na seção **Orelhas de fixação** (aba Caixa) ou pelo botão **Orelhas** da barra,
a caixa ganha abas com furo na base, para ser parafusada numa parede ou
superfície. Escolha 2 orelhas (uma em cada lado menor) ou 4 (duas por lado,
perto dos cantos; em caixas estreitas vira uma por lado) e ajuste saída,
largura, espessura e diâmetro do furo. A largura total da peça aumenta pela
saída das abas, e a checagem de mesa da impressora já considera isso.

## Fluxo guiado e retorno das ferramentas

Acima das vistas fica a faixa de **etapas**: Componentes, Caixa, Detalhes
(opcional) e Imprimir. Cada etapa mostra uma marca quando foi cumprida e a
próxima obrigatória fica destacada, com o botão **Próximo** que executa o passo
(adicionar componentes, gerar caixa e tampa, analisar e exportar). Clicar numa
etapa abre a aba correspondente: o acesso continua livre. Imprimir só conta
como feito para o sólido atual; mudou o desenho, falta exportar de novo.

Logo abaixo, a **dica da ferramenta ativa** diz o que fazer (por exemplo "Arraste
na vista para desenhar um retângulo") e o que o Esc faz agora. O **Esc**
cancela o desenho em andamento; sem desenho, volta a Selecionar; com Selecionar,
limpa a seleção. O cursor vira cruz nas ferramentas de desenho. O resultado de
cada ação aparece num **aviso flutuante** por alguns segundos, e uma mensagem
velha da barra de status dá lugar à dica da ferramenta.

## Edição direta nas vistas

Com **Selecionar**, as formas simples (retângulo, círculo e ranhura) mostram
**alças brancas**: arraste um canto ou lado do retângulo, um ponto do círculo ou
uma ponta/lado da ranhura para redimensionar; o canto oposto (ou o centro) fica
parado e a barra de status mostra a medida. Recursos agrupados (texto,
ventilação) e peças geradas pela caixa não têm alças.

- **Botão direito** (sem arrastar) seleciona o que está sob o mouse e abre um
  menu: duplicar, girar, propriedades e excluir (formas); propriedades,
  duplicar, moldar a caixa só em volta dele e visibilidade (componentes);
  enquadrar tudo no vazio. Arrastar com o botão direito continua deslocando a
  vista.
- **Ctrl+D** duplica a seleção (forma, recurso, componente ou linha de
  construção) um pouco ao lado e seleciona a cópia.
- **Setas** movem a seleção pelo passo do snap (1 mm sem snap); **Shift** usa
  passo ×10. Várias setas seguidas viram um só passo de desfazer. Componentes
  andam como vistos de cima (direita = +X, cima = −Z).
- **Duplo clique** numa forma abre as propriedades dela; num componente, as
  propriedades do componente.

## Ajuda rápida

Pressione **F1** (ou o botão **Ajuda** no topo) para abrir a ajuda: roteiro de
uso em cinco passos, atalhos de teclado, uso do mouse nas vistas 2D e no 3D e uma
descrição de cada área da tela. **Esc** ou F1 de novo fecham. Os botões da barra
de comandos também mostram dicas com os atalhos ao passar o mouse.

## Barra de comandos

O topo da janela tem abas no estilo dos CADs tradicionais: **Esboço**,
**Recursos**, **Caixa**, **Componentes**, **Avaliar** e **Imprimir**. Cada aba
mostra botões grandes com ícone e rótulo, agrupados por assunto (ferramentas de
esboço, operação das novas formas, cortes e furos, acabamentos, gerar caixa e
tampa, exportar...). A aba escolhida também abre o painel lateral
correspondente. No canto direito ficam salvar, desfazer e refazer; a barra
inferior mostra a mensagem atual, a ferramenta, a peça ativa e o snap. Em janelas
estreitas a faixa de comandos rola na horizontal.

## Painel de formas

O painel direito (botão **Formas** no topo, para mostrar ou ocultar) reúne o que
dá para colocar no projeto sem desenhar:

- **Formas prontas**: Caixa, Cilindro, Ranhura, Hexágono, Triângulo e Polígono.
  Clique numa forma e depois numa vista (ou numa face do 3D), ou arraste a forma
  até lá. Escolha **Base**, **Saliência** ou **Corte** e o tamanho no próprio
  painel. Numa face do 3D, Corte faz um furo, Saliência faz um relevo (a
  profundidade/altura fica no painel) e Base vira Saliência.
- Saídas prontas (USB, HDMI, RJ45...) e componentes da biblioteca continuam nas
  abas **Caixa** e **Componentes**; o painel de formas não os repete.
- Ao selecionar uma forma simples (retângulo, círculo ou ranhura), uma **caixa
  de dimensões** aparece na parte de baixo das vistas para editar largura e
  altura (ou diâmetro) mantendo o centro; Ctrl+Z desfaz.

## Árvore de recursos e propriedades

O painel esquerdo começa pela **árvore de recursos**: Componentes (com caixa de
seleção para mostrar ou ocultar), Caixa e Tampa com os esboços de cada vista e
as linhas de construção. Só o que é seu aparece na lista: recursos com várias
formas (texto, ventilação, furos) viram uma linha com o nome, como `Texto
"ECHOES" · 55 formas`, e as peças geradas pela caixa ficam num item recolhido,
**Gerado automaticamente**. Clicar num item o seleciona nas vistas; numa peça
inativa, **Ativar esta peça** troca a peça ativa. Abaixo ficam as
**Propriedades** da seleção e as configurações da aba escolhida na barra. Uma
peça gerada pela caixa avisa que as medidas se mudam na aba Caixa (com a opção
**Editar mesmo assim**); um recurso agrupado mostra só o que vale para o
conjunto (excluir, copiar e espelhar) e não pode ser girado forma a forma.

Termos usados: **Base extrudada**, **Saliência extrudada** e **Corte
extrudado** (antes Base, Une e Corta), **Ranhura** (slot), **Polilinha**,
**Linha de construção** (linha-guia), **Fixação** (poste, furo de parafuso e
encaixe) e **Furo/corte** na face.

## Painéis das vistas

A barra **Vistas** controla Superior, Frontal, Lateral e 3D:

- Clique no nome para ver só aquela vista (teclas 1–4); **Todas** ou a tecla 0
  voltam ao layout.
- Arraste o nome para cima de outra vista: soltar numa borda **encaixa** a vista
  ali (esquerda, direita, topo ou base); soltar no centro **troca** as duas de
  lugar. A zona de encaixe fica realçada em azul.
- O menu **Layout** tem **Vistas visíveis** para ocultar ou mostrar cada vista
  (sempre sobra uma); o nome enfraquecido na barra volta com um clique.
- **Legenda** mostra o que cada cor das vistas significa. Os rótulos de
  profundidade (cego/une) só aparecem na forma selecionada ou sob o mouse.
- Arraste as divisórias para redimensionar; duplo clique restaura 50/50.
- **Layout** oferece Grade 2×2, Em colunas e 3D grande.

## Acabamentos

A aba **Acabamentos** aplica detalhes numa face da peça ativa. Escolha um
estilo pronto (texto gravado, título em relevo, ventilação horizontal, grade
vertical, textura de pontos) ou ajuste:

- **Texto**: fonte de pixels própria (A–Z, números e `- _ . : + / ! ?`), altura
  em mm, gravado (corta) ou em relevo (une). Em faces voltadas para trás ou para
  baixo o texto é espelhado para ler certo vista de fora.
- **Ventilação**: grade de fendas (colunas, linhas, comprimento, largura,
  passo, horizontal ou vertical). Use profundidade maior que a parede.
- **Textura de pontos**: grade de furos ou pinos pequenos.
- **Aparência no 3D**: cor (prontas ou livre) e textura procedural (granulado,
  escovado, quadriculado) com tamanho e contraste. É só visual: não altera a
  malha nem o STL, e fica salva no projeto.
- **Bordas**: estilos prontos (**Reto**, **Suave**, **Redondo**, **Muito
  redondo**) ou ajuste manual do raio dos cantos (vertical) e do raio das
  arestas, com opção de chanfro. O fundo da caixa e o topo da tampa são
  arredondados e a emenda entre as duas peças fica reta. O raio do fundo vai até
  onde a curva externa não atravessa o canto interno da cavidade (cerca de 3,9 mm
  com paredes de 2 mm; mais com paredes mais grossas, como no estilo Muito
  redondo, que usa 3 mm). O painel mostra o raio realmente aplicado e avisa
  quando algo foi limitado pela espessura.

Depois clique em **Colocar na face (clicar no 3D)**, passe o mouse sobre a face
para ver o contorno e clique. O acabamento vira formas comuns agrupadas (entram
no STL; Ctrl+Z desfaz) e pode ser movido ou apagado como qualquer grupo.

## Marcar na caixa

Na aba **Moldes**, escolha um componente. Em **Marcar na caixa** ligue ou
desligue por grupo: **Portas**, **Telas** e **Parafusos** (cada conector também
tem sua caixa de seleção). Portas e telas viram recortes na parede ou na tampa;
parafusos viram suporte com furo piloto, ou um furo cego no piso quando a
placa já encosta no fundo. **Marcar na caixa e na tampa** gera as duas peças
com o que está marcado; com a atualização automática ligada, mudar uma marca já
refaz a caixa.

## Ferramentas de desenho

Na aba **Desenho**, além de retângulo, círculo e polígono livre:

- **Slot / oblongo**: arraste entre os centros das pontas; a largura vem do
  campo **Slot** e o comprimento inclui as pontas redondas. O painel permite
  editar centro, comprimento, largura e ângulo.
- **Polígono regular**: arraste do centro até um vértice; o número de lados vem
  do campo **Lados**.
- **Linha-guia avulsa**: arraste para criar uma anotação tracejada. Ela não
  entra no sólido nem na exportação, mas serve de snap; selecione e use Del para
  apagar. Ctrl+Z desfaz.
- **Corte na face (clicar no 3D)**: escolha furo redondo, janela, slot ou uma
  saída (USB, HDMI, RJ45...) e as medidas; passe o mouse sobre uma face no 3D
  para ver o contorno e clique para cortar. O recorte é cego (usa a
  profundidade do painel), vai para a peça ativa e aparece nas vistas 2D, onde
  pode ser editado. Ctrl+Z desfaz.
- **Girar 90°**: com uma forma selecionada, use o botão do painel ou a tecla R.
  Cada forma do grupo gira em torno do próprio centro.

## Controles

- 2D: arrastar desenha/move; botão direito ou meio desloca; roda faz zoom.
- 3D: arrastar em espaço livre orbita; Shift+arrastar ou botão direito desloca.
  Com **Selecionar**, arrastar um componente ou grupo o move.
- Prévia de componente: clique na imagem para abrir a janela ampliada; use as
  abas **Aparência**, **Esquema elétrico**, **Ícone** e **Pegada PCB**.
- Polígono livre: cliques adicionam pontos; Enter ou clique no primeiro fecha.
- R: gira a forma selecionada em 90°.
- Ctrl+Z / Ctrl+Y: desfazer/refazer. Del: exclui o grupo ou a linha-guia
  selecionada.
- Ctrl+S: salvar projeto. Caminhos de salvar/abrir ficam em **Impressão**.
- **Enquadrar** ajusta todas as vistas ao conteúdo.

Os projetos JSON armazenam componentes, conexões, parâmetros, desenho da
caixa/tampa, linhas-guia avulsas e orientação de exportação. Moldes STL externos
são referenciados pelo caminho e precisam continuar disponíveis.

## O que as medidas significam

O Fritzing fornece **footprints 2D**, que podem incluir pads e silkscreen.
O aplicativo não deduz medidas exatas do corpo nem altura real a partir deles:
as alturas estimadas ficam marcadas e todas as dimensões são editáveis.
Componentes desconhecidos usam um bloco provisório de 8×8 mm e aparecem no
relatório de importação. A vista 3D é uma aproximação volumétrica dos componentes.

As linhas amarelas representam **redes elétricas**, não cabos roteados. Quando
um terminal não tem coordenadas disponíveis, usa-se o centro do componente.
Conexões e moldes não entram nos arquivos de impressão.

O importador usa o layout PCB e um contorno retangular para a placa. Ainda não
reconstrói contornos arbitrários, modelos STEP ou trajetórias físicas de cabos.

As folgas dos recursos automáticos já estão nas dimensões geradas. Para formas
manuais de corte, a compensação do perfil pode ser ligada individualmente.
Valores de perfil são pontos de partida editáveis, não calibração automática.

## Documentação de engenharia

- [`docs/ROADMAP.md`](docs/ROADMAP.md): o que falta implementar, em ordem, com critério de pronto.
- [`docs/INTERFACE.md`](docs/INTERFACE.md) e [`docs/INTERFACE.pdf`](docs/INTERFACE.pdf): a interface inteira (design, posição dos componentes, ícones e como funcionam), com imagens.
- [`docs/FUNCIONALIDADES.md`](docs/FUNCIONALIDADES.md): todas as funcionalidades com capturas de tela (geradas por `scripts/capturas.sh` a partir de `src/app/cenarios.rs`).
- [`docs/sessoes/INDEX.md`](docs/sessoes/INDEX.md): índice das sessões de trabalho, capturas históricas, plano e estado atual.
- [`docs/01-arquitetura-e-situacao-atual.md`](docs/01-arquitetura-e-situacao-atual.md): estrutura, padrões, problemas e arquitetura-alvo.
- [`docs/02-requisitos-e-comparativo.md`](docs/02-requisitos-e-comparativo.md): requisitos funcionais e não funcionais, comparação com o mercado e próximas implementações.
- [`docs/03-seguranca.md`](docs/03-seguranca.md): análise de segurança, PoCs, fuzzing e dependências.
- [`docs/04-mercado-e-comercializacao.md`](docs/04-mercado-e-comercializacao.md): pesquisa de mercado, viabilidade e plano de lançamento.

## Organização do código

Workspace Cargo com camadas que só dependem das de baixo (o compilador impede o
contrário):

```
m3d-core      →  m3d-scene      →  m3d-features      →  modelador3d (app + render)
geometria        cena e FCStd       regras de negócio     interface egui
```

- `crates/m3d-core/`: `sketch`, `solid` (CSG), `thickness`, `handles`, `jobs`
  (tarefas com cancelamento) e `safeio` (leitura limitada e gravação atômica).
  Sem egui.
- `crates/m3d-scene/`: moldes, picking, cortes, acabamentos, `circuit`, os
  **objetos 3D** (`objects`, `objedit`, `combine`) e o leitor **FCStd**
  (`fcstd`: ZIP, XML, BREP, tesselação). Sem egui.
- `crates/m3d-features/`: `enclosure` (caixa e tampa), `fritzing` (biblioteca e
  importação) e `printing` (perfil, verificação, `printcheck`, exportação).
  Sem egui e sem `App`.
- `src/render/`: rasterizador por software e `ViewState` (câmera, imagem).
- `src/app/`: o `App` e a interface: `object_ui/`, `interaction/`, `panels/`,
  `feature_ui/` (painéis de caixa, Fritzing e impressão), `tasks` (executor em
  segundo plano), `persistence` (projeto versionado, autosave), além de
  `ribbon`, `flow`, `views`, `layout`, `tree` e `e2e_tests`.

Os nomes `crate::solid`, `crate::mold`, `crate::enclosure`... continuam valendo
no app por reexportação em `src/main.rs`.

## Verificar

```sh
cargo test
cargo fmt --check
```

Os testes cobrem medidas/transformações SVG, rasterização das prévias, redes
elétricas, importação, geometria de caixa/tampa, interferência na montagem,
malhas fechadas, histórico, persistência, exportação e interação da interface
sem janela. Testes com a biblioteca/exemplos locais são adicionais aos casos
autocontidos.

## Licença

Copyright © 2026 Miguel Santana. Duplo licenciamento, à sua escolha:
[MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE) (aviso em [NOTICE](NOTICE)).
Ao enviar uma contribuição (pull request), você concorda em licenciá-la sob
esses mesmos termos. Componentes de terceiros: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
Vulnerabilidades: veja [SECURITY.md](SECURITY.md). Histórico: [CHANGELOG.md](CHANGELOG.md).
