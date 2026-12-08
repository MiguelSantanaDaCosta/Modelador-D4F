# 2. Requisitos funcionais e não funcionais, comparativo e próximas implementações

Data: 2026-12-07 · Situação: levantada a partir do código, do README e dos testes (`master` @ `a7a9e65`).
Legenda de estado: ✅ implementado e testado · 🟡 parcial · ⬜ não implementado.

## 2.1 Requisitos funcionais (RF)

### RF-1 Desenho e vistas
| ID | Requisito | Estado |
|---|---|---|
| RF-1.1 | Desenhar em milímetros em três vistas 2D (Superior, Frontal, Lateral) e uma vista 3D sincronizadas | ✅ |
| RF-1.2 | Ferramentas: selecionar, retângulo, círculo, rasgo, polígono regular, polilinha, linha-guia | ✅ |
| RF-1.3 | Linhas-guia que projetam formas entre vistas e snap nas guias, grade e pontos | ✅ |
| RF-1.4 | Layout das vistas encaixável (arrastar, dividir, ocultar, focar uma vista, predefinições) | ✅ |
| RF-1.5 | Barra de comandos por abas (Esboço, Recursos, Caixa, Componentes, Avaliar, Imprimir), **retrátil** | ✅ |
| RF-1.6 | Fluxo guiado (Componentes → Caixa → Imprimir) sem impedir o uso livre | ✅ |
| RF-1.7 | Árvore de recursos, painel de propriedades, ajuda rápida, desfazer/refazer | ✅ |
| RF-1.8 | Cotas e dimensões editáveis que **regeneram** a geometria (parametria real) | 🟡 (só a caixa gerada) |

### RF-2 Componentes eletrônicos
| ID | Requisito | Estado |
|---|---|---|
| RF-2.1 | Importar projeto Fritzing `.fzz` e posicionar componentes (posição, giro, face) | ✅ |
| RF-2.2 | Indexar biblioteca `fritzing-parts`, buscar por nome/tag/família/pacote e pré-visualizar Aparência/Esquema/PCB | ✅ |
| RF-2.3 | Importar pacote `.fzpz` e arrastar `.fzz`/`.fzpz` para a janela | ✅ |
| RF-2.4 | Biblioteca interna de moldes (ESP32, Arduino Uno/Nano, Pico, Raspberry Pi etc.) com conectores e furos | ✅ |
| RF-2.5 | Molde a partir de STL, molde em branco e biblioteca do usuário (`moldes/*.json`) | ✅ |
| RF-2.6 | Altura estimada por categoria, sinalizada como estimada | ✅ |
| RF-2.7 | Contorno real (arbitrário) da PCB | ✅ (2026-12-08: desenhado na vista Superior ou importado do KiCad; a caixa, a tampa e os postes acompanham) |
| RF-2.8 | Importar KiCad (`.kicad_pcb`/STEP de placa) | 🟡 `.kicad_pcb` ✅ (contorno Edge.Cuts, furos, componentes pelo courtyard, altura estimada); STEP da placa ⬜ |

### RF-3 Gerador de caixa e tampa
| ID | Requisito | Estado |
|---|---|---|
| RF-3.1 | Caixa e tampa ao redor dos componentes, com parede, folga e altura configuráveis | ✅ |
| RF-3.2 | Postes, furos passantes, rebaixos de cabeça, nervuras, ganchos em L, pinos e encaixes | ✅ |
| RF-3.3 | Parafusos M2–M4 ou diâmetro livre; parafusos livres da tampa | ✅ |
| RF-3.4 | Orelhas de fixação, dobradiça de pino, reforços de canto | ✅ |
| RF-3.5 | Recortes de conectores (HDMI, USB-A/B/C, mini/micro USB, RJ45, jack, sensor, display) com perfil automático por nome | ✅ |
| RF-3.6 | Caixa só em volta dos componentes escolhidos; regeneração preservando formas manuais | ✅ |
| RF-3.7 | Acabamentos: texto gravado, ventilação, textura; chanfro/arredondamento | 🟡 (chanfro por aresta ⬜; logo por imagem ⬜) |
| RF-3.8 | Vedação (IP), dissipação térmica, guias de cabos | ⬜ |

### RF-4 Objetos 3D importados
| ID | Requisito | Estado |
|---|---|---|
| RF-4.1 | Importar STL (binário/ASCII) e OBJ, soldar vértices, orientar para fora | ✅ |
| RF-4.2 | Importar `.FCStd` **sem FreeCAD**: somente objetos visíveis, um objeto por peça, tolerância configurável | ✅ |
| RF-4.3 | Montagens `App::Link` (escala, `LinkTransform`, arrays, subelementos de face) e `PartDesign::Body` | ✅ |
| RF-4.4 | Mover, girar, escalar, grupos, apoiar na mesa, duplicar | ✅ |
| RF-4.5 | Furos e cortes não destrutivos (operações `Add/Join/Cut` reaplicadas em ordem) | ✅ |
| RF-4.6 | Combinação caixa × objeto e verificação de interpenetração | ✅ |
| RF-4.7 | Importar STEP/IGES/3MF | ⬜ |
| RF-4.8 | Reconstruir a árvore paramétrica do FreeCAD | ⬜ (decisão: usar as formas BREP salvas) |

### RF-5 Verificação e exportação
| ID | Requisito | Estado |
|---|---|---|
| RF-5.1 | Balanços sem apoio (>45° e pontes >10 mm), detalhes menores que o bico, folgas, interferência, espessura de parede | ✅ |
| RF-5.2 | Orientação de impressão sugerida entre as seis faces; aviso "não cabe na mesa" | ✅ |
| RF-5.3 | Perfis de impressora/material com compensação de folga e escala | ✅ |
| RF-5.4 | Exportar STL e 3MF (com cor), por caixa, tampa ou combinação | ✅ |
| RF-5.5 | Enviar direto ao fatiador / estimar tempo e material | ⬜ |
| RF-5.6 | Exportar STEP | ⬜ |

### RF-6 Projeto e dados
| ID | Requisito | Estado |
|---|---|---|
| RF-6.1 | Salvar e abrir projeto em JSON | ✅ |
| RF-6.2 | Versão de esquema e migração de projetos antigos | ✅ |
| RF-6.3 | Autosave e recuperação após falha | ✅ |
| RF-6.4 | Operação sem janela (CLI) para automação | ✅ `gerar`, `verificar`, `info` (.fzz e .kicad_pcb) |

## 2.2 Requisitos não funcionais (RNF)

| ID | Categoria | Requisito | Medido hoje |
|---|---|---|---|
| RNF-1 | Desempenho | Arrastar objetos com ≥10 mil triângulos sem engasgar | ~19,5 ms/quadro com 80 mil triângulos (antes 38,5 ms); prévia simplificada acima de 8 mil triângulos em movimento |
| RNF-2 | Desempenho | Importar montagens reais em menos de 1 s | Montagem 37 objetos/79 mil tri: 484 ms; 42 objetos/47 mil tri: 297 ms; 4 objetos/16 mil tri: 60 ms |
| RNF-3 | Precisão | Malhas importadas fechadas (sólidas) e fiéis ao FreeCAD | 83/83 objetos fechados nos arquivos reais; tamanhos idênticos aos do FreeCAD 1.1.4 nos casos validados |
| RNF-4 | Portabilidade | Linux, Windows, macOS | Validado só em Linux; Windows/macOS não testados |
| RNF-5 | Instalação | Binário único, sem serviços, offline | ✅ (compilação exige CMake e compilador C++) |
| RNF-6 | Segurança | Arquivos de terceiros não podem travar, esgotar memória nem ler arquivos do disco | Corrigido nesta rodada; ver `03-seguranca.md` |
| RNF-7 | Confiabilidade | Nenhum pânico em entrada malformada; sem perda de trabalho | Pânicos: 0 em 30 mil entradas fuzzadas; perda de trabalho em falha: ainda possível (sem autosave) |
| RNF-8 | Usabilidade | Usuário de eletrônica produz uma caixa sem conhecer CAD | Fluxo guiado em 3 passos; sem estudo com usuários |
| RNF-9 | Manutenibilidade | Camadas, testes automatizados, arquivos pequenos | 335 testes; `App` com 93 campos; ver doc 1 |
| RNF-10 | Licenciamento | Dependências compatíveis com venda | ✅ todas permissivas; projeto sem `LICENSE` ⬜ |
| RNF-11 | Internacionalização | Interface em mais de um idioma | ⬜ só português |
| RNF-12 | Acessibilidade | Contraste, teclado, escala de fonte | 🟡 não avaliado |
| RNF-13 | Observabilidade | Log e relatório de falha opt-in | ⬜ |

## 2.3 Comparação com o mercado

Preços e planos de 2026 pesquisados na web (fontes no doc 4). "—" = não aplicável; "?" = não verificado.

| Capacidade | **Este projeto** | Fritzing | Tinkercad | Fusion (Autodesk) | SolidWorks | FreeCAD | Onshape | KiCad + StepUp/YAPP |
|---|---|---|---|---|---|---|---|---|
| Parte de um projeto de eletrônica | **Sim (.fzz)** | É o projeto | Simulação básica | Fusion Electronics | Via CoDesigner | Via StepUp | Não | Sim |
| **Gera caixa automática do circuito** | **Sim** | Não | Não | Não (manual) | Não | Não | Não | Parcial (scripts OpenSCAD) |
| Verificação de imprimibilidade integrada | **Sim** | Não | Não | Simulação/CAM | Add-ons | Não | Não | Não |
| Lê `.FCStd` sem FreeCAD | **Sim** | Não | Não | Não | Não | — | Não | Não |
| Modelagem paramétrica geral | Não | Não | Não | **Sim** | **Sim** | **Sim** | **Sim** | Não |
| Montagens/restrições (mates) | Importa posições | Não | Não | Sim | Sim | Sim | Sim | Não |
| CAM/simulação/FEA | Não | Não | Não | Sim | Sim | Parcial | Parcial | Não |
| Roda offline em um binário leve | **Sim** | Sim | Não (web) | Não (nuvem) | Sim | Sim | Não (web) | Sim |
| Curva de aprendizado para quem só faz eletrônica | **Baixa** | Baixa | Baixa | Alta | Alta | Alta | Média | Média |
| Preço (2026) | a definir | €8 pagamento único (individual) | Grátis | US$ 680/ano ou US$ 85/mês; grátis p/ uso pessoal < US$ 1.000/ano | Comercial, alto (?) | Grátis | Grátis p/ não comercial (documentos públicos); Pro ~US$ 1.400/ano | Grátis |
| Colaboração em nuvem | Não | Não | Sim | Sim | Sim | Não | **Sim** | Não |
| Assistente de IA | Não | Não | Não | ? | ? | Não | Não | Não |

## 2.4 O que há de novo neste projeto (diferenciais reais)

1. **Ponte direta Fritzing → caixa impressa.** A pesquisa não encontrou ferramenta mainstream que leia `.fzz` e entregue caixa e tampa com parafusos, encaixes e recortes de conectores. Quem hoje faz isso usa KiCad + scripts OpenSCAD (YAPP/generateBox) ou modela à mão em Fusion/Tinkercad.
2. **Verificação de imprimibilidade orientada a caixas** (balanços, pontes, detalhes abaixo do bico, folga do encaixe, interferência caixa×tampa) integrada ao gerador, não como etapa separada no fatiador.
3. **Leitor `.FCStd` independente do FreeCAD**, incluindo montagens com links, escala, arrays e subelementos — útil para quem recebe arquivos FreeCAD e só quer furar/combinar/imprimir.
4. **Fluxo guiado para não-mecânicos**, com uso livre quando necessário (o oposto da curva de aprendizado de Fusion/SolidWorks/FreeCAD).
5. **Leve, offline, sem conta e sem nuvem** (argumento de privacidade para quem projeta hardware proprietário) e núcleo em Rust, rápido e verificável por testes.

## 2.5 Lacunas frente à concorrência (honestas)

- Não é paramétrico geral: o usuário não edita um histórico de recursos como no Fusion/SolidWorks/FreeCAD.
- Sem STEP (padrão da indústria): bloqueia a troca com oficinas e com ECAD (KiCad exporta STEP da placa).
- Sem contorno real de PCB: o retângulo da placa limita caixas de formatos irregulares.
- Sem colaboração, sem nuvem, sem IA — onde Onshape/Fusion/Zoo avançam.
- Validado só em Linux; sem instalador assinado.

## 2.6 Próximas implementações (priorizadas)

Critério: valor para o usuário-alvo × diferenciação × esforço × risco.

### P0: pré-requisitos de produto (antes de vender)
| # | Item | Motivo | Esforço |
|---|---|---|---|
| 1 | `LICENSE` + política de uso/marcas + `CHANGELOG` | Sem isso não há como distribuir ou vender | Pequeno |
| 2 | **Autosave + `schema_version` + migrações** | Perda de trabalho e quebra de projetos antigos destroem confiança | Médio |
| 3 | **Fila de jobs com cancelamento e progresso** (importar/gerar/verificar fora da UI) | Janela congelada em arquivo grande; reduz impacto de entradas lentas | Médio |
| 4 | Builds e **CI** Linux/Windows/macOS + `cargo audit/deny` + fuzz noturno | Portabilidade comprovada e segurança contínua | Médio |
| 5 | Instalador assinado e atualização assinada | Confiança e segurança da cadeia de entrega | Médio |

### P1: diferenciação (o que faz escolher este app)
| # | Item | Motivo | Esforço |
|---|---|---|---|
| 6 | **Importar KiCad** (`.kicad_pcb` → contorno real, furos, componentes; STEP da placa) | Dobra o público (KiCad é o padrão aberto crescente) e resolve RF-2.7 | Médio/Alto |
| 7 | **Contorno arbitrário de PCB** e caixa que o acompanha | Remove a maior limitação do gerador | Médio |
| 8 | **Exportar/importar STEP** | Troca com oficinas e ECAD | Alto |
| 9 | **CLI/headless** (`m3d gerar proj.fzz --saida caixa.3mf`) | Automação, CI do cliente e base para serviço web/API | Baixo/Médio (núcleo já é sem janela) |
| 10 | Envio ao fatiador (Orca/Bambu/Prusa) e estimativa de tempo/material | Fecha o fluxo até a impressão | Médio |
| 11 | Biblioteca de moldes colaborativa (pacotes `.m3dpack` assinados) | Efeito de rede e conteúdo para vender | Médio |

### P2: expansão
| # | Item | Motivo |
|---|---|---|
| 12 | Parametria geral (cotas que regeneram a caixa e recursos) | Aproxima de CAD profissional |
| 13 | Vedação IP, térmica, guias de cabos, encaixes snap-fit calibrados por material | Caixas de produto, não só protótipo |
| 14 | **Assistente de IA** ("caixa para ESP32 com display e USB-C à esquerda") sobre o gerador determinístico | Tendência de mercado; o gerador evita a imprecisão geométrica do text-to-CAD puro |
| 15 | Interface em inglês/espanhol; acessibilidade | Mercado global |
| 16 | GPU (wgpu) e web (WASM) | Montagens grandes; demonstrações no navegador |

### Ordem sugerida (90 dias)
- **Dias 1–30:** itens 1, 2, 4 e 9 (licença, formato versionado, CI, CLI).
- **Dias 31–60:** itens 3, 6 e 7 (jobs, KiCad, contorno real).
- **Dias 61–90:** itens 5, 10 e piloto fechado com 10–20 usuários (doc 4).
