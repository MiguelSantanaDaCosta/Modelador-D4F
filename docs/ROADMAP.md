# Roteiro de implementação

Criado em 2026-12-08 a partir de `02-requisitos-e-comparativo.md` §2.6 e das pendências das sessões. **Fora do escopo por decisão do usuário:** assistente de IA. Estado: ✅ feito · 🔨 em andamento · ⬜ a fazer · ⚠ depende de algo fora do repositório.

Regras de cada item: um pacote por vez, com testes, `fmt`/`clippy` limpos, commit próprio, cenário em `src/app/cenarios.rs` + `scripts/capturas.sh` quando houver mudança visível, e este arquivo atualizado.

## A. Já entregue nesta rodada
| Módulo central de caminhos (`caminhos`: dados, config, cache) com Linux/Windows/macOS | ✅ | base da portabilidade; moldes agora no diretório de dados |
| Item | Estado | Notas |
|---|---|---|
| CLI de verdade: `gerar`, `verificar`, `info` (sem janela) | ✅ | `modelador3d gerar proj.fzz --saida caixa.3mf --parte ambas`; `verificar` sai com código 1 se houver avisos |
| Programa abre em Componentes (1º passo do fluxo) | ✅ | |
| Tecla R sozinha gira a forma | ✅ | espera 0,35 s por mais letras (REC, REDO continuam comandos) |

## B. Edição estilo AutoCAD
| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| B1 | **Seleção múltipla** (Ctrl+clique, janela de seleção, "selecionar camada") | várias formas selecionadas movem, copiam, apagam e giram juntas; desfazer em um passo | ✅ |
| B2 | Mover, copiar, espelhar e deslocar com ponto base (comandos M, CO, MI, O) | digitar distância/ângulo ou clicar base e destino; snaps valem | ✅ |
| B3 | Aparar e estender (TR, EX); filete e chanfro nos cantos (F, CHA) | operam em polilinhas, retângulos e guias | ✅ filete/chanfro em retângulos e polilinhas; aparar/estender só em linhas de construção |
| B4 | Polar e 90° na linha de construção e na ranhura | mesmo comportamento da polilinha | ✅ |

## C. Núcleo de produto
| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| C1 | **Contorno arbitrário de PCB** e caixa acompanhando | placa não retangular gera paredes, tampa e postes no contorno | ✅ contorno por componente (desenhado na vista Superior ou importado); limite: recortes de conectores ainda seguem o retângulo |
| C2 | **Importar KiCad** (`.kicad_pcb`): contorno, furos, componentes | exemplo real do KiCad vira molde com contorno; testes com arquivos reais | ✅ leitor com limites e fuzz; testado com amostras montadas à mão (falta um arquivo real grande do KiCad para validar); STEP de placa ⬜ |
| C3 | **STEP**: exportar (BREP facetado) e importar (facetado + superfícies analíticas simples) | arquivo abre em FreeCAD/Fusion; limite do importador documentado ⚠ BREP completo exigiria OpenCascade | ⬜ |
| C4 | **Fatiador**: abrir no Orca/Bambu/Prusa e **estimar tempo e material** | botão abre o fatiador com o arquivo; estimativa (modelo simples, marcada como estimada) ⚠ depende do fatiador instalado | ⬜ |
| C5 | **Pacotes de moldes** `.m3dpack` assinados (zip + manifesto + Ed25519) | instalar recusa pacote adulterado; biblioteca do usuário lista os pacotes | ⬜ |
| C6 | Parametria geral: cotas que regeneram a forma | editar uma cota atualiza vistas, 3D e dependentes | ⬜ |
| C7 | Vedação IP, térmica, guias de cabos, snap-fit por material | opções na aba Caixa com testes de geometria e verificação de impressão | ⬜ |

## D. Plataforma e distribuição
| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| D1 | Interface em inglês e espanhol; acessibilidade (teclado, contraste, escala) | catálogo de textos, troca de idioma na interface, nenhum texto fixo fora dele | ⬜ |
| D2 | **Builds e instaladores Windows e macOS**, assinados | CI gera `.msi`/`.dmg` ⚠ exige certificados, contas e máquinas dessas plataformas; aqui só dá para preparar workflows e configuração | ⬜ |
| D3 | GPU (wgpu) e versão web (WASM) | atrás do trait `Renderer`; só acima de ~200 mil triângulos (ver `05-renderizacao.md`) | ⬜ |

## E. Qualidade e segurança
| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| E1 | Fuzz de STL, OBJ e JSON de projeto | 0 abortos em N mil entradas, no CI noturno | ✅ achou o S-18 (abort por exceção C++); corrigido; 150 mil entradas sem falha |
| E2 | S-13 (moldes fora do diretório atual), S-14 (confirmar sobrescrita) e S-15 (SHA-256 nos `.fzpz`) | comportamento testado; `03-seguranca.md` atualizado | ✅ S-13, S-14 e S-15 |
| E3 | Analisar os travamentos de `/var/lib/systemd/coredump/` | causa identificada ou descartada, com teste se for bug | ✅ eram as provas de conceito do BREP forjado (`seguranca_tests::reproduz_entrada`, 07/12 21:36–21:40, falta de memória no `spade`), corrigidas em `a7a9e65` às 21:50. Os 3 arquivos (5 GB) podem ser apagados com `sudo rm /var/lib/systemd/coredump/core.modelador3d*` |

## Ordem sugerida
E3 e E1/E2 (estabilidade) → B1–B4 (edição) → C1 → C2 → C3 → C4 → C5 → C7 → C6 → D1 → D2 → D3.
Motivo: contorno real de PCB destrava o KiCad; STEP e fatiador fecham o fluxo; internacionalização e instaladores vêm quando a base de funcionalidades estiver estável.
