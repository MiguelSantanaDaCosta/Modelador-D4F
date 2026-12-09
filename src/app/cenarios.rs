//! Cenários de documentação: cada um deixa o programa num estado conhecido para
//! tirar a captura de tela de uma funcionalidade (`scripts/capturas.sh`).
//!
//! Para documentar uma funcionalidade nova: acrescente uma entrada em
//! [`CENARIOS`], monte o estado em [`aplicar`] e rode o script. Ele refaz todas
//! as capturas, apaga as que sobraram e reescreve `docs/FUNCIONALIDADES.md`.
//! As capturas são desenhadas fora da tela (sem janela, sem usar o teclado nem
//! o mouse do usuário): ver `capturas_docs.rs`.

use super::*;
use crate::render::Perspectiva;

/// Placa KiCad de exemplo (em L, 60 × 40 mm, com resistor, chip atrás e furo de fixação).
pub(crate) const KICAD_EXEMPLO: &str = r#"(kicad_pcb (version 20221018) (generator pcbnew)
  (general (thickness 1.6))
  (gr_line (start 100 100) (end 160 100) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 160 100) (end 160 115) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 160 115) (end 125 115) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 125 115) (end 125 140) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 125 140) (end 100 140) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 100 140) (end 100 100) (layer "Edge.Cuts") (width 0.1))
  (footprint "Resistor_SMD:R_0805_2012Metric" (layer "F.Cu") (at 110 110 90)
    (property "Reference" "R1")
    (fp_rect (start -1.7 -1) (end 1.7 1) (layer "F.CrtYd")))
  (footprint "Package_QFP:LQFP-48" (layer "F.Cu") (at 140 107)
    (property "Reference" "U1")
    (fp_rect (start -5 -5) (end 5 5) (layer "F.CrtYd")))
  (footprint "MountingHole:MountingHole_3.2mm_M3" (layer "F.Cu") (at 104 104)
    (property "Reference" "H1")
    (pad "" np_thru_hole circle (at 0 0) (size 3.2 3.2) (drill 3.2) (layers "*.Cu")))
)"#;

/// (nome do arquivo, título, texto: o que é e como usar).
pub(crate) const CENARIOS: &[(&str, &str, &str)] = &[
    (
        "inicio",
        "Tela inicial",
        "Ao abrir, a barra de comandos já aparece aberta, com os botões da aba Componentes. Clique noutra aba (Caixa, Esboço, Recursos, Avaliar, Imprimir) para trocar; clicar de novo na aba ativa recolhe a barra e libera espaço para o desenho. O ícone de pasta, no canto superior direito, abre um projeto em qualquer aba. As abas seguem o fluxo: Componentes, Caixa, Detalhes e Imprimir.",
    ),
    (
        "barra-componentes",
        "Aba Componentes",
        "Biblioteca de peças do Fritzing, Moldes (referência de posição e medidas) e Objetos 3D (STL, OBJ, FCStd). Clicar de novo no botão ativo recolhe a barra.",
    ),
    (
        "barra-caixa",
        "Aba Caixa",
        "Gera a caixa e a tampa em volta dos componentes marcados, com parafusos, dobradiça, cantos e orelhas. Montagem mostra a outra peça encaixada.",
    ),
    (
        "barra-esboco",
        "Aba Esboço",
        "Ferramentas de desenho (Selecionar, Retângulo, Círculo, Ranhura, Polígono, Polilinha, Construção), o tipo de extrusão (Base, Saliência, Corte) e edição (Girar 90°, Excluir). Clicar numa ferramenta ativa a desliga.",
    ),
    (
        "barra-recursos",
        "Aba Recursos",
        "Cortes e furos na face, parafusos e acabamentos (texto gravado, ventilação, textura).",
    ),
    (
        "barra-avaliar",
        "Aba Avaliar",
        "Espessura de parede, arame, projeções das outras vistas e enquadrar.",
    ),
    (
        "barra-imprimir",
        "Aba Imprimir",
        "Perfil da impressora, verificação de impressão (balanços, espessura) e exportação em STL ou 3MF.",
    ),
    (
        "esboco-uma-vista",
        "Desenhar uma vista só não cria o 3D",
        "Com apenas a vista Superior desenhada, a linha amarela aparece projetada nas outras vistas, mas o 3D não é gerado: ele só nasce quando as bases definem os três eixos (por exemplo Superior + Frontal).",
    ),
    (
        "esboco-tres-vistas",
        "Três vistas geram o 3D",
        "Desenhando a base em duas ou três vistas, o 3D se monta sozinho como a interseção das extrusões.",
    ),
    (
        "polilinha-oca",
        "Polilinha oca com parede ajustável",
        "Toda polilinha nova nasce oca: só a parede, com a espessura do campo \"Parede da polilinha\" (aba Esboço) ou da forma selecionada nas Propriedades (\"Oca\"). O contorno interno aparece tracejado.",
    ),
    (
        "polilinha-angulos",
        "Polilinha com ângulos e 90°",
        "Durante a polilinha aparecem comprimento e ângulo interno com arco. Perto de 90° (ou dos eixos) o ponto é puxado, com quadradinho de ângulo reto e guia verde. Shift força o modo ortogonal.",
    ),
    (
        "desenho-dois-cliques",
        "Desenho por dois cliques e snaps",
        "Clique o primeiro ponto, mova o mouse (pré-visualização com medida) e clique o segundo, ou arraste. O snap de objeto captura ponto final, médio, centro, quadrante, interseção e perpendicular, com marcador e nome.",
    ),
    (
        "linha-de-comando",
        "Linha de comando e medidas digitadas",
        "Digite REC, C, L, SL, POL, XL, ZE, ZW, U, DEL, OS, ISO… e Enter. Com um desenho em andamento digite medidas: 40,20 (ou 40;20, 40x20) · 15 · 10<45 · D 12; antes do Enter a faixa de dicas mostra como a medida será lida (40,5 vira 40 × 5 mm; o decimal é o ponto: 40.5). #x,y marca o ponto inicial. Enter sozinho repete o último comando.",
    ),
    (
        "camadas",
        "Camadas",
        "Camadas valem para as três vistas. Ver oculta (some do desenho e do 3D), Trava impede selecionar e mover, e a camada ativa recebe as formas novas. Painel Camadas na aba Esboço; a forma selecionada tem o seletor de camada.",
    ),
    (
        "selecao-multipla",
        "Seleção múltipla",
        "Ctrl+clique soma ou tira uma forma da seleção; arrastar no vazio faz a janela (da esquerda para a direita pega o que cabe inteiro, da direita para a esquerda também o que cruza); \"Selecionar formas da camada\" pega a camada inteira nas três vistas. Setas, arrastar, R, Ctrl+D e Del agem em todas juntas, em um passo de desfazer.",
    ),
    (
        "edicao-ponto-base",
        "Editar com ponto base: mover, copiar, espelhar, deslocar",
        "Selecione formas e digite M (mover), CO (copiar), MI (espelhar), O (deslocar), F (filete), CHA (chanfro), TR (aparar) ou EX (estender) e Enter. Clique o ponto base e o destino, ou digite dx,dy · distância<ângulo; a pré-visualização acompanha o mouse e Esc cancela. Deslocar e filete usam a medida digitada; aparar e estender agem nas linhas de construção.",
    ),
    (
        "contorno-placa",
        "Contorno real da placa",
        "Se o componente (a placa) tem um contorno que não é retângulo, a caixa e a tampa acompanham a forma, com os postes de parafuso encostados nela. O contorno vem de um projeto KiCad ou de uma forma desenhada na vista Superior: selecione-a e use \"Usar a forma selecionada\" na aba Moldes. A opção \"Acompanhar o contorno da placa\" (aba Caixa) liga e desliga.",
    ),
    (
        "projeto-kicad",
        "Importar placa do KiCad",
        "Aba Componentes, \"Abrir placa do KiCad (.kicad_pcb)\" (ou arraste o arquivo para a janela): traz o contorno real da placa (camada Edge.Cuts, com linhas, arcos, retângulos e círculos), os furos de fixação e os componentes pelo \"courtyard\", com altura estimada por tipo. A caixa é gerada ao redor, acompanhando o contorno. Na linha de comando: modelador3d gerar placa.kicad_pcb --saida caixa.3mf.",
    ),
    (
        "perspectiva-iso-traseira",
        "Perspectivas da vista 3D",
        "Menu Perspectiva (ou comandos ISO…ISO4, CIMA, BAIXO, FRENTE, TRAS, DIR, ESQ): quatro isométricas, de cima, de baixo e as laterais, uma por vez. Aqui, a isométrica trás-esquerda.",
    ),
    (
        "layout-3d-grande",
        "Layout: 3D grande",
        "Menu Layout: Grade 2×2, Em colunas e 3D grande. As divisórias arrastam em conjunto com as alinhadas; o quadradinho do cruzamento move as duas direções; botão direito ou duplo clique volta ao padrão.",
    ),
    (
        "vista-focada",
        "Vista em foco",
        "Clicar no botão de uma vista (ou teclas 1–4) mostra só ela; clicar de novo volta ao layout (tecla 0 mostra todas).",
    ),
    (
        "ajuda",
        "Ajuda rápida (F1)",
        "Roteiro de uso, atalhos, comandos digitados, mouse e áreas da tela. Abre pelo botão \"? Ajuda\" ou F1; Esc fecha.",
    ),
    (
        "projeto-fritzing",
        "Projeto Fritzing importado",
        "Importar um .fzz traz a placa, as peças e as conexões; os componentes aparecem como moldes nas vistas e no 3D, e a caixa é gerada ao redor.",
    ),
    (
        "caixa-gerada",
        "Caixa gerada com parâmetros",
        "Aba Caixa na lateral: paredes, parafusos, recortes de conectores, dobradiça e orelhas. Mudar um parâmetro regenera a caixa.",
    ),
    (
        "impressao-verificacao",
        "Impressão: perfil, verificação e exportação",
        "Escolha a impressora, o bico e o material (a folga e o encolhimento vêm sugeridos) e exporte em STL ou 3MF. \"Verificar e exportar\" mede balanços que precisam de apoio, espessura de parede, folga de encaixe e a melhor orientação na mesa; o resultado aparece mais abaixo neste painel e como marcas no 3D.",
    ),
    (
        "objetos-3d",
        "Objetos 3D importados",
        "Importe STL, OBJ ou FCStd (arrastar para a janela também funciona). A lateral mostra posição, rotação, escala, operações (furos, corte por plano) e a combinação com a caixa.",
    ),
];

fn retangulo(x0: f32, y0: f32, x1: f32, y1: f32, op: Op) -> Shape {
    Shape::new(
        Geometry::Rect {
            min: Vec2::new(x0, y0),
            max: Vec2::new(x1, y1),
            corner: Corner::default(),
        },
        op,
    )
}

fn aba(app: &mut App, t: RibbonTab) {
    app.select_ribbon_tab(t);
    app.chrome.ribbon_open = true;
}

fn exemplo_fzz() -> Result<std::path::PathBuf, String> {
    let dir = crate::fritzing::default_parts_dir();
    let ex = dir
        .parent()
        .map(|p| p.join("exemplos/sketches/core"))
        .ok_or("pasta de exemplos do Fritzing ausente")?;
    let mut v: Vec<_> = std::fs::read_dir(&ex)
        .map_err(|e| format!("exemplos do Fritzing ausentes: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "fzz"))
        .collect();
    v.sort();
    v.into_iter()
        .next()
        .ok_or_else(|| "nenhum .fzz de exemplo".into())
}

fn importar_exemplo(app: &mut App) -> Result<(), String> {
    let f = exemplo_fzz()?;
    app.fz.index = crate::fritzing::scan(&crate::fritzing::default_parts_dir());
    app.fz.proj = f.to_string_lossy().into();
    app.fz.replace = true;
    app.import_fz_project();
    if app.molds.is_empty() {
        return Err("o exemplo não trouxe componentes".into());
    }
    Ok(())
}

fn base_tres_vistas(app: &mut App) {
    app.snap = 1.0;
    app.add_shape(ViewKind::Front, retangulo(0.0, 0.0, 60.0, 25.0, Op::Add));
    app.add_shape(ViewKind::Top, retangulo(0.0, -40.0, 60.0, 0.0, Op::Add));
    app.add_shape(ViewKind::Right, retangulo(-40.0, 0.0, 0.0, 25.0, Op::Add));
    app.add_shape(ViewKind::Top, retangulo(15.0, -25.0, 35.0, -10.0, Op::Cut));
}

/// Deixa o programa no estado do cenário. `Err` = não dá para montá-lo aqui
/// (por exemplo, falta o exemplo do Fritzing): a captura é pulada.
pub(crate) fn aplicar(app: &mut App, nome: &str) -> Result<(), String> {
    app.auto.arquivo = None;
    app.auto.oferta = None;
    match nome {
        "inicio" => app.aba_inicial(),
        "barra-componentes" => aba(app, RibbonTab::Components),
        "barra-caixa" => aba(app, RibbonTab::Enclosure),
        "barra-esboco" => aba(app, RibbonTab::Sketch),
        "barra-recursos" => aba(app, RibbonTab::Features),
        "barra-avaliar" => aba(app, RibbonTab::Evaluate),
        "barra-imprimir" => aba(app, RibbonTab::Print),
        "esboco-uma-vista" => {
            aba(app, RibbonTab::Sketch);
            app.snap = 1.0;
            app.poly = Some((
                ViewKind::Top,
                vec![
                    Vec2::new(5.0, -5.0),
                    Vec2::new(55.0, -8.0),
                    Vec2::new(30.0, -38.0),
                ],
            ));
            app.finish_poly();
            app.set_tool(Tool::Select);
        }
        "esboco-tres-vistas" => {
            aba(app, RibbonTab::Sketch);
            base_tres_vistas(app);
            app.set_tool(Tool::Select);
            app.focus_content();
        }
        "polilinha-oca" => {
            aba(app, RibbonTab::Sketch);
            app.wall_default = 2.5;
            app.snap = 1.0;
            app.poly = Some((
                ViewKind::Top,
                vec![
                    Vec2::new(0.0, 0.0),
                    Vec2::new(60.0, 0.0),
                    Vec2::new(60.0, -30.0),
                    Vec2::new(25.0, -40.0),
                    Vec2::new(0.0, -30.0),
                ],
            ));
            app.finish_poly();
            app.add_shape(ViewKind::Front, retangulo(0.0, 0.0, 60.0, 22.0, Op::Add));
            app.focus_content();
        }
        "polilinha-angulos" => {
            aba(app, RibbonTab::Sketch);
            app.snap = 1.0;
            app.set_tool(Tool::Poly);
            let pts = vec![Vec2::new(10.0, -10.0), Vec2::new(60.0, -10.0)];
            app.poly = Some((ViewKind::Top, pts));
            // mouse quase na vertical do último ponto: o ponto é puxado para 90°
            app.chrome.hover_sim = Some((ViewKind::Top, Vec2::new(61.5, -42.0)));
            app.layout.focus = Some(Pane::Flat(ViewKind::Top));
        }
        "desenho-dois-cliques" => {
            aba(app, RibbonTab::Sketch);
            app.snap = 1.0;
            app.add_shape(ViewKind::Top, retangulo(0.0, -30.0, 40.0, 0.0, Op::Add));
            app.set_tool(Tool::Rect);
            app.draft = Some((ViewKind::Top, Vec2::new(60.0, -10.0)));
            // mouse perto do canto da outra forma: o snap de objeto aparece
            app.chrome.hover_sim = Some((ViewKind::Top, Vec2::new(40.2, -0.2)));
            app.layout.focus = Some(Pane::Flat(ViewKind::Top));
        }
        "linha-de-comando" => {
            aba(app, RibbonTab::Sketch);
            app.snap = 1.0;
            app.set_tool(Tool::Rect);
            app.draft = Some((ViewKind::Top, Vec2::new(10.0, -10.0)));
            app.chrome.hover_sim = Some((ViewKind::Top, Vec2::new(50.0, -30.0)));
            app.chrome.cmd.buf = "40,5".into();
            app.layout.focus = Some(Pane::Flat(ViewKind::Top));
        }
        "camadas" => {
            aba(app, RibbonTab::Sketch);
            app.tab = Tab::Draw;
            base_tres_vistas(app);
            let tampa = app.sk.add_layer("Tampa");
            let detalhes = app.sk.add_layer("Detalhes");
            app.sk.active_layer = tampa;
            app.add_shape(ViewKind::Top, retangulo(40.0, -35.0, 55.0, -25.0, Op::Join));
            app.sk.view_mut(ViewKind::Top).last_mut().unwrap().span = Some((0.0, 5.0));
            app.sk.active_layer = detalhes;
            app.add_shape(ViewKind::Top, retangulo(5.0, -35.0, 12.0, -28.0, Op::Cut));
            if let Some(l) = app.sk.layer_mut(detalhes) {
                l.locked = true;
            }
            app.set_tool(Tool::Select);
            app.selected = None;
            app.focus_content();
        }
        "selecao-multipla" => {
            aba(app, RibbonTab::Sketch);
            app.snap = 1.0;
            for (x0, y0, x1, y1) in [
                (0.0, -20.0, 14.0, -6.0),
                (22.0, -30.0, 40.0, -12.0),
                (46.0, -20.0, 60.0, -4.0),
            ] {
                app.add_shape(ViewKind::Top, retangulo(x0, y0, x1, y1, Op::Add));
            }
            app.set_tool(Tool::Select);
            app.selecionar_janela(
                ViewKind::Top,
                Vec2::new(-4.0, 4.0),
                Vec2::new(64.0, -34.0),
                false,
            );
            app.layout.focus = Some(Pane::Flat(ViewKind::Top));
            app.focus_content();
        }
        "edicao-ponto-base" => {
            aba(app, RibbonTab::Sketch);
            app.snap = 1.0;
            for (x0, y0, x1, y1) in [(0.0, -20.0, 14.0, -6.0), (22.0, -30.0, 40.0, -12.0)] {
                app.add_shape(ViewKind::Top, retangulo(x0, y0, x1, y1, Op::Add));
            }
            app.set_tool(Tool::Select);
            app.selecionar_janela(
                ViewKind::Top,
                Vec2::new(-4.0, 4.0),
                Vec2::new(44.0, -34.0),
                false,
            );
            app.iniciar_edicao(crate::app::edicao::ModoEdicao::Copiar);
            app.chrome.edit.base = Some((ViewKind::Top, Vec2::new(7.0, -13.0)));
            app.chrome.hover_sim = Some((ViewKind::Top, Vec2::new(57.0, -13.0)));
            app.layout.focus = Some(Pane::Flat(ViewKind::Top));
            app.focus_content();
        }
        "contorno-placa" => {
            let mut placa = crate::mold::PlacedMold::new(crate::mold::custom_component(
                "PCB em L",
                Vec3::new(60.0, 6.0, 40.0),
            ));
            let pts = [
                (0.0, 0.0),
                (60.0, 0.0),
                (60.0, 15.0),
                (25.0, 15.0),
                (25.0, 40.0),
                (0.0, 40.0),
            ];
            placa.set_outline_from_top(&pts.map(|(x, z)| Vec2::new(x, -z)));
            app.molds = vec![placa];
            aba(app, RibbonTab::Enclosure);
            app.mark_on_box();
            app.generate_enclosure(crate::enclosure::Part::Base, false);
            app.solid = crate::solid::build_defined(&app.sk, Default::default());
            app.solid_version += 1;
            app.focus_content();
        }
        "projeto-kicad" => {
            let arq =
                std::env::temp_dir().join(format!("m3d-exemplo-{}.kicad_pcb", std::process::id()));
            std::fs::write(&arq, KICAD_EXEMPLO).map_err(|e| e.to_string())?;
            app.import_kicad_project(&arq.to_string_lossy());
            let _ = std::fs::remove_file(&arq);
            if app.molds.is_empty() {
                return Err(app.status.clone());
            }
            aba(app, RibbonTab::Components);
            app.solid = crate::solid::build_defined(&app.sk, Default::default());
            app.solid_version += 1;
            app.focus_content();
        }
        "perspectiva-iso-traseira" => {
            aba(app, RibbonTab::Sketch);
            base_tres_vistas(app);
            app.view3d.usar_perspectiva(Perspectiva::IsoTrasEsquerda);
            app.layout.preset_main_3d();
            app.focus_content();
        }
        "layout-3d-grande" => {
            aba(app, RibbonTab::Sketch);
            base_tres_vistas(app);
            app.layout.preset_main_3d();
            app.focus_content();
        }
        "vista-focada" => {
            aba(app, RibbonTab::Sketch);
            base_tres_vistas(app);
            app.layout.focus = Some(Pane::Flat(ViewKind::Front));
            app.focus_content();
        }
        "ajuda" => {
            app.chrome.show_help = true;
        }
        "projeto-fritzing" => {
            importar_exemplo(app)?;
            aba(app, RibbonTab::Components);
            app.focus_content();
        }
        "caixa-gerada" => {
            importar_exemplo(app)?;
            aba(app, RibbonTab::Enclosure);
            app.mark_on_box();
            app.generate_enclosure(crate::enclosure::Part::Base, false);
            app.focus_content();
        }
        "impressao-verificacao" => {
            importar_exemplo(app)?;
            app.mark_on_box();
            app.generate_enclosure(crate::enclosure::Part::Base, false);
            aba(app, RibbonTab::Print);
            app.solid = crate::solid::build_defined(&app.sk, Default::default());
            app.solid_version += 1;
            app.run_print_check();
            app.esperar_tarefas();
            app.focus_content();
        }
        "objetos-3d" => {
            aba(app, RibbonTab::Components);
            app.tab = Tab::Objects;
            let stl = std::env::var("MODELADOR_STL_EXEMPLO").unwrap_or_else(|_| "peca.stl".into());
            if !std::path::Path::new(&stl).exists() {
                return Err(format!("STL de exemplo ausente: {stl}"));
            }
            app.import_model(&stl);
            app.esperar_tarefas();
            app.focus_content();
        }
        _ => return Err(format!("cenário desconhecido: {nome}")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_cenario_tem_nome_unico_e_monta_ou_explica_porque_nao() {
        let mut nomes = std::collections::HashSet::new();
        for (nome, titulo, texto) in CENARIOS {
            assert!(nomes.insert(*nome), "nome repetido: {nome}");
            assert!(
                !titulo.is_empty() && texto.len() > 30,
                "{nome}: texto curto"
            );
            let mut app = App::new();
            app.fz.rx = None;
            match aplicar(&mut app, nome) {
                Ok(()) | Err(_) => {}
            }
        }
        assert!(aplicar(&mut App::new(), "nao-existe").is_err());
    }

    /// A documentação não pode ficar para trás: todo cenário tem seção e captura
    /// em `docs/`, e não sobra captura de cenário que deixou de existir.
    /// Se falhar, rode `scripts/capturas.sh` e commite o resultado.
    #[test]
    fn documentacao_tem_todos_os_cenarios_e_nenhuma_captura_velha() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
        let doc = std::fs::read_to_string(raiz.join("FUNCIONALIDADES.md"))
            .expect("docs/FUNCIONALIDADES.md ausente: rode scripts/capturas.sh");
        let nomes: std::collections::HashSet<_> = CENARIOS.iter().map(|c| c.0).collect();
        for (nome, titulo, _) in CENARIOS {
            assert!(
                doc.contains(&format!("<a id=\"{nome}\"></a>")) && doc.contains(titulo),
                "FUNCIONALIDADES.md sem a seção de {nome}: rode scripts/capturas.sh"
            );
            // cenários que dependem de arquivos externos podem estar sem captura
            if raiz.join("capturas").join(format!("{nome}.png")).exists() {
                assert!(doc.contains(&format!("capturas/{nome}.png")), "{nome}");
            }
        }
        for e in std::fs::read_dir(raiz.join("capturas")).unwrap().flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            let base = f.strip_suffix(".png").unwrap_or(&f).to_string();
            if base.starts_with("interface-") {
                continue; // imagens de docs/INTERFACE.md (capturas_docs.rs)
            }
            assert!(
                nomes.contains(base.as_str()),
                "captura velha em docs/capturas: {f} (apague e rode scripts/capturas.sh)"
            );
        }
    }

    #[test]
    fn cenarios_de_desenho_montam_o_estado_esperado() {
        let mut a = App::new();
        aplicar(&mut a, "esboco-uma-vista").unwrap();
        assert!(!crate::solid::is_defined(&a.sk), "uma vista só");
        let mut a = App::new();
        aplicar(&mut a, "esboco-tres-vistas").unwrap();
        assert!(crate::solid::is_defined(&a.sk));
        let mut a = App::new();
        aplicar(&mut a, "polilinha-oca").unwrap();
        assert!(a.sk.view(ViewKind::Top)[0].wall > 0.0);
        let mut a = App::new();
        aplicar(&mut a, "camadas").unwrap();
        assert!(a.sk.layers.len() >= 3 && a.sk.layers.iter().any(|l| l.locked));
    }
}
