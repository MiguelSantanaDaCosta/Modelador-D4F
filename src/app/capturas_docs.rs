//! Gera as capturas de `docs/capturas/` **sem abrir janela**: a interface é
//! desenhada fora da tela (egui_kittest + wgpu). Não usa o monitor, o teclado
//! nem o mouse do usuário. Rode por `scripts/capturas.sh`.

use super::*;
use egui_kittest::Harness;

/// Fontes do sistema com os símbolos da interface (▶ ▼ ✓ ›...), que a fonte
/// embutida do egui não tem. `FONTE_FALLBACK` indica outra.
fn fonte_de_reserva() -> Option<Vec<u8>> {
    let candidatas = [
        std::env::var("FONTE_FALLBACK").unwrap_or_default(),
        "/usr/share/fonts/TTF/DejaVuSans.ttf".into(),
        "/usr/share/fonts/dejavu/DejaVuSans.ttf".into(),
        "/usr/share/fonts/TTF/JetBrainsMonoNerdFontPropo-Regular.ttf".into(),
        "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf".into(),
    ];
    candidatas.iter().find_map(|c| std::fs::read(c).ok())
}

const LARGURA: f32 = 1500.0;
const ALTURA: f32 = 900.0;

/// `CENARIOS=a,b` limita a rodada; `SAIDA` troca a pasta (padrão `docs/capturas`).
#[test]
#[ignore]
fn gerar_capturas_da_documentacao() {
    let saida = std::path::PathBuf::from(
        std::env::var("SAIDA")
            .unwrap_or_else(|_| format!("{}/docs/capturas", env!("CARGO_MANIFEST_DIR"))),
    );
    std::fs::create_dir_all(&saida).unwrap();
    let so: Option<Vec<String>> = std::env::var("CENARIOS")
        .ok()
        .map(|v| v.split(',').map(|s| s.trim().to_string()).collect());
    for (nome, _, _) in CENARIOS {
        if so.as_ref().is_some_and(|l| !l.iter().any(|x| x == nome)) {
            continue;
        }
        let mut app = App::new();
        app.fz.rx = None;
        let destino = saida.join(format!("{nome}.png"));
        if let Err(e) = cenarios::aplicar(&mut app, nome) {
            let _ = std::fs::remove_file(&destino);
            println!("PULADO {nome}: {e}");
            continue;
        }
        let reserva = fonte_de_reserva();
        let tem_reserva = reserva.is_some();
        let mut b = Harness::builder()
            .with_size(egui::vec2(LARGURA, ALTURA))
            .wgpu()
            // a acessibilidade do app é o item D1 do roteiro; aqui só interessa a imagem
            .with_accessibility_check(false)
            .with_context_setup(move |ctx| {
                if let Some(bytes) = reserva {
                    let mut f = egui::FontDefinitions::default();
                    f.font_data.insert(
                        "reserva".into(),
                        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                    );
                    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                        f.families.entry(fam).or_default().push("reserva".into());
                    }
                    ctx.set_fonts(f);
                }
            });
        if !tem_reserva {
            b = b.allow_missing_glyphs();
        }
        let mut h = b.build_ui_state(|ui, app: &mut App| app.draw_ui(ui), app);
        h.run_steps(12);
        match h.render() {
            Ok(img) => {
                img.save(&destino).expect("gravar PNG");
                println!("OK {nome}");
            }
            Err(e) => panic!("não foi possível desenhar {nome} fora da tela: {e}"),
        }
    }
}

/// Medidas do layout que os números do mapa da interface (docs/INTERFACE.md)
/// assumem, para a janela de 1500 x 900. Se a interface mudar, este teste
/// avisa para refazer os números do mapa e o texto do documento.
const AREA_DAS_VISTAS: (f32, f32, f32, f32) = (283.0, 226.0, 1267.0, 860.0);

fn renderizar(
    app: App,
    w: f32,
    h: f32,
    sobre: Option<fn(&egui::Context, &App)>,
) -> (App, Vec<u8>, usize, usize) {
    let reserva = fonte_de_reserva();
    let mut b = Harness::builder()
        .with_size(egui::vec2(w, h))
        .wgpu()
        .with_accessibility_check(false)
        .with_context_setup(move |ctx| {
            if let Some(bytes) = reserva {
                let mut f = egui::FontDefinitions::default();
                f.font_data.insert(
                    "reserva".into(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                );
                for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    f.families.entry(fam).or_default().push("reserva".into());
                }
                ctx.set_fonts(f);
            }
        });
    b = b.allow_missing_glyphs();
    let mut hn = b.build_ui_state(
        move |ui, app: &mut App| {
            app.draw_ui(ui);
            if let Some(f) = sobre {
                f(ui.ctx(), app);
            }
        },
        app,
    );
    hn.run_steps(12);
    let img = hn.render().expect("desenhar fora da tela");
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let dados = img.into_raw();
    // devolve o App (o estado final) e os pixels RGBA
    let app = std::mem::replace(hn.state_mut(), App::sem_janela());
    (app, dados, iw, ih)
}

fn salvar_recorte(
    dados: &[u8],
    iw: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    destino: &std::path::Path,
) {
    let mut pm = resvg::tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
    for r in 0..h {
        let ini = ((y + r) * iw + x) * 4;
        pm.data_mut()[r * w * 4..(r + 1) * w * 4].copy_from_slice(&dados[ini..ini + w * 4]);
    }
    pm.save_png(destino).expect("gravar recorte");
}

/// Marcador numerado do mapa da interface.
fn marcador(ctx: &egui::Context, n: u32, r: egui::Rect, c: egui::Pos2) {
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("mapa"),
    ));
    let cor = egui::Color32::from_rgb(255, 140, 0);
    p.rect_stroke(
        r,
        2.0,
        egui::Stroke::new(2.0, cor),
        egui::StrokeKind::Inside,
    );
    p.circle_filled(c, 10.0, cor);
    p.text(
        c,
        egui::Align2::CENTER_CENTER,
        n.to_string(),
        egui::FontId::proportional(14.0),
        egui::Color32::BLACK,
    );
}

fn mapa_da_interface(ctx: &egui::Context, _app: &App) {
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    };
    for (n, ret, c) in [
        (1, r(8.0, 8.0, 586.0, 38.0), (578.0, 23.0)),
        (2, r(1262.0, 8.0, 1492.0, 38.0), (1486.0, 23.0)),
        (3, r(8.0, 44.0, 852.0, 134.0), (842.0, 124.0)),
        (4, r(8.0, 138.0, 276.0, 866.0), (264.0, 852.0)),
        (5, r(283.0, 140.0, 1267.0, 170.0), (940.0, 155.0)),
        (6, r(283.0, 172.0, 1267.0, 199.0), (1000.0, 186.0)),
        (7, r(283.0, 201.0, 1267.0, 224.0), (1100.0, 212.0)),
        (
            8,
            r(
                AREA_DAS_VISTAS.0,
                AREA_DAS_VISTAS.1,
                AREA_DAS_VISTAS.2,
                AREA_DAS_VISTAS.3,
            ),
            (1250.0, 846.0),
        ),
        (9, r(1272.0, 138.0, 1492.0, 866.0), (1478.0, 852.0)),
        (10, r(8.0, 868.0, 1492.0, 892.0), (740.0, 880.0)),
    ] {
        marcador(ctx, n, ret, egui::pos2(c.0, c.1));
    }
}

/// Imagens do documento da interface: mapa numerado, barra de cada aba e catálogo de ícones.
#[test]
#[ignore]
fn gerar_imagens_da_interface() {
    let saida = std::path::PathBuf::from(
        std::env::var("SAIDA")
            .unwrap_or_else(|_| format!("{}/docs/capturas", env!("CARGO_MANIFEST_DIR"))),
    );
    std::fs::create_dir_all(&saida).unwrap();

    // 1. mapa numerado sobre uma tela com desenho
    let mut app = App::new();
    app.fz.rx = None;
    cenarios::aplicar(&mut app, "esboco-tres-vistas").unwrap();
    let (app, dados, iw, _) = renderizar(app, LARGURA, ALTURA, Some(mapa_da_interface));
    let area = app.layout_area;
    // guarda de coerência: os números do mapa assumem este layout
    assert!(
        (area.min.x - AREA_DAS_VISTAS.0).abs() < 8.0
            && (area.max.x - AREA_DAS_VISTAS.2).abs() < 8.0,
        "o layout mudou ({area:?}): refaça os números do mapa em capturas_docs.rs e o texto de docs/INTERFACE.md"
    );
    let img = resvg::tiny_skia::Pixmap::new(iw as u32, ALTURA as u32);
    drop(img);
    salvar_recorte(
        &dados,
        iw,
        0,
        0,
        iw,
        ALTURA as usize,
        &saida.join("interface-mapa.png"),
    );

    // 2. a barra de cada aba (só o alto da janela)
    for t in RibbonTab::ALL {
        let mut app = App::new();
        app.fz.rx = None;
        app.select_ribbon_tab(t);
        app.chrome.ribbon_open = true;
        let (_, d, w, _) = renderizar(app, LARGURA, ALTURA, None);
        let nome = format!("interface-barra-{}.png", format!("{t:?}").to_lowercase());
        salvar_recorte(&d, w, 0, 0, 1000.min(w), 138, &saida.join(nome));
    }

    // 2b. as seis barras em três larguras de janela (1000, 1366 e 1920 px): cada
    // imagem empilha o alto da janela de cada aba, para ver o que corta ou rola
    for largura in [1000.0f32, 1366.0, 1920.0] {
        let wi = largura as usize;
        let alto = 138usize;
        let mut pilha =
            resvg::tiny_skia::Pixmap::new(wi as u32, (alto * RibbonTab::ALL.len()) as u32)
                .expect("imagem das larguras");
        for (n, t) in RibbonTab::ALL.iter().enumerate() {
            let mut app = App::new();
            app.fz.rx = None;
            app.select_ribbon_tab(*t);
            app.chrome.ribbon_open = true;
            let (_, d, w, _) = renderizar(app, largura, ALTURA, None);
            assert_eq!(w, wi);
            let dst = pilha.data_mut();
            for r in 0..alto {
                let (a, b) = (r * w * 4, (n * alto + r) * wi * 4);
                dst[b..b + wi * 4].copy_from_slice(&d[a..a + wi * 4]);
            }
        }
        pilha
            .save_png(saida.join(format!("interface-larguras-{wi}.png")))
            .expect("gravar larguras");
    }

    // 3. catálogo de ícones
    let mut app = App::new();
    app.fz.rx = None;
    let (_, d, w, _) = renderizar(app, 1000.0, 640.0, Some(catalogo_de_icones));
    salvar_recorte(&d, w, 0, 0, w, 640, &saida.join("interface-icones.png"));
    println!("OK interface");
}

fn catalogo_de_icones(ctx: &egui::Context, _app: &App) {
    use super::icons::Icon;
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("icones"),
    ));
    let tela = ctx.content_rect();
    p.rect_filled(tela, 0.0, egui::Color32::from_gray(24));
    let (cols, cw, ch) = (9usize, 108.0f32, 88.0f32);
    for (i, ic) in Icon::TODOS.iter().enumerate() {
        let (c, l) = (i % cols, i / cols);
        let cel = egui::Rect::from_min_size(
            egui::pos2(14.0 + c as f32 * cw, 14.0 + l as f32 * (ch + 14.0)),
            egui::vec2(cw - 8.0, ch),
        );
        p.rect(
            cel,
            6.0,
            egui::Color32::from_gray(34),
            egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
            egui::StrokeKind::Inside,
        );
        let ir = egui::Rect::from_center_size(
            cel.center_top() + egui::vec2(0.0, 30.0),
            egui::Vec2::splat(40.0),
        );
        ic.paint(&p, ir, egui::Color32::from_gray(225));
        p.text(
            cel.center_bottom() - egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_CENTER,
            format!("{ic:?}"),
            egui::FontId::proportional(12.0),
            egui::Color32::from_gray(190),
        );
    }
}

/// docs/INTERFACE.md descreve todos os ícones e usa só imagens que existem.
#[test]
fn documento_da_interface_cobre_os_icones_e_as_imagens() {
    use super::icons::Icon;
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
    let doc =
        std::fs::read_to_string(raiz.join("INTERFACE.md")).expect("docs/INTERFACE.md ausente");
    for i in Icon::TODOS {
        assert!(
            doc.contains(&format!("`{i:?}`")),
            "INTERFACE.md não descreve o ícone {i:?}"
        );
    }
    for ref_ in doc.split("](").skip(1) {
        let alvo = ref_.split(')').next().unwrap_or("");
        if alvo.starts_with("capturas/") {
            assert!(raiz.join(alvo).exists(), "imagem citada não existe: {alvo}");
        }
    }
}
