# 3. Análise de segurança

Data: 2026-12-07 · Alvo: `master` antes de `a7a9e65` (correções incluídas neste commit) · Escopo: código do repositório, build e dependências. Sem acesso a infraestrutura de terceiros.

## 3.1 Pergunta e modelo de ameaça

> "Um invasor consegue usar o programa para invadir a máquina de um usuário?"

O app **não abre portas, não faz requisições de rede, não executa processos externos e não tem `unsafe` próprio** (verificado por busca no código). O vetor realista é, portanto, **o arquivo**: o usuário abre em boa-fé algo que recebeu de terceiros.

| Vetor | Quem entrega | Como chega |
|---|---|---|
| `.FCStd` | Colega, Printables, GrabCAD, fórum | Importar ou arrastar para a janela |
| `.fzz` / `.fzpz` | Repositórios Fritzing, fóruns, e-mail | Importar projeto ou peça |
| STL / OBJ | Thingiverse, Printables | Molde ou objeto 3D |
| Projeto `.json` | Compartilhado entre usuários | Abrir projeto |
| Biblioteca `moldes/*.json` | Pasta de trabalho | Leitura ao iniciar |
| Dependências / build | crates.io, GitHub (Manifold) | Compilação |

Objetivos do atacante considerados: execução de código (RCE), leitura de arquivos locais, negação de serviço (travar, esgotar memória/CPU), perda de trabalho do usuário e ataque à cadeia de suprimentos.

## 3.2 Método

1. **Revisão de código** de todos os pontos de entrada: `fs::read*`, `File::open`, `zip`, `roxmltree`, `resvg/usvg`, `serde_json`, parsers BREP/STL/OBJ.
2. **Provas de conceito** hostis em `src/seguranca_tests.rs` (cada uma em processo próprio, com `ulimit -v` e `timeout`; script `scripts/seguranca.sh`).
3. **Fuzzer de mutação** de BREPs reais (`fuzz_brep_mutacao`): troca de tokens por valores extremos (`-1`, `0`, `99999999`, `nan`, `1e308`), trocas e truncamentos; captura pânicos com `catch_unwind` e mede lentidão.
4. **Depuração com `gdb`** para localizar a causa-raiz de abortos.
5. **Regressão dupla:** cada correção foi validada contra os 3 arquivos reais (`Montagem`, `cachorro`, `estetoscópio`: 83/83 objetos, 142 mil triângulos, resultados idênticos) e por teste que **falha sem a correção** (confirmado no caso do SVG).

## 3.3 Resultados

| ID | Severidade | Achado | Evidência | Estado |
|---|---|---|---|---|
| S-01 | **Alta** (DoS + perda de dados) | BREP com contagem forjada (`Locations 100000000000`) fazia `Vec::with_capacity(n)` de 9,6 TB e **abortava o processo** (não capturável por `catch_unwind`) | `poc_brep_locations_gigante` → `memory allocation of 9600000000000 bytes failed`, core dump (saída 134) | ✅ Corrigido: toda contagem é limitada ao tamanho do texto restante |
| S-02 | **Alta** | Multiplicidade de nós B-spline de 4×10⁹ → alocação de 32 GB e abort | `poc_brep_multiplicidade_de_no` (134) | ✅ Corrigido: teto de 4 M nós e grau ≤ 1024 |
| S-03 | **Alta** (travamento) | Localização composta com potência de 4×10¹² → laço de bilhões de multiplicações; janela congelada | `poc_brep_localizacao_potencia_gigante` (124, travou) | ✅ Corrigido: potência ≤ 1024 |
| S-04 | **Alta** | Contorno forjado fazia o `spade` (`add_constraint_and_split`) dividir arestas sem fim, crescendo memória até abortar | Achado pelo fuzzer em todas as sementes; causa confirmada com `gdb` (`split_edge` → `RawVec::grow_one`) | ✅ Corrigido: contorno que se cruza vira erro; coordenadas > 10⁹ mm recusadas. Arquivos reais não usam a divisão (resultado idêntico) |
| S-05 | **Média/Alta** | **Zip bomb**: FCStd de 2 MB expande para 2 GiB (1000:1) lidos inteiros em memória | `poc_zip_bomb_fcstd`: "zip de 2038 KiB expande para 2 GiB", pico 2.074 MiB | ✅ Corrigido: teto por entrada (FCStd 512 MiB; Fritzing 64 MiB) e por arquivo (1 GiB) |
| S-06 | **Média** | Projeto/molde/objeto apontando para `/dev/zero` esgota memória; apontando para uma **FIFO** trava a interface para sempre | `poc_projeto_aponta_para_dev_zero` (OOM) e FIFO (124) | ✅ Corrigido: `safeio` exige arquivo comum e aplica teto de tamanho |
| S-07 | **Média** (privacidade) | O `usvg` resolvia `<image href="/qualquer/caminho">` lendo arquivos do disco ao pré-visualizar um SVG de pacote `.fzpz`/`.fzz` | Teste `svg_nao_carrega_imagem_de_caminho_local` falha sem a correção (imagem local renderizada) | ✅ Corrigido: só `data:` URLs |
| S-08 | Baixa/Média | OBJ/STL com `nan`/`inf` eram aceitos; o sólido resultava com volume `NaN` e podia envenenar a combinação (Manifold) | `poc_obj_nan_inf` → `Some(NaN)` | ✅ Corrigido: coordenadas não finitas ou > 10⁹ são recusadas |
| S-09 | ✅ Mitigado · era Média (DoS por CPU) | Mesmo após as correções, **24 de 30.000** entradas mutadas levaram mais de 3 s (tesselação/Delaunay) | Fuzzer: "2–8 lentas (>3 s)" por semente de 5 mil | ✅ Tarefas em segundo plano com botão Cancelar e **prazo automático de 90 s** com mensagem clara; STL, OBJ e FCStd incluídos. `.fzz` segue síncrono (4–20 ms medidos) |
| S-10 | Média | Importação roda na thread da interface e sem `catch_unwind`: qualquer pânico residual fecha o app e **perde o trabalho** (sem autosave) | Revisão de `import_fcstd`/`load_project` | ✅ Mitigado (2026-12-08): importações (FCStd, STL, OBJ), abrir projeto, verificar e exportar rodam em segundo plano com `catch_unwind`, Cancelar e prazo de 90 s; autosave a cada 30 s. A importação `.fzz` continua síncrona (4 a 20 ms medidos) |
| S-11 | ✅ Mitigado (2026-12-08) · era Média (potencial RCE) | **Manifold** (C++, memória insegura) processa malhas de terceiros (STL/OBJ/FCStd viram sólidos). Bug de memória ali seria o caminho mais provável para execução de código | Não fuzzado; só validamos NaN/Inf e limites | ✅ Portão único `meshguard` (índices, finitos, limites) antes do C++; fuzzer de malhas hostis (16 mil sem aborto) e rodada com ASan com o **C++ instrumentado** (9 mil malhas, 0 erros; `scripts/asan-manifold.sh`, no CI noturno). O próprio Manifold já recusava índice fora da faixa (`VertexOutOfBounds`). Resta acompanhar CVEs upstream |
| S-12 | ✅ Mitigado · era Média (cadeia de suprimentos) | `manifold-csg-sys` faz `git clone` do Manifold **durante a compilação** (por tag, sem hash/checksum) e compila C++; 467 pacotes no grafo; sem `cargo audit/deny/vet` em CI | `build.rs` do crate | ✅ Teste `manifold_baixado_e_o_commit_fixado` falha se o código baixado diferir de `manifold.pin`; caminho pré-compilado com SHA256 (`docs/BUILD.md`). Limite: o `cargo build` em si ainda clona por tag; o teste detecta, não impede |
| S-13 | Baixa | `moldes/` é lido e **gravado relativo ao diretório atual**: iniciar o app numa pasta controlada por terceiros carrega JSON de lá | `load_user_library("moldes")`, `create_dir_all("moldes")` | ✅ Mitigado (2026-12-08): biblioteca em `caminhos::moldes()` (`~/.local/share/modelador3d/moldes`); nunca mais lê nem grava no diretório atual. Quem tinha moldes em `./moldes` deve copiá-los para a nova pasta |
| S-14 | Baixa | Exportação e salvar sobrescrevem arquivos sem confirmar; caminho vem de campo de texto | `export`/`save_project` | ✅ Mitigado (2026-12-08): salvar e exportar perguntam antes de substituir um arquivo que já existia e que esta sessão não gravou nem abriu; teste `substituir_arquivo_existente_pede_confirmacao` |
| S-15 | Baixa | `.fzpz` guardado com nome = hash de 64 bits (`DefaultHasher`); colisões forjadas sobrescreveriam outro pacote guardado | `keep_package` | ✅ Mitigado (2026-12-08): nome = SHA-256 do conteúdo e gravação atômica; teste `keep_package_nomeia_pelo_sha256` |
| S-16 | Baixa | Imagens `data:` embutidas em SVG continuam decodificadas (PNG/JPEG); cabeçalho mentindo dimensões pode gastar memória | Revisão | 🔓 Aberto: limitar dimensões/bytes das imagens |
| S-18 | Média (DoS) | Projeto `.json` com coordenada absurda (ex.: `12.01e39`) chegava ao Manifold/Clipper, que lança exceção C++; o Rust não captura exceção estrangeira e o programa **abortava** ("Rust cannot catch foreign exceptions"). Achado pelo fuzz de STL/OBJ/JSON em 2026-12-08 (3 sementes de 50 mil) | `Shape::is_valid`, `restore_project` | ✅ Mitigado: `Shape::is_sane` (finitos e até ±100 m) vale para construir o sólido e `restore_project` descarta formas insanas avisando; teste `projeto_com_coordenada_absurda_nao_derruba`; 150 mil entradas sem falha, `scripts/seguranca.sh` no CI noturno |
| S-17 | Informativo | Binários sem assinatura e sem canal de atualização seguro | — | 🔓 Aberto (necessário antes de distribuir) |

### O que foi testado e **resistiu**
- **Billion laughs** (entidades XML em cascata com `allow_dtd: true`): recusado em 32 µs (`poc_xml_entidades_em_cascata`).
- **XML aninhado a 100 mil níveis:** recusado sem estourar a pilha.
- **`<use>` exponencial em SVG:** recusado em 324 ms.
- **STL binário com contagem falsa** de triângulos: recusado (confere tamanho do arquivo).
- **Zip slip:** não se aplica; nenhuma entrada de ZIP é extraída para o disco (tudo lido em memória).
- **Execução de processos / rede / `unsafe`:** inexistentes no código próprio.
- **Fuzzer pós-correções:** 6 sementes × 5 mil entradas = **30 mil BREPs mutados, 0 pânicos, 0 abortos.**

### Resposta objetiva
Nos caminhos testados **não foi encontrada execução de código** nem escrita arbitrária em disco. Foi possível, com um arquivo de poucos KB, **derrubar o app, travá-lo para sempre ou esgotar a memória do usuário** (S-01…S-06, S-18) e, com um SVG num pacote, **sondar/ler arquivos de imagem do disco** (S-07). Tudo isso foi corrigido nesta rodada (commit `a7a9e65` e atualização do `serde_json`). Os riscos remanescentes relevantes são S-09 a S-12.

## 3.4 Limitações desta análise (o que **não** foi feito)
- Não houve fuzzing dos parsers de STL/OBJ/JSON/FZ (apenas revisão e PoCs dirigidas) nem da fronteira com o Manifold.
- `cargo audit` rodou (3.6), mas só cobre vulnerabilidades **já publicadas**.
- Não testamos Windows/macOS (caminhos, atalhos `.lnk`, nomes reservados).
- Não houve revisão de bibliotecas gráficas (wgpu/winit/drivers) nem de fontes do sistema carregadas pelo `fontdb`.
- Sem teste de engenharia social/instalação (não existe instalador).

## 3.5 Recomendações em ordem

1. **Jobs com orçamento e cancelamento** para importar/gerar/verificar; `catch_unwind` por job; autosave (fecha S-09 e S-10).
2. **Fuzz contínuo** com `cargo fuzz` em: BREP, FCStd (ZIP+XML), STL, OBJ, FZ/FZP, projeto JSON, SVG; corpus com os arquivos reais. Rodar 10 min por PR e horas à noite.
3. **Fronteira Manifold:** validar malha (finita, índices válidos, tamanho máximo de triângulos) antes de entregar; rodar a suíte com AddressSanitizer em CI; acompanhar CVEs do Manifold.
4. **Cadeia de suprimentos:** `cargo audit` e `cargo deny` (licenças e advisories) em CI; fixar o commit do Manifold (ou vendorizar); `cargo vet`/`cargo-crev` para as dependências diretas; builds reproduzíveis.
5. **Dados do usuário:** mover `moldes/` e pacotes para `XDG_DATA_HOME`; confirmar sobrescrita; SHA-256 nos pacotes.
6. **Distribuição:** binários assinados, checksums publicados, atualização assinada, política de divulgação de vulnerabilidades (`SECURITY.md`) e contato.
7. **Sandbox opcional** para importação de arquivos não confiáveis (processo filho com `seccomp`/`landlock` no Linux; AppContainer no Windows), útil se o produto virar serviço.

## 3.6 Verificação de dependências (`cargo audit` 0.23, banco RustSec de 2026-12-07)

| Item | Situação |
|---|---|
| **S-18 · `serde_json` 1.0.154: RUSTSEC-2026-0650** — "Parsing `Value` from untrusted input can overflow stack" | **Média/Alta e diretamente relevante:** o projeto `.json` é lido com `serde_json`. Um JSON hostil aninhado derrubava o processo. ✅ **Corrigido:** atualizado para 1.0.157 (`Cargo.toml` e `Cargo.lock`) |
| `serde_json` 1.0.154: RUSTSEC-2026-0649 — `RawValue` sem validação | ✅ Corrigido pela mesma atualização (o app não usa `RawValue`) |
| `ttf-parser` 0.25.1 (RUSTSEC-2026-0192), `zbus_names`, `zvariant`, `zvariant_derive` (RUSTSEC-2026-0370/0371/0372) | ⚠️ **Sem manutenção.** Entram por `resvg/fontdb` (fontes) e `rfd`/`zbus` (diálogos). Sem correção disponível; acompanhar e planejar troca |
| `pin-project-lite` 0.2.18 | ⚠️ Versão "yanked"; atualizar quando houver sucessora na árvore |

Antes: **2 vulnerabilidades**; depois: **0** (5 avisos de manutenção). Relatório bruto em `docs/03-seguranca-audit.txt`. O `ttf-parser` é o ponto a vigiar: ele interpreta **fontes do sistema** ao renderizar SVG, não arquivos do invasor, mas permanece sem mantenedor. Repetir `cargo audit` em CI a cada build.

## 3.7 Como reproduzir
```sh
cargo test --release                 # inclui as regressões de segurança (rápidas)
scripts/seguranca.sh                 # PoCs + fuzz com limite de memória e tempo
ITER=20000 SEED=123 cargo test --release -- --ignored --exact seguranca_tests::fuzz_brep_mutacao --nocapture
```
Testes de regressão no CI normal: `poc_brep_*` (3), `svg_nao_carrega_imagem_de_caminho_local`, `obj_com_nan_ou_infinito_e_recusado`, `safeio::tests` (3).
