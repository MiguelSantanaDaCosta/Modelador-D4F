# Funcionalidades (com capturas)

> Gerado por `scripts/capturas.sh` — **não edite à mão**. Os textos vêm de `src/app/cenarios.rs`; as imagens, do próprio programa.

- **Commit representado:** `b3f518a` — feat(comando): mostra como a medida digitada será lida antes do Enter e aceita 40;20 e 40x20 (P15) (+ alterações ainda não commitadas)
- **Gerado em:** 2026-12-08
- **Regra:** ao mudar, corrigir ou acrescentar uma funcionalidade, ajuste o cenário e rode `scripts/capturas.sh`: as capturas antigas são apagadas e este documento é reescrito. O histórico de capturas de sessões passadas fica em `docs/sessoes/` (não é a referência atual).

## Índice

- [Tela inicial](#inicio)
- [Aba Componentes](#barra-componentes)
- [Aba Caixa](#barra-caixa)
- [Aba Esboço](#barra-esboco)
- [Aba Recursos](#barra-recursos)
- [Aba Avaliar](#barra-avaliar)
- [Aba Imprimir](#barra-imprimir)
- [Desenhar uma vista só não cria o 3D](#esboco-uma-vista)
- [Três vistas geram o 3D](#esboco-tres-vistas)
- [Polilinha oca com parede ajustável](#polilinha-oca)
- [Polilinha com ângulos e 90°](#polilinha-angulos)
- [Desenho por dois cliques e snaps](#desenho-dois-cliques)
- [Linha de comando e medidas digitadas](#linha-de-comando)
- [Camadas](#camadas)
- [Seleção múltipla](#selecao-multipla)
- [Editar com ponto base: mover, copiar, espelhar, deslocar](#edicao-ponto-base)
- [Contorno real da placa](#contorno-placa)
- [Importar placa do KiCad](#projeto-kicad)
- [Perspectivas da vista 3D](#perspectiva-iso-traseira)
- [Layout: 3D grande](#layout-3d-grande)
- [Vista em foco](#vista-focada)
- [Ajuda rápida (F1)](#ajuda)
- [Projeto Fritzing importado](#projeto-fritzing)
- [Caixa gerada com parâmetros](#caixa-gerada)
- [Impressão: perfil, verificação e exportação](#impressao-verificacao)
- [Objetos 3D importados](#objetos-3d)

<a id="inicio"></a>
## Tela inicial

Ao abrir, a barra de comandos já aparece aberta, com os botões da aba Componentes. Clique noutra aba (Caixa, Esboço, Recursos, Avaliar, Imprimir) para trocar; clicar de novo na aba ativa recolhe a barra e libera espaço para o desenho. O ícone de pasta, no canto superior direito, abre um projeto em qualquer aba. As abas seguem o fluxo: Componentes, Caixa, Detalhes e Imprimir.

![Tela inicial](capturas/inicio.png)

*Captura de `inicio.png` no commit `b3f518a`.*

<a id="barra-componentes"></a>
## Aba Componentes

Biblioteca de peças do Fritzing, Moldes (referência de posição e medidas) e Objetos 3D (STL, OBJ, FCStd). Clicar de novo no botão ativo recolhe a barra.

![Aba Componentes](capturas/barra-componentes.png)

*Captura de `barra-componentes.png` no commit `b3f518a`.*

<a id="barra-caixa"></a>
## Aba Caixa

Gera a caixa e a tampa em volta dos componentes marcados, com parafusos, dobradiça, cantos e orelhas. Montagem mostra a outra peça encaixada.

![Aba Caixa](capturas/barra-caixa.png)

*Captura de `barra-caixa.png` no commit `b3f518a`.*

<a id="barra-esboco"></a>
## Aba Esboço

Ferramentas de desenho (Selecionar, Retângulo, Círculo, Ranhura, Polígono, Polilinha, Construção), o tipo de extrusão (Base, Saliência, Corte) e edição (Girar 90°, Excluir). Clicar numa ferramenta ativa a desliga.

![Aba Esboço](capturas/barra-esboco.png)

*Captura de `barra-esboco.png` no commit `b3f518a`.*

<a id="barra-recursos"></a>
## Aba Recursos

Cortes e furos na face, parafusos e acabamentos (texto gravado, ventilação, textura).

![Aba Recursos](capturas/barra-recursos.png)

*Captura de `barra-recursos.png` no commit `b3f518a`.*

<a id="barra-avaliar"></a>
## Aba Avaliar

Espessura de parede, arame, projeções das outras vistas e enquadrar.

![Aba Avaliar](capturas/barra-avaliar.png)

*Captura de `barra-avaliar.png` no commit `b3f518a`.*

<a id="barra-imprimir"></a>
## Aba Imprimir

Perfil da impressora, verificação de impressão (balanços, espessura) e exportação em STL ou 3MF.

![Aba Imprimir](capturas/barra-imprimir.png)

*Captura de `barra-imprimir.png` no commit `b3f518a`.*

<a id="esboco-uma-vista"></a>
## Desenhar uma vista só não cria o 3D

Com apenas a vista Superior desenhada, a linha amarela aparece projetada nas outras vistas, mas o 3D não é gerado: ele só nasce quando as bases definem os três eixos (por exemplo Superior + Frontal).

![Desenhar uma vista só não cria o 3D](capturas/esboco-uma-vista.png)

*Captura de `esboco-uma-vista.png` no commit `b3f518a`.*

<a id="esboco-tres-vistas"></a>
## Três vistas geram o 3D

Desenhando a base em duas ou três vistas, o 3D se monta sozinho como a interseção das extrusões.

![Três vistas geram o 3D](capturas/esboco-tres-vistas.png)

*Captura de `esboco-tres-vistas.png` no commit `b3f518a`.*

<a id="polilinha-oca"></a>
## Polilinha oca com parede ajustável

Toda polilinha nova nasce oca: só a parede, com a espessura do campo "Parede da polilinha" (aba Esboço) ou da forma selecionada nas Propriedades ("Oca"). O contorno interno aparece tracejado.

![Polilinha oca com parede ajustável](capturas/polilinha-oca.png)

*Captura de `polilinha-oca.png` no commit `b3f518a`.*

<a id="polilinha-angulos"></a>
## Polilinha com ângulos e 90°

Durante a polilinha aparecem comprimento e ângulo interno com arco. Perto de 90° (ou dos eixos) o ponto é puxado, com quadradinho de ângulo reto e guia verde. Shift força o modo ortogonal.

![Polilinha com ângulos e 90°](capturas/polilinha-angulos.png)

*Captura de `polilinha-angulos.png` no commit `b3f518a`.*

<a id="desenho-dois-cliques"></a>
## Desenho por dois cliques e snaps

Clique o primeiro ponto, mova o mouse (pré-visualização com medida) e clique o segundo, ou arraste. O snap de objeto captura ponto final, médio, centro, quadrante, interseção e perpendicular, com marcador e nome.

![Desenho por dois cliques e snaps](capturas/desenho-dois-cliques.png)

*Captura de `desenho-dois-cliques.png` no commit `b3f518a`.*

<a id="linha-de-comando"></a>
## Linha de comando e medidas digitadas

Digite REC, C, L, SL, POL, XL, ZE, ZW, U, DEL, OS, ISO… e Enter. Com um desenho em andamento digite medidas: 40,20 (ou 40;20, 40x20) · 15 · 10<45 · D 12; antes do Enter a faixa de dicas mostra como a medida será lida (40,5 vira 40 × 5 mm; o decimal é o ponto: 40.5). #x,y marca o ponto inicial. Enter sozinho repete o último comando.

![Linha de comando e medidas digitadas](capturas/linha-de-comando.png)

*Captura de `linha-de-comando.png` no commit `b3f518a`.*

<a id="camadas"></a>
## Camadas

Camadas valem para as três vistas. Ver oculta (some do desenho e do 3D), Trava impede selecionar e mover, e a camada ativa recebe as formas novas. Painel Camadas na aba Esboço; a forma selecionada tem o seletor de camada.

![Camadas](capturas/camadas.png)

*Captura de `camadas.png` no commit `b3f518a`.*

<a id="selecao-multipla"></a>
## Seleção múltipla

Ctrl+clique soma ou tira uma forma da seleção; arrastar no vazio faz a janela (da esquerda para a direita pega o que cabe inteiro, da direita para a esquerda também o que cruza); "Selecionar formas da camada" pega a camada inteira nas três vistas. Setas, arrastar, R, Ctrl+D e Del agem em todas juntas, em um passo de desfazer.

![Seleção múltipla](capturas/selecao-multipla.png)

*Captura de `selecao-multipla.png` no commit `b3f518a`.*

<a id="edicao-ponto-base"></a>
## Editar com ponto base: mover, copiar, espelhar, deslocar

Selecione formas e digite M (mover), CO (copiar), MI (espelhar), O (deslocar), F (filete), CHA (chanfro), TR (aparar) ou EX (estender) e Enter. Clique o ponto base e o destino, ou digite dx,dy · distância<ângulo; a pré-visualização acompanha o mouse e Esc cancela. Deslocar e filete usam a medida digitada; aparar e estender agem nas linhas de construção.

![Editar com ponto base: mover, copiar, espelhar, deslocar](capturas/edicao-ponto-base.png)

*Captura de `edicao-ponto-base.png` no commit `b3f518a`.*

<a id="contorno-placa"></a>
## Contorno real da placa

Se o componente (a placa) tem um contorno que não é retângulo, a caixa e a tampa acompanham a forma, com os postes de parafuso encostados nela. O contorno vem de um projeto KiCad ou de uma forma desenhada na vista Superior: selecione-a e use "Usar a forma selecionada" na aba Moldes. A opção "Acompanhar o contorno da placa" (aba Caixa) liga e desliga.

![Contorno real da placa](capturas/contorno-placa.png)

*Captura de `contorno-placa.png` no commit `b3f518a`.*

<a id="projeto-kicad"></a>
## Importar placa do KiCad

Aba Componentes, "Abrir placa do KiCad (.kicad_pcb)" (ou arraste o arquivo para a janela): traz o contorno real da placa (camada Edge.Cuts, com linhas, arcos, retângulos e círculos), os furos de fixação e os componentes pelo "courtyard", com altura estimada por tipo. A caixa é gerada ao redor, acompanhando o contorno. Na linha de comando: modelador3d gerar placa.kicad_pcb --saida caixa.3mf.

![Importar placa do KiCad](capturas/projeto-kicad.png)

*Captura de `projeto-kicad.png` no commit `b3f518a`.*

<a id="perspectiva-iso-traseira"></a>
## Perspectivas da vista 3D

Menu Perspectiva (ou comandos ISO…ISO4, CIMA, BAIXO, FRENTE, TRAS, DIR, ESQ): quatro isométricas, de cima, de baixo e as laterais, uma por vez. Aqui, a isométrica trás-esquerda.

![Perspectivas da vista 3D](capturas/perspectiva-iso-traseira.png)

*Captura de `perspectiva-iso-traseira.png` no commit `b3f518a`.*

<a id="layout-3d-grande"></a>
## Layout: 3D grande

Menu Layout: Grade 2×2, Em colunas e 3D grande. As divisórias arrastam em conjunto com as alinhadas; o quadradinho do cruzamento move as duas direções; botão direito ou duplo clique volta ao padrão.

![Layout: 3D grande](capturas/layout-3d-grande.png)

*Captura de `layout-3d-grande.png` no commit `b3f518a`.*

<a id="vista-focada"></a>
## Vista em foco

Clicar no botão de uma vista (ou teclas 1–4) mostra só ela; clicar de novo volta ao layout (tecla 0 mostra todas).

![Vista em foco](capturas/vista-focada.png)

*Captura de `vista-focada.png` no commit `b3f518a`.*

<a id="ajuda"></a>
## Ajuda rápida (F1)

Roteiro de uso, atalhos, comandos digitados, mouse e áreas da tela. Abre pelo botão "? Ajuda" ou F1; Esc fecha.

![Ajuda rápida (F1)](capturas/ajuda.png)

*Captura de `ajuda.png` no commit `b3f518a`.*

<a id="projeto-fritzing"></a>
## Projeto Fritzing importado

Importar um .fzz traz a placa, as peças e as conexões; os componentes aparecem como moldes nas vistas e no 3D, e a caixa é gerada ao redor.

![Projeto Fritzing importado](capturas/projeto-fritzing.png)

*Captura de `projeto-fritzing.png` no commit `b3f518a`.*

<a id="caixa-gerada"></a>
## Caixa gerada com parâmetros

Aba Caixa na lateral: paredes, parafusos, recortes de conectores, dobradiça e orelhas. Mudar um parâmetro regenera a caixa.

![Caixa gerada com parâmetros](capturas/caixa-gerada.png)

*Captura de `caixa-gerada.png` no commit `b3f518a`.*

<a id="impressao-verificacao"></a>
## Impressão: perfil, verificação e exportação

Escolha a impressora, o bico e o material (a folga e o encolhimento vêm sugeridos) e exporte em STL ou 3MF. "Verificar e exportar" mede balanços que precisam de apoio, espessura de parede, folga de encaixe e a melhor orientação na mesa; o resultado aparece mais abaixo neste painel e como marcas no 3D.

![Impressão: perfil, verificação e exportação](capturas/impressao-verificacao.png)

*Captura de `impressao-verificacao.png` no commit `b3f518a`.*

<a id="objetos-3d"></a>
## Objetos 3D importados

Importe STL, OBJ ou FCStd (arrastar para a janela também funciona). A lateral mostra posição, rotação, escala, operações (furos, corte por plano) e a combinação com a caixa.

![Objetos 3D importados](capturas/objetos-3d.png)

*Captura de `objetos-3d.png` no commit `b3f518a`.*
