//! Testes da interface de componentes (Fritzing) que precisam do `App`.
//! Ficam aqui, e não em `features/fritzing`, para a lógica não depender da interface.

use crate::fritzing::*;
use std::collections::HashMap;
use std::path::PathBuf;

fn test_part(id: &str, title: &str) -> PartInfo {
    let fz = FzpData {
        id: id.into(),
        title: title.into(),
        tags: vec![],
        family: "Sensor".into(),
        package: "THT".into(),
        pcb_image: Some("pcb/test.svg".into()),
        schematic_image: None,
        breadboard_image: None,
        icon_image: None,
        pin_names: HashMap::new(),
        buses: vec![],
    };
    let mut images = HashMap::new();
    images.insert(
        PreviewKind::Pcb,
        ImageSource {
            path: None,
            inline: Some(r#"<svg width="10mm" height="5mm"></svg>"#.into()),
        },
    );
    PartInfo::build(fz, images)
}

#[test]
fn drop_de_peca_fritzing_centraliza_no_cursor() {
    use glam::Vec2;
    let mut app = crate::App::new();
    app.fz.rx = None;
    let fz = FzpData {
        id: "drop-teste".into(),
        title: "Sensor de drop".into(),
        tags: vec![],
        family: "Sensor".into(),
        package: "THT".into(),
        pcb_image: Some("pcb/drop.svg".into()),
        schematic_image: None,
        breadboard_image: None,
        icon_image: None,
        pin_names: HashMap::new(),
        buses: vec![],
    };
    let mut images = HashMap::new();
    images.insert(
        PreviewKind::Pcb,
        ImageSource {
            path: None,
            inline: Some("<svg width=\"10mm\" height=\"5mm\"></svg>".into()),
        },
    );
    app.fz.index.add(PartInfo::build(fz, images));
    app.drop_payload(
        crate::DragPayload::Fritzing(0),
        crate::sketch::ViewKind::Top,
        Vec2::new(30.0, -20.0),
        0.0,
    );
    let m = app.molds.last().expect("molde adicionado");
    assert!((m.pos.x - 25.0).abs() < 1e-4, "x={}", m.pos.x);
    assert!((m.pos.z - 17.5).abs() < 1e-4, "z={}", m.pos.z);
    assert!(
        m.comp.height_guessed,
        "drop sem altura explícita é estimado"
    );
    assert_eq!(app.sel_mold, Some(0));

    // Altura igual à estimativa continua marcada; um valor diferente é
    // considerado conferido pelo usuário.
    let idx = app.add_fz_part(0, Some(10.0), None).unwrap();
    assert!(app.molds[idx].comp.height_guessed);
    let idx = app.add_fz_part(0, Some(12.0), None).unwrap();
    assert!(!app.molds[idx].comp.height_guessed);
}

#[test]
fn adicionar_peca_fritzing_registra_um_unico_undo() {
    let mut app = crate::App::new();
    app.fz.rx = None;
    app.fz.index.add(test_part("undo-teste", "Peça undo"));
    let undo = app.history.undo.len();

    assert!(app.add_fz_part(usize::MAX, None, None).is_none());
    assert_eq!(
        app.history.undo.len(),
        undo,
        "índice inválido não entra no histórico"
    );
    assert!(app.molds.is_empty());

    let idx = app.add_fz_part(0, None, None).expect("peça adicionada");
    assert_eq!(idx, 0);
    assert_eq!(app.history.undo.len(), undo + 1);
    assert_eq!(app.molds.len(), 1);

    app.do_undo();
    assert!(app.molds.is_empty());
    assert_eq!(app.history.undo.len(), undo);
}

#[test]
fn drop_de_peca_inexistente_nao_altera_projeto_nem_undo() {
    use glam::Vec2;
    let mut app = crate::App::new();
    app.fz.rx = None;
    let undo = app.history.undo.len();
    app.drop_payload(
        crate::DragPayload::Fritzing(42),
        crate::sketch::ViewKind::Top,
        Vec2::ZERO,
        0.0,
    );
    assert_eq!(app.history.undo.len(), undo);
    assert!(app.molds.is_empty());
}

#[test]
fn reindexar_limpa_lista_selecao_e_previa_antes_de_concluir() {
    let mut app = crate::App::new();
    app.fz.rx = None;
    app.fz.index.add(test_part("reindex-teste", "Peça reindex"));
    app.fz.results = vec![0];
    app.fz.sel = Some(0);
    app.fz.preview_large = Some((0, PreviewKind::Pcb));
    app.fz.dir = std::env::temp_dir()
        .join(format!("modelador3d-vazio-{}", std::process::id()))
        .to_string_lossy()
        .into_owned();

    app.start_index();
    assert!(app.fz.index.parts.is_empty());
    assert!(app.fz.results.is_empty());
    assert_eq!(app.fz.sel, None);
    assert!(app.fz.preview_large.is_none());
    assert!(app.fz.rx.is_some());
}

#[test]
fn concluir_reindexacao_fecha_previa_antiga() {
    let mut app = crate::App::new();
    app.fz.rx = None;
    app.fz.preview_large = Some((0, PreviewKind::Pcb));
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(Index::default()).unwrap();
    app.fz.rx = Some(rx);

    app.poll_index(&crate::egui::Context::default());
    assert!(app.fz.rx.is_none());
    assert!(app.fz.preview_large.is_none());
}

#[test]
fn interface_mostra_previas_sem_janela() {
    let mut app = crate::App::new();
    app.fz.rx = None;
    let fz = parse_fzp(
        r#"<module moduleId="previa"><title>Sensor de teste</title>
              <properties><property name="family">Sensor</property></properties>
              <views><pcbView><layers image="pcb/p.svg"/></pcbView></views></module>"#,
    )
    .unwrap();
    let mut images = HashMap::new();
    images.insert(
            PreviewKind::Pcb,
            ImageSource {
                path: None,
                inline: Some(
                    r##"<svg width="10mm" height="5mm"><rect width="10" height="5" fill="#284"/></svg>"##
                        .into(),
                ),
            },
        );
    images.insert(
            PreviewKind::Breadboard,
            ImageSource {
                path: None,
                inline: Some(
                    r##"<svg width="10mm" height="5mm"><circle cx="5" cy="2.5" r="2" fill="#c33"/></svg>"##
                        .into(),
                ),
            },
        );
    images.insert(
        PreviewKind::Schematic,
        ImageSource {
            path: None,
            inline: Some(
                r##"<svg width="10mm" height="5mm"><path d="M1 1 L9 4" stroke="#000"/></svg>"##
                    .into(),
            ),
        },
    );
    app.fz.index.add(PartInfo::build(fz, images));
    app.fz.results = app.fz.index.search("", 10);
    app.fz.sel = Some(0);
    app.tab = crate::Tab::Fritz;
    let ctx = crate::egui::Context::default();
    let mut out = ctx.run_ui(
        crate::egui::RawInput {
            screen_rect: Some(crate::egui::Rect::from_min_size(
                crate::egui::Pos2::ZERO,
                crate::egui::vec2(1200.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    out.textures_delta.clear();
    assert!(app.fz.preview_cache.len() >= 2, "prévias não foram geradas");
    app.fz.preview_large = Some((0, PreviewKind::Schematic));
    let mut out = ctx.run_ui(
        crate::egui::RawInput {
            screen_rect: Some(crate::egui::Rect::from_min_size(
                crate::egui::Pos2::ZERO,
                crate::egui::vec2(1200.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    out.textures_delta.clear();
    assert!(!out.shapes.is_empty(), "janela de prévia não desenhou");
}

#[test]
fn rasteriza_esquema_com_fundo_claro() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm">
          <rect x="5" y="5" width="30" height="20" fill="#111"/></svg>"##;
    let px = render_svg(svg, 80, 60, [255, 255, 255, 255]).unwrap();
    assert_eq!(px.len(), 80 * 60 * 4);
    assert_eq!(&px[0..4], &[255, 255, 255, 255]);
    assert!(
        px.as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] < 60 && p[3] == 255),
        "o desenho não apareceu"
    );
}

#[test]
fn altura_estimada_por_tipo() {
    assert_eq!(guess_height("Electrolytic Capacitor", "", ""), 11.0);
    assert_eq!(guess_height("IC", "", "DIP-8"), 4.5);
    assert_eq!(guess_height("Coisa", "", ""), 10.0);
}

fn parts_dir() -> Option<PathBuf> {
    let d = default_parts_dir();
    d.join("core").exists().then_some(d)
}

#[test]
fn indexa_biblioteca_real_e_acha_arduino_uno() {
    let Some(d) = parts_dir() else { return };
    let idx = scan(&d);
    assert!(idx.parts.len() > 1000, "só {} peças", idx.parts.len());
    let hits = idx.search("arduino uno", 10);
    assert!(!hits.is_empty());
    let uno = hits
        .iter()
        .map(|&i| &idx.parts[i])
        .find(|p| p.title.contains("Uno"))
        .unwrap();
    let (w, h) = uno.size_mm.unwrap();
    assert!(
        (w - 68.6).abs() < 1.5 && (h - 53.3).abs() < 1.5,
        "{w} x {h}"
    );
    let c = to_component(uno).unwrap();
    assert!(!c.pins.is_empty(), "sem pinos");
}

#[test]
fn importa_projeto_fzz_real() {
    let Some(d) = parts_dir() else { return };
    let ex = d
        .parent()
        .unwrap()
        .join("exemplos/sketches/core/VoltageRegulator_7800series.fzz");
    if !ex.exists() {
        return;
    }
    let idx = scan(&d);
    let imp = import_fzz(&ex, &idx).unwrap();
    let (bw, bh) = imp.board.unwrap();
    assert!(
        (bw - 32.97).abs() < 0.1 && (bh - 18.77).abs() < 0.1,
        "{bw} {bh}"
    );
    assert!(imp.molds.len() >= 3, "{} moldes", imp.molds.len());
    assert!(imp.wires > 0);
    // as peças ficam sobre a placa
    let board = &imp.molds[0];
    let (lo, hi) = board.body_box();
    for m in &imp.molds[1..] {
        let (plo, _) = m.body_box();
        assert!(
            plo.x > lo.x - 8.0 && plo.x < hi.x + 8.0 && plo.z > lo.z - 8.0 && plo.z < hi.z + 8.0,
            "{} em {plo:?}",
            m.comp.name
        );
    }
}
