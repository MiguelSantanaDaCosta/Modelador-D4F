# 4. Pesquisa de mercado, viabilidade comercial e plano de lançamento

Data: 2026-12-07 · Método: pesquisa web (fontes na seção 4.9) + análise do produto. **Números de mercado vêm de relatórios de terceiros com metodologias diferentes; trate-os como ordem de grandeza.** Estimativas minhas estão marcadas como *estimativa*.

## 4.1 Resumo executivo

- O mercado de impressão 3D é grande e continua crescendo, puxado por impressoras de entrada (Bambu Lab, Creality, Elegoo, Anycubic). Cada impressora vendida gera alguém que precisa **modelar peças**; quem faz eletrônica precisa de **caixas**.
- O espaço "CAD geral" está ocupado e barato para o hobby (Fusion grátis para uso pessoal, Onshape grátis, Tinkercad grátis, FreeCAD grátis). **Competir como CAD é um erro.**
- O espaço **"gerar a caixa a partir do projeto de eletrônica"** está praticamente vazio de produtos prontos: hoje se resolve com tutoriais, scripts OpenSCAD e modelagem manual. É aí que o projeto tem diferenciação real.
- **Viabilidade:** boa como produto de nicho/indie com baixo custo de manutenção; **insuficiente por si só** como negócio de crescimento se for só um app de consumidor de pagamento único. Vira negócio sério se somar **KiCad + CLI/API + B2B/educação** e uma biblioteca de moldes que cresça com a comunidade.
- **Recomendação:** lançar um beta fechado em 90 dias, com modelo **open-core ou licença paga única + plano Pro**, canal principal na comunidade maker brasileira (e depois global), e validar disposição de pagar **antes** de investir em recursos grandes.

## 4.2 Mercado: tamanho e tendência

| Dado | Valor | Fonte/observação |
|---|---|---|
| Mercado global de impressão 3D (todas as tecnologias) | US$ 23,4 bi (2025) → US$ 28,6 bi (2026) | Fortune Business Insights |
| Mercado de polímeros (VoxelMatters) | US$ 9,45 bi em 2025, +18,7% | 3D Printing Journal |
| Impressoras desktop | ~US$ 6,3–7,0 bi em 2025 (projeção de US$ 18,6–23 bi em 2035) | Market Research Future / Precedence (faixas divergentes) |
| Bambu Lab | ~1,2 milhão de unidades em 2024; 37% do segmento de entrada | GlobeNewswire / CONTEXT via All3DP |
| Entrada vs. profissional | Receita de entrada +21% no 2º tri de 2025; profissional −29% | Ken Research |
| Projeção AMPOWER | ~19,3 milhões de unidades/ano em 2030 supondo ~30% de crescimento | 3D Printing Industry |

**Leitura:** a base instalada de impressoras de mesa cresce rápido e é dominada por usuários que **não são engenheiros mecânicos**. Esse é exatamente o usuário-alvo do projeto.

### Dimensionamento (estimativa, premissas explícitas)
- Base de ~5 milhões de impressoras de mesa/ano (derivada da projeção AMPOWER: 19,3 mi em 2030 ÷ 1,3⁵ ≈ 5,2 mi em 2025).
- Premissa: ~10% dos compradores fazem eletrônica/IoT e precisam de caixas → **~500 mil pessoas/ano** (*SAM anual*, estimativa).
- Premissa de captura: 0,5%–2% em 3 anos → **2,5 mil a 10 mil clientes novos/ano**.
- Receita: com ticket médio de US$ 30 (licença única) → **US$ 75 mil a US$ 300 mil/ano**. Com 20% de conversão para um plano Pro de US$ 5/mês, acrescenta-se recorrência. Com B2B/educação (licenças de 20–100 vagas), o ticket médio sobe de forma relevante.
- **Conclusão:** negócio de **renda complementar a pequena empresa** com 1–3 pessoas; escala só com B2B, API ou parceria.

## 4.3 Concorrência e substitutos

| Categoria | Exemplos | Ponto forte | Ponto fraco para o nosso usuário |
|---|---|---|---|
| CAD geral pago | Fusion (US$ 680/ano ou US$ 85/mês), SolidWorks, Inventor | Completo, paramétrico, CAM/FEA | Caro, curva de aprendizado alta, não conhece o projeto eletrônico; Fusion grátis só para uso pessoal < US$ 1.000/ano |
| CAD geral grátis/aberto | FreeCAD, Onshape Free (documentos públicos), Blender | Sem custo | Complexos; Onshape Free obriga documentos públicos |
| Simples para iniciantes | Tinkercad (grátis, web) | Fácil | Sem noção de PCB/conectores/parafusos; manual |
| ECAD | **Fritzing** (1.0.8, ago/2026; individual €8, código aberto), KiCad (grátis) | Projeto elétrico | Fritzing não gera caixas; KiCad exporta 3D/STEP, e a caixa se faz à mão |
| Pontes ECAD→MCAD | **KiCad StepUp** (FreeCAD), Fusion Electronics, Altium CoDesigner | Alinhamento placa↔caixa | Exigem ferramentas pesadas e muito aprendizado |
| Geradores de caixa por script | YAPP Box Generator, "Ultimate Box Maker", generateBox (OpenSCAD) | Grátis, parametrizados | Exigem OpenSCAD e programação; sem verificação de impressão integrada |
| **IA texto→CAD** | Zoo.dev (Text-to-CAD, Zookeeper), Adam (YC W25, US$ 4,1 mi seed em out/2025) | Promessa de rapidez | Resultados irregulares em caixas reais (snap-fits, parafusos, folgas); mercado em formação |

**Posicionamento proposto:** *"Do seu projeto de eletrônica à caixa pronta para imprimir, sem aprender CAD."* Não "outro CAD".

### Barreiras e riscos competitivos
1. **Fritzing** (ou o Fusion) podem adicionar um gerador de caixa. Mitigação: velocidade, KiCad, qualidade das verificações e biblioteca de moldes.
2. **IA texto→CAD** pode comoditizar o "primeiro rascunho". Mitigação: usar IA **sobre** o gerador determinístico (comandos em linguagem natural que preenchem parâmetros).
3. **Gratuidade:** o público maker espera ferramentas grátis. Mitigação: núcleo gratuito ou aberto, cobrar por produtividade (KiCad, STEP, CLI, nuvem, suporte).
4. **Dependência de formatos de terceiros** (`.fzz`, `.FCStd`, futuramente KiCad): mudanças quebram a importação. Mitigação: suíte de arquivos reais e fuzz em CI.

## 4.4 Proposta de valor por segmento

| Segmento | Dor | Valor entregue | Disposição de pagar |
|---|---|---|---|
| **Maker/hobbista** (Arduino/ESP32) | "Meu circuito funciona, mas a caixa leva um fim de semana" | Caixa em minutos, imprimível | Baixa/média: pagamento único de baixo valor |
| **Profissional autônomo / pequenas empresas de IoT** | Protótipos rápidos para clientes | Velocidade, verificação, exportação 3MF com cor | Média/alta |
| **Startups de hardware / EMS** | Iteração de caixas para vários SKUs | CLI/API, biblioteca interna de moldes, rastreabilidade | Alta (licença por equipe) |
| **Educação** (escolas técnicas, FabLabs, universidades) | Ensinar integração eletrônica+mecânica sem 40 h de CAD | Fluxo guiado, licenças de turma, material didático | Média (orçamento institucional, ciclo longo) |
| **Fabricantes de placas/módulos** | Vender acessórios (caixas) para suas placas | Pacote oficial de molde + caixa personalizada | Média/alta (parceria ou marca própria) |

## 4.5 Modelos de negócio possíveis

| Modelo | Como funciona | Prós | Contras |
|---|---|---|---|
| **A. Licença única paga** | US$ 25–49 (R$ 99–199), atualizações por 12 meses | Simples, alinhado ao preço do Fritzing (€8–25) | Receita não recorrente; pirataria |
| **B. Open-core** | Núcleo aberto (Apache/MIT); **Pro** pago: KiCad, STEP, CLI/API, biblioteca premium, suporte | Confiança, contribuições, adoção rápida | Exige separar bem o que é pago; risco de forks |
| **C. Assinatura Pro** | US$ 5–9/mês: nuvem de projetos, biblioteca colaborativa, atualizações de moldes | Receita recorrente | Usuário maker resiste a assinaturas; exige backend |
| **D. B2B/Educação** | Licenças de equipe/turma, treinamento, customização | Maior ticket | Ciclo de venda longo; exige suporte |
| **E. Marketplace de moldes/caixas** | Comissão de 15–30% sobre pacotes de terceiros | Efeito de rede | Precisa de massa crítica antes |
| **F. Parceria/white-label** | Embutir o gerador em ECAD (Fritzing, KiCad plugin) ou de fabricantes de placas | Distribuição pronta | Dependência do parceiro |

**Recomendação:** começar com **B (open-core) + D (educação) + uma loja simples (A) para o Pro**, deixando C e E para depois de 500+ usuários ativos. O fato de todas as dependências serem permissivas viabiliza qualquer um desses modelos.

## 4.6 Pré-requisitos legais e de produto para vender

| Item | Ação |
|---|---|
| **Licença do código** (hoje não existe `LICENSE`) | Escolher: Apache-2.0 ou MIT para o núcleo + licença comercial para módulos Pro; registrar a decisão |
| **Biblioteca `fritzing-parts`** | Não redistribuir sem verificar a licença atual (a documentação do Fritzing indica Creative Commons para peças/gráficos e GPL para o aplicativo); manter a leitura da biblioteca do próprio usuário; pedir parecer jurídico antes de empacotar |
| **Marcas** | Usar "Fritzing" e "FreeCAD" apenas de forma descritiva e com aviso de não afiliação |
| **Termos de uso, política de privacidade, `SECURITY.md`** | Obrigatórios para loja e para B2B; app é offline e sem telemetria, o que simplifica a LGPD/GDPR |
| **Avisos de terceiros** | Gerar `THIRD_PARTY_LICENSES` (cargo-about) a partir das 467 dependências |
| **Segurança** | Itens P0 do doc 3: fuzz em CI, jobs com cancelamento, autosave, binários assinados |
| **Plataformas** | Builds Windows e macOS (maioria dos makers usa Windows); instalador assinado (certificado de código) |
| **Formato de projeto versionado** | Obrigatório antes do primeiro cliente pagante |
| **Suporte e documentação** | Tutorial em vídeo "do `.fzz` à caixa impressa em 10 minutos", base de conhecimento |
| **Impostos e cobrança (Brasil/exterior)** | Para vender global com menos burocracia, usar um *merchant of record* (Paddle, Lemon Squeezy, Gumroad); para o Brasil, Pix e boleto via Hotmart/Kiwify/Stripe; avaliar MEI/ME conforme o faturamento |

## 4.7 Plano de entrada no mercado (90 dias)

**Fase 0 · Validar (semanas 1–3)**
- 20 entrevistas com makers e donos de pequenas empresas de IoT: como fazem a caixa hoje, tempo gasto, quanto pagariam.
- Página de captura com vídeo de 90 s (`.fzz` → caixa → 3MF) e lista de espera; meta: **300 inscritos** e **≥ 10% dispostos a pré-comprar**.
- Definir licença, nome comercial e domínio.

**Fase 1 · Beta fechado (semanas 4–8)**
- 20–30 usuários, 10 projetos reais cada; coletar arquivos que **falham** (alimenta o corpus de fuzz e testes).
- Entregar P0 do doc 2/3: CI multiplataforma, autosave, versão de esquema, jobs com cancelamento, CLI.
- Métrica-alvo: **≥ 60%** dos testadores geram e imprimem uma caixa que serve de primeira; NPS ≥ 40.

**Fase 2 · Lançamento público (semanas 9–13)**
- Versão Windows/Linux/macOS assinada; site com tutorial, galeria de caixas impressas.
- Divulgação: YouTube e Instagram de eletrônica/impressão 3D (canais BR e internacionais), comunidades Arduino/ESP32/Raspberry, Hackaday, r/arduino, r/3Dprinting, fórum Fritzing, Printables/Thingiverse (publicar caixas geradas com link), blogs e lojas de componentes (parcerias com pacotes de molde para kits).
- Preço inicial: **pagamento único** com desconto de lançamento e licença educacional gratuita para turmas (gera boca a boca).

**Fase 3 · Expansão (meses 4–12)**
- KiCad, STEP, envio ao fatiador, biblioteca de moldes colaborativa, inglês/espanhol.
- B2B: pacote para startups (CLI/API, biblioteca privada); educação: plano de aula e licenças de turma.
- Avaliar parceria com Fritzing e com fabricantes de módulos (caixa oficial gerada pelo app).

### Indicadores (KPIs)
Ativação (gerou uma caixa em até 30 min), retenção em 30 dias, conversão free→pago, taxa de arquivos que falham a importação, tempo médio até a primeira impressão, custo de suporte por usuário.

## 4.8 Viabilidade: veredicto

| Dimensão | Avaliação | Comentário |
|---|---|---|
| Necessidade real | **Alta** | Dor frequente e documentada (tutoriais, scripts, fóruns) |
| Diferenciação | **Média/Alta** | Ponte Fritzing→caixa + leitor FCStd + verificação integrada; replicável por quem tem recursos |
| Tamanho de mercado | **Médio** | Nicho dentro de um mercado grande; renda estimada de dezenas a poucas centenas de milhares de dólares/ano sem B2B |
| Custo de manutenção | **Baixo/Médio** | Rust, boa suíte de testes; formatos de terceiros e C++ exigem atenção |
| Risco técnico | **Médio** | Portabilidade não validada; segurança melhorou mas precisa de fuzz contínuo e jobs |
| Risco de plataforma | **Médio** | Fritzing/Fusion podem entrar no espaço |
| Prontidão para vender hoje | **Baixa** | Faltam licença, instalador, Windows/macOS, formato versionado, autosave |

**Veredicto:** **viável como produto de nicho**, com **janela de oportunidade de 12–18 meses** antes de a IA e os ECADs ocuparem o espaço. O caminho de menor risco é abrir o núcleo, vender o Pro e a educação, e usar a comunidade para crescer a biblioteca de moldes.

## 4.9 Fontes consultadas (pesquisa web de 2026-12-07)

- Fritzing: "Why we charge for Fritzing" (fritzing.org/download/why-we-charge); fritzing.org (versão 1.0.8, 12/ago/2026); Wikipedia (Fritzing); agregadores de preço (individual €8, apoiador €25) — *menor confiabilidade*.
- Autodesk Fusion: autodesk.com (Fusion for personal use; Fusion plan changes); functionalcad.com, vagon.io, activepieces.com (US$ 680/ano, US$ 85/mês, US$ 2.040 por 3 anos).
- Onshape: comparativos de preço (plano grátis com documentos públicos; Professional ~US$ 1.400/ano) — *menor confiabilidade*.
- Impressão 3D: Fortune Business Insights (US$ 23,41 bi em 2025); VoxelMatters via 3D Printing Journal; All3DP/CONTEXT (Bambu 37% do segmento de entrada); GlobeNewswire (1,2 mi de unidades Bambu em 2024); Ken Research (entrada +21%, profissional −29%); 3D Printing Industry/AMPOWER (cenário de ~30% a.a.); Market Research Future e Precedence Research (impressoras desktop).
- Alternativas de caixa: KiCad StepUp (wiki.freecad.org), YAPP Box Generator/generateBox (OpenSCAD), Hackaday.
- IA texto→CAD: zoo.dev; AdamCAD (YC W25, US$ 4,1 mi, out/2025); comparativos independentes.
- **Não verificado:** preço atual do SolidWorks e planos de IA do Fusion/SolidWorks; confirmar na tabela oficial antes de publicar qualquer comparação.
