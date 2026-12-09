---
instituicao: Projeto Modelador 3D
autor: Equipe de desenvolvimento do Modelador 3D
titulo: Requisitos do Modelador 3D
subtitulo: situação atual, histórico de desenvolvimento e próximos passos
natureza: Documento de requisitos funcionais e não funcionais do programa Modelador 3D, parte integrante da documentação do software.
local: Brasil
ano: 2026
resumo: Apresenta os requisitos funcionais e não funcionais do Modelador 3D, programa local para projetar caixas e suportes impressos em 3D a partir de projetos de eletrônica (Fritzing e KiCad) e para editar modelos tridimensionais, com leitura de arquivos FreeCAD sem o FreeCAD. Para cada requisito informa a situação (implementado, parcial ou não implementado) e a evidência no código ou nos testes. Registra o histórico do desenvolvimento, de 30 de novembro a 8 de dezembro de 2026, em seis fases e 123 commits, e define os próximos passos em curto e médio prazo, com critério de pronto. O documento acompanha o estado real do software e deve ser atualizado a cada entrega.
palavras_chave: requisitos de software; requisitos funcionais; requisitos não funcionais; impressão 3D; projeto de caixas
fonte: Fonte: elaborado pela equipe do projeto a partir do código e dos testes (2026).
---

# Requisitos do Modelador 3D

## Introdução

### Objetivo

Este documento reúne, em um só lugar, os requisitos do Modelador 3D: o que o programa deve fazer (requisitos funcionais), com que qualidade deve fazê-lo (requisitos não funcionais), o que já está implementado, o que foi feito em cada etapa do desenvolvimento e o que se pretende implementar em seguida. A estrutura dos requisitos segue as recomendações de engenharia de requisitos da norma ISO/IEC/IEEE 29148 (ISO/IEC/IEEE, 2018) e as categorias de qualidade da ISO/IEC 25010 (ISO/IEC, 2011).

### Escopo do sistema

O Modelador 3D é um programa local, escrito em Rust, para Linux, que ajuda quem faz eletrônica a gerar a caixa e a tampa de um projeto sem aprender CAD. A partir de um projeto Fritzing (`.fzz`) ou de uma placa KiCad (`.kicad_pcb`), o programa posiciona os componentes, gera a caixa com parafusos, encaixes e recortes, verifica se a peça é imprimível e exporta em STL ou 3MF. Também permite desenhar peças em três vistas 2D (como em um CAD) e importar modelos STL, OBJ e FreeCAD (`.FCStd`) sem depender do FreeCAD.

### Convenções de leitura

Cada requisito tem um identificador (RF para funcional, RNF para não funcional) e uma situação, descrita no Quadro de situações abaixo. A coluna "Evidência" aponta o módulo do código ou o teste que comprova o requisito. Os caminhos são relativos à raiz do repositório.

Tabela: Situações possíveis de um requisito

| Situação | Significado |
|---|---|
| Implementado | existe, está testado e foi validado no uso |
| Parcial | existe com limites declarados na própria linha |
| Não implementado | previsto no roteiro, ainda sem código |

### Método

Os dados vêm do código-fonte, dos 431 testes automáticos, das medições registradas nos documentos de arquitetura e segurança e do histórico de 123 commits. As situações foram conferidas na data da última atualização deste documento (8 de dezembro de 2026).

## Visão geral do sistema

### Propósito e usuários

O público principal são pessoas que projetam eletrônica (Arduino, ESP32, módulos) e precisam de uma caixa impressa, sem formação em CAD. Há três perfis de uso: o hobista, que quer a caixa em minutos; o profissional autônomo ou a pequena empresa de IoT, que precisa de velocidade e verificação; e o estudante, que aprende integração entre eletrônica e mecânica.

### Arquitetura em camadas

O sistema é um workspace Cargo com três bibliotecas e o aplicativo, cada camada dependendo apenas das de baixo, o que permite testar a geometria e as regras sem interface gráfica.

Tabela: Camadas do sistema

| Camada | Conteúdo | Depende de |
|---|---|---|
| `m3d-core` | esboços, sólido (operações booleanas), espessura, tarefas, leitura segura de arquivos, caminhos, SHA-256 | nenhuma interna |
| `m3d-scene` | moldes, objetos 3D, leitor FCStd (BREP), combinação caixa e objeto | `m3d-core` |
| `m3d-features` | gerador de caixa, importação Fritzing e KiCad, verificação e exportação de impressão | `m3d-scene` |
| aplicativo (`src/`) | interface (egui), renderização, linha de comando | as três anteriores |

### Restrições

O programa roda offline, sem conta e sem telemetria. A compilação exige CMake e um compilador C++ (para o Manifold) ou as bibliotecas pré-compiladas. Só o Linux foi validado.

## Requisitos funcionais

### Desenho e vistas

Tabela: Requisitos funcionais de desenho e vistas

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-1.1 | Desenhar em milímetros em três vistas 2D (Superior, Frontal, Lateral) e uma vista 3D sincronizadas | Implementado | `crates/m3d-core/src/solid.rs`; `src/app/views.rs` |
| RF-1.2 | Ferramentas: selecionar, retângulo, círculo, ranhura, polígono regular, polilinha e linha de construção | Implementado | `src/app/views.rs`; teste `desenhar_por_dois_cliques_e_por_arrasto` |
| RF-1.3 | Criar formas por dois cliques ou arrastando, com pré-visualização e medida | Implementado | `draft_step` em `views.rs` |
| RF-1.4 | Snap de grade e de objeto com marcador por tipo (ponto final, médio, centro, quadrante, interseção, perpendicular e mais próximo) | Implementado | `src/app/snap.rs` |
| RF-1.5 | Rastreamento polar: mostrar ângulo e puxar para 90° e eixos na polilinha, na linha de construção e na ranhura; Shift força o modo ortogonal | Implementado | `src/app/polar.rs` |
| RF-1.6 | Linha de comando (REC, C, L, SL, POL, XL, ZE, U...) e medidas digitadas (`40,20`, `10<45`, `D 12`, `#x,y`) | Implementado | `src/app/command.rs` |
| RF-1.7 | Zoom no ponto do mouse, deslocar, zoom por janela (ZW) e enquadrar tudo | Implementado | `views.rs`; teste `zoom_janela_enquadra_a_area_arrastada` |
| RF-1.8 | Layout em mosaico: arrastar divisórias (alinhadas juntas e no cruzamento), focar uma vista, predefinições, encaixar vistas | Implementado | `src/app/layout.rs` |
| RF-1.9 | Dez perspectivas prontas para o 3D (quatro isométricas, de cima, de baixo e as laterais) | Implementado | `src/render/state.rs` |
| RF-1.10 | O sólido 3D só é gerado quando as bases desenhadas definem os três eixos | Implementado | `solid::is_defined` |
| RF-1.11 | Formas ocas (só a parede) com espessura ajustável; polilinhas nascem ocas | Implementado | `Shape::wall`; teste `forma_oca_vira_so_parede` |
| RF-1.12 | Parametria geral: cotas que regeneram a geometria dependente | Parcial | só a caixa gerada regenera |

### Edição

Tabela: Requisitos funcionais de edição

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-2.1 | Seleção por clique, Ctrl+clique, janela (esquerda para a direita: cabe inteiro; direita para a esquerda: cruza) e por camada | Implementado | `src/app/editing.rs` |
| RF-2.2 | Mover (setas e arrastar), girar 90°, duplicar e excluir a seleção, inclusive várias formas juntas | Implementado | teste `selecao_multipla_move_copia_gira_e_exclui_juntas` |
| RF-2.3 | Mover, copiar, espelhar (eixo qualquer) e deslocar (offset) com ponto base ou valor digitado | Implementado | `src/app/edicao.rs` |
| RF-2.4 | Filete e chanfro nos vértices de retângulos e polilinhas | Implementado | `Shape::set_corner` |
| RF-2.5 | Aparar e estender | Parcial | só linhas de construção |
| RF-2.6 | Camadas valendo para as três vistas: ocultar, travar, camada ativa e atribuição | Implementado | `Sketches::layers`; teste `camadas_travam_ocultam_e_recebem_formas_novas` |
| RF-2.7 | Desfazer e refazer com nome da ação e fusão de micro-edições | Implementado | `src/app/history.rs` |
| RF-2.8 | Alças de redimensionar e propriedades numéricas editáveis | Implementado | `crates/m3d-core/src/handles.rs` |
| RF-2.9 | Clicar de novo no item ativo desliga a ferramenta ou tira a seleção | Implementado | teste `clicar_de_novo_tira_a_selecao` |

### Componentes e ECAD

Tabela: Requisitos funcionais de componentes e ECAD

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-3.1 | Importar projeto Fritzing (`.fzz`) com posição, giro, face e conexões | Implementado | `fritzing::import_fzz` |
| RF-3.2 | Indexar a biblioteca de peças do Fritzing, buscar e pré-visualizar | Implementado | `fritzing::scan` |
| RF-3.3 | Importar pacote `.fzpz` e arrastar arquivos para a janela | Implementado | `src/app/mod.rs` |
| RF-3.4 | Biblioteca interna de moldes (Arduino, ESP32, Raspberry Pi e outros), molde de STL, molde em branco e biblioteca do usuário | Implementado | `mold::builtin_library` |
| RF-3.5 | Importar placa KiCad (`.kicad_pcb`): contorno (Edge.Cuts), furos de fixação e componentes pelo courtyard, com altura estimada | Parcial | `fritzing/kicad.rs`; validado com amostras montadas à mão, falta uma placa real grande |
| RF-3.6 | Contorno arbitrário de placa (desenhado ou importado), com a caixa acompanhando | Implementado | `enclosure/contorno.rs` |
| RF-3.7 | Importar STEP da placa | Não implementado | roteiro C3 |

### Caixa e tampa

Tabela: Requisitos funcionais do gerador de caixa

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-4.1 | Gerar caixa e tampa ao redor dos componentes, com parede, folga e altura configuráveis | Implementado | `enclosure::generate` |
| RF-4.2 | Postes, furos passantes, rebaixos, ganchos e encaixes; parafusos de M2 a M4 ou diâmetro livre; parafusos livres da tampa | Implementado | `enclosure/mechanical.rs` |
| RF-4.3 | Orelhas de fixação, dobradiça de pino e reforços de canto | Implementado | `enclosure/features.rs` |
| RF-4.4 | Recortes de conectores com perfil automático por nome (USB, HDMI, RJ45, jack e outros) | Parcial | no contorno não retangular os recortes ainda seguem o retângulo |
| RF-4.5 | Caixa só em volta dos componentes escolhidos; regenerar preservando formas manuais | Implementado | `enclosure/box_layout.rs` |
| RF-4.6 | Acabamentos: texto gravado ou em relevo, ventilação, textura, arredondado e chanfro | Implementado | `m3d-scene/src/finish.rs` |
| RF-4.7 | Vedação (IP), térmica, guias de cabos e encaixe por material | Não implementado | roteiro C7 |

### Objetos 3D

Tabela: Requisitos funcionais de objetos 3D

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-5.1 | Importar STL (binário e ASCII) e OBJ, soldar vértices e orientar para fora | Implementado | `m3d-scene/src/objects.rs` |
| RF-5.2 | Importar `.FCStd` sem FreeCAD: contêiner, documento e BREP do OpenCASCADE, validado contra o FreeCAD | Implementado | `m3d-scene/src/fcstd/` |
| RF-5.3 | Montagens com links, escala, arrays e subelementos | Implementado | testes com arquivos reais |
| RF-5.4 | Mover, girar, escalar, agrupar, apoiar na mesa e duplicar | Implementado | `src/app/object_ui/` |
| RF-5.5 | Furos e cortes não destrutivos, reaplicados em ordem | Implementado | `objedit.rs` |
| RF-5.6 | Combinar caixa e objeto (cortar, fundir ou manter) e verificar interpenetração | Implementado | `combine.rs` |
| RF-5.7 | Importar STEP, IGES e 3MF | Não implementado | roteiro C3 |

### Verificação e exportação

Tabela: Requisitos funcionais de verificação e exportação

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-6.1 | Verificar balanços, pontes, detalhes menores que o bico, folgas, interferência e espessura de parede | Implementado | `printing/check.rs` |
| RF-6.2 | Sugerir a orientação de impressão entre as seis faces e avisar se não cabe na mesa | Implementado | `printcheck.rs` |
| RF-6.3 | Perfis de impressora, bico e material com compensação de folga e escala | Implementado | `printing/profile.rs` |
| RF-6.4 | Exportar STL e 3MF (com cor), por caixa, combinação ou objetos | Implementado | `printing/export.rs` |
| RF-6.5 | Exportar STEP | Não implementado | roteiro C3 |
| RF-6.6 | Abrir no fatiador e estimar tempo e material | Não implementado | roteiro C4 |

### Projeto, dados e automação

Tabela: Requisitos funcionais de projeto, dados e automação

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-7.1 | Salvar e abrir projeto em JSON com versão do formato e migração de projetos antigos | Implementado | `src/app/persistence.rs` |
| RF-7.2 | Gravação atômica, autosave a cada 30 s e recuperação após falha | Implementado | `persistence.rs` |
| RF-7.3 | Perguntar antes de substituir um arquivo existente ao salvar ou exportar | Implementado | teste `substituir_arquivo_existente_pede_confirmacao` |
| RF-7.4 | Tarefas longas em segundo plano, com botão Cancelar e prazo automático de 90 s | Implementado | `jobs.rs`; `src/app/tasks.rs` |
| RF-7.5 | Linha de comando sem janela: `gerar`, `verificar` e `info` (`.fzz` e `.kicad_pcb`), e `--help` e `--version` | Implementado | `src/cli.rs`; `src/cli_run.rs` |
| RF-7.6 | Diretórios de dados, configuração e cache por plataforma, nunca o diretório atual | Implementado | `crates/m3d-core/src/caminhos.rs` |
| RF-7.7 | Pacotes de moldes compartilháveis e assinados | Não implementado | roteiro C5 |

### Interface e usabilidade

Tabela: Requisitos funcionais de interface

| ID | Requisito | Situação | Evidência |
|---|---|---|---|
| RF-8.1 | Barra de comandos em abas na ordem do fluxo, recolhível, com ícones próprios | Implementado | `docs/INTERFACE.md` |
| RF-8.2 | Fluxo guiado (Componentes, Caixa, Detalhes, Imprimir) sem impedir o uso livre | Implementado | `src/app/flow.rs` |
| RF-8.3 | Painéis laterais redimensionáveis, sem serem empurrados pelo conteúdo | Implementado | teste `painel_lateral_nao_cresce_com_o_conteudo` |
| RF-8.4 | Ajuda rápida (F1) com roteiro, atalhos, comandos e mouse | Implementado | `src/app/help.rs` |
| RF-8.5 | Documentação com capturas de tela geradas pelo programa, sem abrir janela | Implementado | `scripts/capturas.sh` |
| RF-8.6 | Interface em inglês e espanhol | Não implementado | roteiro D1 |

## Requisitos não funcionais

### Desempenho

Tabela: Requisitos não funcionais e medições

| ID | Categoria | Requisito | Medição ou situação |
|---|---|---|---|
| RNF-1 | Desempenho | Arrastar objetos com 10 mil triângulos ou mais sem engasgar | cerca de 19,5 ms por quadro com 80 mil triângulos; prévia simplificada acima de 8 mil em movimento |
| RNF-2 | Desempenho | Importar montagens reais em menos de 1 s | 60 a 484 ms nos arquivos de teste; abrir `.fzz` leva de 4 a 20 ms; gerar caixa menos de 1 ms |
| RNF-3 | Precisão | Malhas fechadas e fiéis ao FreeCAD | 83 de 83 objetos fechados; tamanhos idênticos aos do FreeCAD 1.1.4 nos casos validados |
| RNF-4 | Segurança | Arquivos de terceiros não podem travar, esgotar memória nem ler outros arquivos | 16 dos 18 achados (S-01 a S-18) mitigados, ficando abertos o S-16 (imagens embutidas em SVG) e o S-17 (binários sem assinatura); limites de tamanho e de nós; portão `meshguard` antes do Manifold |
| RNF-5 | Segurança | Resistir a entradas deformadas | fuzz de 150 mil entradas STL, OBJ e JSON, 30 mil BREPs e 16 mil malhas, sem aborto; Manifold sob AddressSanitizer com 9 mil malhas |
| RNF-6 | Confiabilidade | Não perder trabalho em falha | autosave a cada 30 s com recuperação; gravação atômica; tarefas isoladas contra pânico |
| RNF-7 | Usabilidade | Quem só faz eletrônica produz uma caixa sem conhecer CAD | fluxo guiado em quatro passos, atalhos como no AutoCAD; sem estudo com usuários |
| RNF-8 | Portabilidade | Linux, Windows e macOS | só o Linux foi validado; caminhos preparados para as três plataformas |
| RNF-9 | Manutenibilidade | Camadas, testes e código limpo | workspace de 3 bibliotecas mais o aplicativo, cerca de 42 mil linhas, 431 testes, `clippy` e `fmt` sem avisos |
| RNF-10 | Instalação | Binário único, offline, sem serviços | atendido; compilar exige CMake e C++ (ou bibliotecas pré-compiladas verificadas por SHA-256) |
| RNF-11 | Licenciamento | Dependências compatíveis com venda | código sob MIT ou Apache-2.0; dependências permissivas verificadas por `cargo deny` |
| RNF-12 | Privacidade | Sem telemetria e sem rede | atendido; nada é lido nem gravado fora das pastas do usuário |
| RNF-13 | Documentação | Documentação fiel ao programa | 26 cenários com capturas geradas e testes que falham se a documentação ficar para trás |
| RNF-14 | Internacionalização | Interface em mais de um idioma | não atendido: só português |
| RNF-15 | Acessibilidade | Contraste, teclado e nomes acessíveis | parcial: teclado amplo, mas alguns campos sem nome acessível e contraste não avaliado |

## Histórico do que foi feito

### Marcos por fase

O desenvolvimento ocorreu entre 30 de novembro e 8 de dezembro de 2026, em 123 commits, organizados em seis fases.

Tabela: Fases do desenvolvimento

| Fase | Período | Entregas principais | Commits |
|---|---|---|---|
| 1. Fundação | 30/11 a 01/12 | estrutura em camadas; importação Fritzing; vistas acopláveis; recursos da caixa (postes, orelhas, dobradiça, acabamentos); barra de abas, árvore de recursos e ajuda | 44 |
| 2. Objetos 3D e FreeCAD | 01/12 a 02/12 | verificação de impressão; importar STL e OBJ; furos e combinação com a caixa; leitor FCStd com BREP e montagens | 24 |
| 3. Refinamento e auditoria | 04/12 a 07/12 | arrays e links do FCStd; barra retrátil; endurecimento contra entradas forjadas; análise de arquitetura, requisitos, segurança e mercado | 8 |
| 4. Endurecimento | 08/12 (manhã) | licença, CI, projeto versionado com autosave, tarefas em segundo plano, workspace de bibliotecas, Manifold pré-compilado, histórico nomeado, trait de renderização, `meshguard` e fuzz com ASan | 13 |
| 5. Interface e CAD | 08/12 | barra recolhida, mosaico, desenho por dois cliques, snaps, linha de comando, zoom por janela, polar e 90°, camadas, formas ocas, perspectivas, clicar de novo desliga | 17 |
| 6. Produto e documentação | 08/12 | CLI, caminhos por plataforma, fuzz de STL, OBJ e JSON, seleção múltipla, edição com ponto base, contorno de placa, importar KiCad, documentação com capturas, documentos de interface e de requisitos | 17 |

### Entregas e correções relevantes

Tabela: Marcos de entrega

| Commit | Entrega |
|---|---|
| `4918f94` | fluxo de peças do Fritzing, prévias e arrastar |
| `3b9248d` | painéis acopláveis com encaixe nas bordas |
| `df1b3aa` a `ef33d7e` | leitor FCStd (contêiner, BREP, malha e importação como objetos) |
| `a7a9e65` | endurecimento dos leitores contra entradas forjadas |
| `43ea8c9` | projeto versionado, gravação atômica e autosave |
| `5c78171` | executor de tarefas em segundo plano com Cancelar |
| `ca3de30` | divisão em workspace com `m3d-core`, `m3d-scene` e `m3d-features` |
| `1532c78` | portão `meshguard`, fuzz com ASan, Manifold fixado por commit e prazo de 90 s |
| `afb7cef` | linha de comando e medidas digitadas |
| `7c28469` | camadas com ocultar e travar |
| `1a3b391` | subcomandos `gerar`, `verificar` e `info` |
| `8453e6f` | fuzz de STL, OBJ e JSON achou e corrigiu abort por exceção C++ (S-18) |
| `f12e8e0` | seleção múltipla |
| `957b45e` | mover, copiar, espelhar, deslocar, filete, chanfro, aparar e estender |
| `5a537eb` | caixa acompanha o contorno da placa |
| `c5eff40` | importar placa KiCad |

### Problemas encontrados e resolvidos

A auditoria de segurança identificou dezoito achados; dezesseis foram mitigados (restam o S-16 e o S-17, ambos de baixa gravidade): BREP forjado que esgotava a memória, bomba de compressão em ZIP, leitura de arquivos infinitos, coordenadas não finitas, SVG lendo arquivos do disco, dependência vulnerável, biblioteca de moldes lida do diretório atual, sobrescrita sem confirmação, nome de pacote por hash de 64 bits e a exceção C++ por coordenada absurda. A análise dos arquivos de falha do sistema mostrou que eram as provas de conceito do BREP forjado, já corrigidas.

## Próximos passos

### Curto prazo

Tabela: Próximas entregas, em ordem de prioridade

| Ordem | Entrega | Critério de pronto | Esforço |
|---|---|---|---|
| 1 | Validar o KiCad com placas reais e fazer os recortes de conectores seguirem o contorno | arquivo real do KiCad vira caixa correta, com teste | médio |
| 2 | Aparar e estender também em polilinhas e retângulos | operam em qualquer forma, com teste | médio |
| 3 | Exportar STEP (facetado) e importar STEP simples | arquivo abre no FreeCAD ou Fusion; limite do importador documentado | alto |
| 4 | Abrir no fatiador (Orca, Bambu, Prusa) e estimar tempo e material | botão abre o fatiador com o arquivo; estimativa marcada como aproximada | médio |
| 5 | Pacotes de moldes assinados (`.m3dpack`) | a instalação recusa pacote adulterado | médio |

### Médio prazo

Tabela: Entregas planejadas para depois

| Entrega | Critério de pronto | Dependência |
|---|---|---|
| Vedação IP, térmica, guias de cabos e encaixe por material | opções na aba Caixa com testes de geometria | caixa pelo contorno |
| Parametria geral | editar uma cota atualiza vistas, 3D e dependentes | modelo de restrições |
| Interface em inglês e espanhol e acessibilidade | catálogo de textos; nomes acessíveis em todos os campos | revisão dos textos fixos |
| Instaladores assinados para Windows e macOS | CI gera os instaladores; programa validado nas duas plataformas | certificados e máquinas das plataformas |
| Renderização por GPU e versão para navegador | atrás do trait `Renderer`, para modelos acima de 200 mil triângulos | decisão por medição |

### Fora do escopo atual

Ficaram de fora, por decisão do projeto, o assistente de inteligência artificial, a simulação e a fabricação assistida (CAM e elementos finitos) e a colaboração em nuvem.

## Rastreabilidade e verificação

Os requisitos são verificados por testes automáticos executados a cada alteração, mais ferramentas de segurança executadas à noite.

Tabela: Testes automáticos por camada

| Camada | Testes | Observação |
|---|---|---|
| `m3d-core` | 45 | geometria, sólido, tarefas, leitura segura, caminhos |
| `m3d-features` | 88 | caixa, contorno, Fritzing, KiCad, impressão |
| `m3d-scene` | 90 | FCStd, objetos, combinação, moldes |
| aplicativo | 208 | interface de ponta a ponta, edição, comandos, CLI, documentação |
| Total | 431 | mais 31 provas de conceito e fuzz executados sob demanda ou à noite |

A documentação é verificada por testes: o documento de interface exige a descrição de todos os ícones e o de funcionalidades exige uma captura para cada cenário.

## Considerações finais

O Modelador 3D cumpre hoje o ciclo completo que motivou o projeto: do projeto de eletrônica, em formato Fritzing ou KiCad, à caixa pronta para imprimir, com verificação e exportação. Os requisitos funcionais ainda não implementados concentram-se na troca de dados com outras ferramentas (STEP e fatiadores) e nos recursos de caixas de produto. Entre os não funcionais, as lacunas principais são a validação em Windows e macOS, a internacionalização e a acessibilidade. Este documento deve ser revisado a cada entrega, e os identificadores dos requisitos servem de referência para os testes e para o roteiro (`ROADMAP.md`).

## Referências

ASSOCIAÇÃO BRASILEIRA DE NORMAS TÉCNICAS. **ABNT NBR 14724**: informação e documentação: trabalhos acadêmicos: apresentação. Rio de Janeiro: ABNT, 2011.

INTERNATIONAL ORGANIZATION FOR STANDARDIZATION; INTERNATIONAL ELECTROTECHNICAL COMMISSION. **ISO/IEC 25010**: systems and software engineering: systems and software quality requirements and evaluation (SQuaRE): system and software quality models. Geneva: ISO/IEC, 2011.

INTERNATIONAL ORGANIZATION FOR STANDARDIZATION; INTERNATIONAL ELECTROTECHNICAL COMMISSION; INSTITUTE OF ELECTRICAL AND ELECTRONICS ENGINEERS. **ISO/IEC/IEEE 29148**: systems and software engineering: life cycle processes: requirements engineering. Geneva: ISO/IEC/IEEE, 2018.

KICAD. **KiCad developer documentation**: file formats. 2026. Disponível em: https://dev-docs.kicad.org/en/file-formats/. Acesso em: 8 dez. 2026.

MODELADOR 3D. **Auditoria de segurança**: achados, provas de conceito e mitigações (docs/03-seguranca.md). Brasil: Projeto Modelador 3D, 2026.

MODELADOR 3D. **Interface do Modelador 3D**: design, posição dos componentes e ícones (docs/INTERFACE.md). Brasil: Projeto Modelador 3D, 2026.

MODELADOR 3D. **Roteiro de implementação** (docs/ROADMAP.md). Brasil: Projeto Modelador 3D, 2026.

THE 3MF CONSORTIUM. **3D manufacturing format core specification**. 2026. Disponível em: https://3mf.io/specification/. Acesso em: 8 dez. 2026.
