//! Testes de ponta a ponta: projetos Fritzing reais passando por todo o fluxo
//! e interações de mouse simuladas nas vistas.

use super::*;
use crate::picking::Ray;

fn app() -> App {
    let mut a = App::new();
    a.fz.rx = None;
    a
}

fn frame(ctx: &egui::Context, a: &mut App, events: Vec<egui::Event>) {
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            events,
            ..Default::default()
        },
        |ui| a.draw_ui(ui),
    );
    out.textures_delta.clear();
}

fn press(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn examples() -> Option<(fritzing::Index, Vec<std::path::PathBuf>)> {
    let d = fritzing::default_parts_dir();
    let ex = d.parent()?.join("exemplos/sketches/core");
    if !d.join("core").exists() || !ex.exists() {
        return None;
    }
    let mut files: Vec<_> = std::fs::read_dir(&ex)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "fzz"))
        .collect();
    files.sort();
    Some((fritzing::scan(&d), files))
}

fn volume(a: &App) -> f32 {
    solid::build(&a.sk, BuildOpts::default()).map_or(0.0, |s| s.volume())
}

/// Ponto e normal da face atingida por um raio vindo de cima do sólido.
fn top_hit(a: &App) -> Option<(Vec3, Vec3)> {
    let s = a.solid.as_ref()?;
    let (lo, hi) = s.bounds();
    Ray {
        origin: Vec3::new((lo.x + hi.x) / 2.0, hi.y + 50.0, (lo.z + hi.z) / 2.0),
        dir: -Vec3::Y,
    }
    .solid(s)
}

/// Projeto real -> caixa e tampa -> marcar -> cortar -> acabamentos ->
/// espessura -> exportar -> salvar/abrir -> desfazer tudo.
#[test]
fn projetos_reais_atravessam_o_fluxo_completo() {
    let Some((mut index, files)) = examples() else {
        return;
    };
    let tmp = std::env::temp_dir().join(format!("modelador3d-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let mut completos = 0;
    for file in files {
        if completos >= 6 {
            break; // em debug cada projeto leva alguns segundos
        }
        let mut a = app();
        a.fz.index = std::mem::take(&mut index);
        a.fz.proj = file.to_string_lossy().into();
        a.fz.replace = true;
        a.import_fz_project();
        index = std::mem::take(&mut a.fz.index);
        if a.molds.is_empty() {
            continue;
        }
        let nome = file.file_name().unwrap().to_string_lossy().to_string();
        let ctx = egui::Context::default();

        // 1. caixa e tampa com tudo marcado
        a.mark_on_box();
        a.solid = solid::build(&a.sk, BuildOpts::default());
        a.solid_version += 1;
        let Some(s) = a.solid.as_ref() else {
            continue;
        };
        let (lo, hi) = s.bounds();
        assert!(s.volume() > 1.0 && (hi - lo).length() < 900.0, "{nome}");

        // 1b. nenhum componente fica dentro de material da caixa
        {
            let sol = a.solid.as_ref().unwrap();
            let v: Vec<f32> = sol.verts.iter().flat_map(|v| v.to_array()).collect();
            let i: Vec<u32> = sol.tris.iter().flatten().copied().collect();
            if let Ok(caixa) = manifold3d::Manifold::from_mesh_f32(&v, 3, &i) {
                // a peça ativa neste ponto é a caixa (mark_on_box mantém a ativa)
                if a.enc_part == enclosure::Part::Base {
                    for m in a.molds.iter().filter(|m| m.visible) {
                        let (lo, hi) = m.body_box();
                        let corpo = manifold3d::Manifold::cube(
                            (hi.x - lo.x) as f64,
                            (hi.y - lo.y) as f64,
                            (hi.z - lo.z) as f64,
                            false,
                        )
                        .translate(lo.x as f64, lo.y as f64, lo.z as f64);
                        let inv = caixa.intersection(&corpo).volume().abs();
                        assert!(
                            inv < 0.05,
                            "{nome}: a caixa invade {} em {inv} mm³",
                            m.comp.name
                        );
                    }
                }
            }
        }

        // 2. desmarcar tudo muda ou mantém a caixa, e voltar a marcar restaura
        let com = volume(&a);
        for m in &mut a.molds {
            for g in crate::mold::MarkGroup::ALL {
                m.comp.set_marks(g, false);
            }
        }
        a.mark_on_box();
        let sem = volume(&a);
        for m in &mut a.molds {
            for g in crate::mold::MarkGroup::ALL {
                m.comp.set_marks(g, true);
            }
        }
        a.mark_on_box();
        assert!(
            (volume(&a) - com).abs() < 0.01 * com.max(1.0),
            "{nome}: remarcar deve restaurar ({com} vs {})",
            volume(&a)
        );
        assert!(sem > 0.0, "{nome}");

        // 3. corte e acabamentos na face de cima
        a.solid = solid::build(&a.sk, BuildOpts::default());
        let Some((p, n)) = top_hit(&a) else {
            continue;
        };
        let v = picking::face_view(n);
        let (at, depth, sign) = (
            view_point(v, p),
            p[v.depth_axis()],
            n[v.depth_axis()].signum(),
        );
        a.place_cut_3d(v, at, depth, sign);
        a.finish.text = "TESTE 1".into();
        a.finish.emboss = true;
        a.place_finish_3d(v, at + Vec2::new(0.0, 8.0), depth, sign);
        a.finish.set_kind(finish::FinishKind::Slots);
        a.place_finish_3d(v, at + Vec2::new(0.0, -8.0), depth, sign);
        a.dirty = true;
        a.solid = solid::build(&a.sk, BuildOpts::default());
        a.solid_version += 1;
        let s = a.solid.as_ref().expect("sólido depois dos acabamentos");
        assert!(s.volume() > 1.0, "{nome}");

        // 4. espessura
        a.run_thickness();
        let (_, r) = a.print.thick.as_ref().expect("análise feita");
        let min = r.min.unwrap_or(0.0);
        assert!(min.is_finite() && min > 0.0, "{nome}: espessura {min}");

        // 5. exportações
        let s = a.solid.as_ref().unwrap();
        let stl = s.to_stl();
        let tris = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
        assert!(tris > 0 && stl.len() == 84 + 50 * tris, "{nome}: STL");
        assert!(
            export::to_3mf(s, "e2e", Some([1, 2, 3])).is_ok(),
            "{nome}: 3MF"
        );

        // 6. salvar e abrir devolvem o mesmo desenho
        a.project_path = tmp.join("p.json").to_string_lossy().into();
        let _ = std::fs::remove_file(&a.project_path); // sobra do projeto anterior: não perguntar
        a.save_project();
        let antes = serde_json::to_string(&a.sk).unwrap();
        let mut b = app();
        b.project_path = a.project_path.clone();
        b.load_project();
        assert_eq!(
            serde_json::to_string(&b.sk).unwrap(),
            antes,
            "{nome}: abrir"
        );
        assert_eq!(b.molds.len(), a.molds.len(), "{nome}");

        // 7. a interface desenha em todas as abas com o projeto carregado
        for tab in [
            Tab::Draw,
            Tab::Molds,
            Tab::Finish,
            Tab::Fritz,
            Tab::Enc,
            Tab::Print,
        ] {
            a.tab = tab;
            frame(&ctx, &mut a, vec![]);
        }

        // 8. desfazer tudo não quebra nada
        let mut n = 0;
        while !a.history.undo.is_empty() && n < 300 {
            a.do_undo();
            n += 1;
        }
        completos += 1;
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(
        completos >= 3,
        "poucos projetos completaram o fluxo: {completos}"
    );
}

/// Todas as abas da barra de comandos desenham, em janela larga e estreita.
#[test]
fn barra_de_comandos_desenha_todas_as_abas_em_qualquer_largura() {
    let ctx = egui::Context::default();
    for largura in [1500.0, 900.0, 600.0] {
        let mut a = app();
        for t in RibbonTab::ALL {
            a.select_ribbon_tab(t);
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(largura, 800.0))),
                    ..Default::default()
                },
                |ui| a.draw_ui(ui),
            );
            assert!(!out.shapes.is_empty(), "{t:?} @ {largura}");
            assert!(
                a.layout_area.max.x <= largura + 0.5,
                "o layout extravasou a janela de {largura}: {:?}",
                a.layout_area
            );
            out.textures_delta.clear();
        }
    }
}

/// Clicar nos botões da barra aciona o comando (ferramenta, operação, desfazer).
#[test]
fn clicar_na_barra_de_comandos_muda_a_ferramenta() {
    let mut a = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    // O primeiro botão grande da aba Esboço é "Selecionar"; o segundo, "Retângulo".
    // Os botões ficam logo abaixo das abas; varre uma linha de pontos e confere
    // que algum clique troca a ferramenta.
    a.set_tool(Tool::Select);
    // a barra agora abre aberta (P3): basta mostrar a aba Esboço, sem clicar nela
    a.select_ribbon_tab(RibbonTab::Sketch);
    assert!(a.chrome.ribbon_open, "a barra começa aberta");
    frame(&ctx, &mut a, vec![]);
    let y = 70.0;
    let mut trocou = false;
    for i in 0..14 {
        let x = 20.0 + i as f32 * 68.0;
        let p = Pos2::new(x, y);
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
        frame(&ctx, &mut a, vec![press(p, true)]);
        frame(&ctx, &mut a, vec![press(p, false)]);
        if a.tool != Tool::Select {
            trocou = true;
            break;
        }
    }
    assert!(
        trocou,
        "algum botão de ferramenta da barra deveria responder ao clique"
    );
}

/// Soltar uma vista sobre a borda de outra, com o mouse, encaixa de verdade.
#[test]
fn arrastar_vista_para_a_borda_encaixa_com_eventos_do_mouse() {
    let mut a = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let area = a.layout_area;
    assert!(area.width() > 400.0, "área central {area:?}");
    let rects = a.layout.rects(area);
    let target = Pane::Flat(ViewKind::Front);
    let rect = rects.iter().find(|(p, _)| *p == target).unwrap().1;
    let edge = Pos2::new(rect.min.x + rect.width() * 0.08, rect.center().y);

    let set = |a: &mut App, events| {
        egui::DragAndDrop::set_payload(&ctx, Pane::Iso);
        frame(&ctx, a, events);
    };
    // O ponteiro fica pressionado durante todo o arrasto, como no uso real.
    a.set_tool(Tool::Select);
    set(
        &mut a,
        vec![egui::Event::PointerMoved(edge), press(edge, true)],
    );
    set(&mut a, vec![egui::Event::PointerMoved(edge)]);
    set(&mut a, vec![press(edge, false)]);

    let r = a.layout.rects(a.layout_area);
    let rect_of = |p: Pane| r.iter().find(|(x, _)| *x == p).unwrap().1;
    assert_eq!(r.len(), 4, "nenhuma vista some");
    assert!(
        rect_of(Pane::Iso).max.x <= rect_of(target).min.x + 1.0
            && (rect_of(Pane::Iso).min.y - rect_of(target).min.y).abs() < 1.0,
        "3D deveria ficar à esquerda da Frontal: {:?} {:?}",
        rect_of(Pane::Iso),
        rect_of(target)
    );
}

/// Clicar numa face no 3D, com a ferramenta de corte, cria o recorte.
#[test]
fn clicar_na_face_do_3d_cria_corte_e_acabamento() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(40.0, 12.0, 25.0),
    )));
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    a.view3d.target = (lo + hi) / 2.0;
    a.view3d.dist = (hi - lo).length() * 1.2;
    a.layout.focus = Some(Pane::Iso);
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let center = a.layout_area.center();

    for tool in [Tool::Cut3d, Tool::Finish] {
        a.set_tool(tool);
        let antes: usize = a.sk.views.iter().map(Vec::len).sum();
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(center)]);
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(center)]);
        assert!(
            a.cut_hover.is_some(),
            "{tool:?}: o mouse sobre o sólido deve mostrar a pré-visualização"
        );
        frame(&ctx, &mut a, vec![press(center, true)]);
        frame(&ctx, &mut a, vec![press(center, false)]);
        let depois: usize = a.sk.views.iter().map(Vec::len).sum();
        assert!(depois > antes, "{tool:?}: clique deveria criar formas");
        assert!(a.status.contains("Ctrl+Z"), "{tool:?}: {}", a.status);
    }
}

/// Inspeção manual assistida: grava imagens do texto gravado/em relevo em
/// `INSPECAO_DIR` (RGB cru 1000×600). Rode com `--ignored --nocapture`.
#[test]
#[ignore]
fn inspecao_visual_do_texto() {
    let Ok(dir) = std::env::var("INSPECAO_DIR") else {
        return;
    };
    for (nome, emboss, h, depth) in [
        ("gravado", false, 6.0, 0.6),
        ("relevo", true, 6.0, 0.8),
        ("gravado_pequeno", false, 4.0, 0.5),
    ] {
        let mut a = app();
        a.molds.push(PlacedMold::new(mold::custom_component(
            "Placa teste",
            Vec3::new(60.0, 12.0, 40.0),
        )));
        a.generate_enclosure(enclosure::Part::Base, false);
        a.solid = solid::build(&a.sk, BuildOpts::default());
        let (lo, hi) = a.solid.as_ref().unwrap().bounds();
        let face = Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, hi.z);
        let (p, n) = Ray {
            origin: face + Vec3::Z * 50.0,
            dir: -Vec3::Z,
        }
        .solid(a.solid.as_ref().unwrap())
        .unwrap();
        let v = picking::face_view(n);
        a.finish.text = "ECHOES 01".into();
        a.finish.emboss = emboss;
        a.finish.text_h = h;
        a.finish.depth = depth;
        a.place_finish_3d(
            v,
            view_point(v, p),
            p[v.depth_axis()],
            n[v.depth_axis()].signum(),
        );
        let s = solid::build(&a.sk, BuildOpts::default()).unwrap();
        let eye = p + if std::env::var("INSPECAO_FRONTAL").is_ok() {
            Vec3::new(0.0, 0.0, 55.0)
        } else {
            Vec3::new(18.0, 14.0, 70.0)
        };
        let view = glam::camera::rh::view::look_at_mat4(eye, p, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(
            45f32.to_radians(),
            1000.0 / 600.0,
            1.0,
            20000.0,
        );
        let img = render::render(
            1000,
            600,
            proj * view,
            eye,
            Some(&s),
            &[],
            false,
            &a.material,
        );
        let mut raw = Vec::new();
        for px in &img.pixels {
            let al = px.a() as f32 / 255.0;
            for c in [px.r(), px.g(), px.b()] {
                raw.push((c as f32 + 38.0 * (1.0 - al)) as u8);
            }
        }
        std::fs::write(format!("{dir}/{nome}.rgb"), raw).unwrap();
    }
}

/// Mede o custo de um quadro completo da interface com um projeto real.
#[test]
#[ignore]
fn medicao_de_quadros_com_projeto_real() {
    let Some((mut index, files)) = examples() else {
        return;
    };
    let mut a = app();
    for file in files {
        a.fz.index = std::mem::take(&mut index);
        a.fz.proj = file.to_string_lossy().into();
        a.fz.replace = true;
        a.import_fz_project();
        index = std::mem::take(&mut a.fz.index);
        if a.molds.len() >= 4 {
            break;
        }
    }
    a.mark_on_box();
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    let ctx = egui::Context::default();
    println!(
        "projeto: {} componentes, {} formas, {} KB de JSON",
        a.molds.len(),
        a.sk.views.iter().map(Vec::len).sum::<usize>(),
        serde_json::to_vec(&a.project()).unwrap().len() / 1024
    );
    if let Some(s) = a.solid.as_ref() {
        let (lo, hi) = s.bounds();
        let eye = (lo + hi) / 2.0 + Vec3::new(60.0, 60.0, 120.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, (lo + hi) / 2.0, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(
            45f32.to_radians(),
            1400.0 / 900.0,
            1.0,
            20000.0,
        );
        let t = std::time::Instant::now();
        for _ in 0..5 {
            render::render(
                1400,
                900,
                proj * view,
                eye,
                Some(s),
                &[],
                false,
                &a.material,
            );
        }
        println!(
            "render 3D 1400x900 ({} triângulos): {:.1} ms",
            s.tris.len(),
            t.elapsed().as_secs_f64() * 200.0
        );
        let t = std::time::Instant::now();
        for _ in 0..5 {
            render::render_ss(
                1400,
                900,
                proj * view,
                eye,
                Some(s),
                &[],
                false,
                &a.material,
                1,
            );
        }
        println!(
            "render 3D 1400x900 em movimento (ss=1): {:.1} ms",
            t.elapsed().as_secs_f64() * 200.0
        );
    }
    for tab in [Tab::Draw, Tab::Molds, Tab::Enc, Tab::Print] {
        a.tab = tab;
        for _ in 0..3 {
            frame(&ctx, &mut a, vec![]);
        }
        let n = 20;
        let t = std::time::Instant::now();
        for _ in 0..n {
            frame(&ctx, &mut a, vec![]);
        }
        let parado = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let pos = a.layout_area.center();
        let t = std::time::Instant::now();
        for i in 0..n {
            let p = pos + egui::vec2(i as f32, 0.0);
            frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
        }
        let mouse = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let t = std::time::Instant::now();
        for _ in 0..n {
            let _ = serde_json::to_vec(&a.project());
        }
        let ser = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!(
            "{tab:?}: parado {parado:.2} ms, mouse movendo {mouse:.2} ms, 1 serialização {ser:.2} ms"
        );
    }
}

/// Arrastar a câmera usa a resolução simples e o quadro seguinte, parado,
/// refaz a imagem em qualidade cheia.
#[test]
fn orbitar_a_camera_refaz_a_imagem_em_qualidade_cheia_ao_parar() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(40.0, 12.0, 25.0),
    )));
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.layout.focus = Some(Pane::Iso);
    a.set_tool(Tool::Select);
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let parado = a.view3d.tex_key;
    let c = a.layout_area.center();
    let yaw = a.view3d.yaw;
    frame(
        &ctx,
        &mut a,
        vec![egui::Event::PointerMoved(c), press(c, true)],
    );
    frame(
        &ctx,
        &mut a,
        vec![egui::Event::PointerMoved(c + egui::vec2(40.0, 0.0))],
    );
    frame(
        &ctx,
        &mut a,
        vec![egui::Event::PointerMoved(c + egui::vec2(80.0, 0.0))],
    );
    assert!((a.view3d.yaw - yaw).abs() > 0.1, "a câmera girou");
    let em_movimento = a.view3d.tex_key;
    assert_ne!(em_movimento, parado);
    frame(&ctx, &mut a, vec![press(c + egui::vec2(80.0, 0.0), false)]);
    frame(&ctx, &mut a, vec![]);
    assert_ne!(
        a.view3d.tex_key, em_movimento,
        "ao parar, refaz com suavização"
    );
}

/// Rasterizador mínimo em software do que o egui desenha (triângulos com cor de
/// vértice e textura de fontes), só para inspecionar a interface sem janela.
fn rasterize_ui(a: &mut App, w: usize, h: usize, path: &str) {
    use std::collections::HashMap;
    let ctx = egui::Context::default();
    let mut textures: HashMap<egui::TextureId, (usize, usize, Vec<[u8; 4]>)> = HashMap::new();
    let mut prims = vec![];
    for n in 0..30 {
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(n as f64 * 0.05),
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(w as f32, h as f32),
                )),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        for (id, deltas) in std::mem::take(&mut out.textures_delta.set) {
            for delta in deltas {
                let [tw, th] = delta.image.size();
                let pixels: Vec<egui::Color32> = match &delta.image {
                    egui::ImageData::Color(c) => c.pixels.clone(),
                };
                let entry = textures
                    .entry(id)
                    .or_insert_with(|| (tw, th, vec![[0; 4]; tw * th]));
                match delta.pos {
                    None => {
                        *entry = (tw, th, pixels.iter().map(|p| p.to_array()).collect());
                    }
                    Some([px, py]) => {
                        for y in 0..th {
                            for x in 0..tw {
                                let i = (py + y) * entry.0 + px + x;
                                if i < entry.2.len() {
                                    entry.2[i] = pixels[y * tw + x].to_array();
                                }
                            }
                        }
                    }
                }
            }
        }
        out.textures_delta.clear();
        prims = ctx.tessellate(out.shapes, 1.0);
    }
    let mut img = vec![[30.0f32, 30.0, 34.0]; w * h];
    for p in &prims {
        let egui::epaint::Primitive::Mesh(mesh) = &p.primitive else {
            continue;
        };
        let clip = p.clip_rect;
        let tex = textures.get(&mesh.texture_id);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let v = [
                mesh.vertices[tri[0] as usize],
                mesh.vertices[tri[1] as usize],
                mesh.vertices[tri[2] as usize],
            ];
            let (x0, x1) = (
                v.iter()
                    .map(|v| v.pos.x)
                    .fold(f32::MAX, f32::min)
                    .floor()
                    .max(clip.min.x.floor())
                    .max(0.0) as usize,
                (v.iter()
                    .map(|v| v.pos.x)
                    .fold(f32::MIN, f32::max)
                    .ceil()
                    .min(clip.max.x.ceil()) as usize)
                    .min(w - 1),
            );
            let (y0, y1) = (
                v.iter()
                    .map(|v| v.pos.y)
                    .fold(f32::MAX, f32::min)
                    .floor()
                    .max(clip.min.y.floor())
                    .max(0.0) as usize,
                (v.iter()
                    .map(|v| v.pos.y)
                    .fold(f32::MIN, f32::max)
                    .ceil()
                    .min(clip.max.y.ceil()) as usize)
                    .min(h - 1),
            );
            let area = (v[1].pos.x - v[0].pos.x) * (v[2].pos.y - v[0].pos.y)
                - (v[1].pos.y - v[0].pos.y) * (v[2].pos.x - v[0].pos.x);
            if area.abs() < 1e-6 {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let e = |a: egui::Pos2, b: egui::Pos2| {
                        (b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x)
                    };
                    let w0 = e(v[1].pos, v[2].pos) / area;
                    let w1 = e(v[2].pos, v[0].pos) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let mut c = [0.0f32; 4];
                    for k in 0..4 {
                        c[k] = (v[0].color.to_array()[k] as f32 * w0
                            + v[1].color.to_array()[k] as f32 * w1
                            + v[2].color.to_array()[k] as f32 * w2)
                            / 255.0;
                    }
                    if let Some((tw, th, px_data)) = tex {
                        let u = v[0].uv.x * w0 + v[1].uv.x * w1 + v[2].uv.x * w2;
                        let vv = v[0].uv.y * w0 + v[1].uv.y * w1 + v[2].uv.y * w2;
                        let tx = ((u * *tw as f32) as usize).min(tw - 1);
                        let ty = ((vv * *th as f32) as usize).min(th - 1);
                        let t = px_data[ty * tw + tx];
                        for k in 0..4 {
                            c[k] *= t[k] as f32 / 255.0;
                        }
                    }
                    let dst = &mut img[y * w + x];
                    for k in 0..3 {
                        dst[k] = c[k] * 255.0 + dst[k] * (1.0 - c[3]);
                    }
                }
            }
        }
    }
    let raw: Vec<u8> = img
        .iter()
        .flat_map(|p| p.map(|c| c.clamp(0.0, 255.0) as u8))
        .collect();
    std::fs::write(path, raw).unwrap();
}

/// Gera imagens da interface (RGB cru) em `INSPECAO_DIR` para revisão visual.
#[test]
#[ignore]
fn inspecao_visual_da_interface() {
    let Ok(dir) = std::env::var("INSPECAO_DIR") else {
        return;
    };
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(60.0, 12.0, 40.0),
    )));
    let mut extra = PlacedMold::new(mold::custom_component(
        "Sensor DHT22",
        Vec3::new(15.0, 8.0, 12.0),
    ));
    extra.pos = Vec3::new(90.0, 0.0, 5.0);
    extra.in_box = false;
    a.molds.push(extra);
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    // alguns recursos para a árvore e as propriedades terem o que mostrar
    a.add_guide(ViewKind::Top, Vec2::new(0.0, 0.0), Vec2::new(30.0, 10.0));
    if let Some((p, n)) = top_hit(&a) {
        let v = picking::face_view(n);
        let (at, d, sg) = (
            view_point(v, p),
            p[v.depth_axis()],
            n[v.depth_axis()].signum(),
        );
        a.finish.text = "ECHOES".into();
        a.place_finish_3d(v, at, d, sg);
    }
    a.focus_content();
    for t in RibbonTab::ALL {
        a.select_ribbon_tab(t);
        rasterize_ui(&mut a, 1500, 900, &format!("{dir}/ui_{t:?}.rgb"));
    }
    // forma simples selecionada: mostra as alças de redimensionar
    a.add_shape(
        ViewKind::Top,
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(30.0, 12.0),
                max: Vec2::new(55.0, 26.0),
                corner: Corner::default(),
            },
            Op::Cut,
        ),
    );
    a.set_tool(Tool::Select);
    a.select_ribbon_tab(RibbonTab::Sketch);
    rasterize_ui(&mut a, 1500, 900, &format!("{dir}/ui_alcas.rgb"));

    // aba Imprimir com o relatório da verificação (janela alta para ver tudo)
    a.mark_on_box();
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    a.dirty = false;
    a.enc.fit = 0.05;
    a.run_print_check();
    a.select_ribbon_tab(RibbonTab::Print);
    rasterize_ui(&mut a, 1500, 1500, &format!("{dir}/ui_verificacao.rgb"));

    // aba Objetos 3D com um objeto selecionado, uma operação e sobreposição
    let pasta = pasta_temp("insp_obj");
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    a.import_model(&cubo_obj(&pasta, "sensor.obj", 20.0));
    a.obj.list[0].pos = Vec3::new(hi.x + 2.0, lo.y, (lo.z + hi.z) / 2.0);
    a.cut_spec.diameter = 5.0;
    let id = a.obj.list[0].id;
    let (olo, ohi) = a.obj.list[0].bounds().unwrap();
    a.cut_object_face(
        id,
        Vec3::new(ohi.x, (olo.y + ohi.y) / 2.0, (olo.z + ohi.z) / 2.0),
        Vec3::X,
    );
    a.update_combined();
    a.tab = Tab::Objects;
    rasterize_ui(&mut a, 1500, 1500, &format!("{dir}/ui_objetos.rgb"));

    // prévia do furo no objeto, vista só no 3D
    a.set_tool(Tool::Cut3d);
    a.cut_spec.diameter = 6.0;
    a.obj.cut_depth = 8.0;
    let (olo, ohi) = a.obj.list[0].bounds().unwrap();
    a.obj.hover_cut = Some((
        id,
        Vec3::new((olo.x + ohi.x) / 2.0, ohi.y, (olo.z + ohi.z) / 2.0),
        Vec3::Y,
    ));
    a.view3d.target = (olo + ohi) / 2.0;
    a.view3d.dist = 70.0;
    a.view3d.yaw = 0.6;
    a.view3d.pitch = 0.7;
    a.layout.focus = Some(Pane::Iso);
    rasterize_ui(&mut a, 1500, 900, &format!("{dir}/ui_previa.rgb"));
    let _ = std::fs::remove_dir_all(pasta);
}

/// Clicar numa forma do painel e depois na vista 2D coloca a forma; arrastar
/// do painel para a vista faz o mesmo; a caixa de dimensões redimensiona.
#[test]
fn painel_de_formas_coloca_por_clique_e_por_arrasto() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    frame(&ctx, &mut a, vec![]);
    let area = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    let at = Vec2::new(10.0, 5.0);
    let screen = to_screen(area, vw, at);

    // clique: arma a ferramenta e coloca com Base extrudada
    a.prim.kind = primitives::PrimKind::Cylinder;
    a.prim.diameter = 8.0;
    a.new_op = Op::Add;
    a.set_tool(Tool::Place);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(screen)]);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(screen)]);
    frame(&ctx, &mut a, vec![press(screen, true)]);
    frame(&ctx, &mut a, vec![press(screen, false)]);
    assert_eq!(a.sk.view(ViewKind::Top).len(), 1, "{}", a.status);
    match &a.sk.view(ViewKind::Top)[0].geom {
        Geometry::Circle { center, radius } => {
            assert!((*center - at).length() < 1.01, "{center:?}");
            assert!((*radius - 4.0).abs() < 1e-4);
        }
        g => panic!("deveria ser um círculo: {g:?}"),
    }
    assert_eq!(a.selected, Some((ViewKind::Top, 0)));

    // arrasto do painel até a vista, com a operação Corte
    a.set_tool(Tool::Select);
    a.new_op = Op::Cut;
    let drop_at = to_screen(area, vw, Vec2::new(-10.0, -5.0));
    let set = |a: &mut App, ev| {
        egui::DragAndDrop::set_payload(&ctx, DragPayload::Shape(primitives::PrimKind::Slot));
        frame(&ctx, a, ev);
    };
    set(
        &mut a,
        vec![egui::Event::PointerMoved(drop_at), press(drop_at, true)],
    );
    set(&mut a, vec![egui::Event::PointerMoved(drop_at)]);
    set(&mut a, vec![press(drop_at, false)]);
    assert_eq!(a.sk.view(ViewKind::Top).len(), 2, "{}", a.status);
    let s = &a.sk.view(ViewKind::Top)[1];
    assert_eq!(s.op, Op::Cut);
    assert!(s.span.is_some(), "corte arrastado é cego");
    assert!(matches!(s.geom, Geometry::Slot { .. }));

    // a caixa de dimensões redimensiona a forma selecionada e desfaz de uma vez
    a.selected = Some((ViewKind::Top, 0));
    let undo = a.history.undo.len();
    a.push_undo();
    a.sk.view_mut(ViewKind::Top)[0].set_size(12.0, 12.0);
    assert_eq!(a.sk.view(ViewKind::Top)[0].size(), Some((12.0, 12.0)));
    a.do_undo();
    assert_eq!(a.sk.view(ViewKind::Top)[0].size(), Some((8.0, 8.0)));
    assert!(a.history.undo.len() >= undo);
}

/// Colocar uma forma numa face do 3D corta ou une a partir da face.
#[test]
fn forma_pronta_na_face_do_3d_corta_ou_une() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(40.0, 12.0, 25.0),
    )));
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    let base = volume(&a);
    let (p, n) = top_hit(&a).unwrap();
    let v = picking::face_view(n);
    let (at, d, sg) = (
        view_point(v, p),
        p[v.depth_axis()],
        n[v.depth_axis()].signum(),
    );
    a.prim.kind = primitives::PrimKind::Hexagon;
    a.prim.depth = 1.0;
    a.new_op = Op::Join;
    a.place_primitive(v, at, Some((d, sg)));
    assert!(volume(&a) > base + 0.2, "relevo acrescenta material");
    a.do_undo();
    a.new_op = Op::Cut;
    a.place_primitive(v, at, Some((d, sg)));
    assert!(volume(&a) < base - 0.2, "furo remove material");
    a.do_undo();
    a.new_op = Op::Add; // Base não existe na face: vira saliência
    a.place_primitive(v, at, Some((d, sg)));
    assert_eq!(a.sk.view(v).last().unwrap().op, Op::Join);
}

fn key(k: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key: k,
        physical_key: Some(k),
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// F1 abre e fecha a ajuda, Esc fecha, e a janela desenha.
#[test]
fn ajuda_abre_com_f1_e_fecha_com_esc() {
    let mut a = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    assert!(!a.chrome.show_help);
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::F1, true), key(egui::Key::F1, false)],
    );
    assert!(a.chrome.show_help, "F1 abre");
    frame(&ctx, &mut a, vec![]);
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert!(!a.chrome.show_help, "Esc fecha");
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::F1, true), key(egui::Key::F1, false)],
    );
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::F1, true), key(egui::Key::F1, false)],
    );
    assert!(!a.chrome.show_help, "F1 de novo fecha");
}

/// A tecla 1 realmente foca a primeira vista, como a ajuda diz.
#[test]
fn teclas_de_foco_batem_com_o_que_a_ajuda_promete() {
    let mut a = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    for (i, pane) in Pane::ALL_ORDER.iter().enumerate() {
        let k = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
        ][i];
        a.layout.focus = None;
        frame(&ctx, &mut a, vec![key(k, true), key(k, false)]);
        assert_eq!(a.layout.focus, Some(*pane), "tecla {}", i + 1);
    }
}

#[test]
#[ignore]
fn inspecao_visual_da_ajuda() {
    let Ok(dir) = std::env::var("INSPECAO_DIR") else {
        return;
    };
    let mut a = app();
    a.chrome.show_help = true;
    rasterize_ui(&mut a, 1300, 800, &format!("{dir}/ui_ajuda.rgb"));
}

/// Clicar na vista Superior com a ferramenta Livre acrescenta o parafuso,
/// regera a caixa e a tampa, e desfazer remove.
#[test]
fn parafuso_livre_por_clique_na_vista_superior() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(40.0, 12.0, 25.0),
    )));
    a.enc.gap = 9.0;
    a.enc.corner_posts = false;
    a.generate_enclosure(enclosure::Part::Base, false);
    a.enc_auto = true;
    a.solid = solid::build(&a.sk, BuildOpts::default());
    let antes = volume(&a);
    let l = enclosure::layout(&a.molds, &a.enc).unwrap();

    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.views[ViewKind::Top.index()] = View2D {
        pan: Vec2::new(
            (l.cav_min.x + l.cav_max.x) / 2.0,
            -(l.cav_min.z + l.cav_max.z) / 2.0,
        ),
        zoom: 5.0,
    };
    frame(&ctx, &mut a, vec![]);
    let area = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    let alvo = Vec2::new((l.cav_min.x + l.cav_max.x) / 2.0, -(l.cav_min.z + 3.0));
    let tela = to_screen(area, vw, alvo);

    a.set_tool(Tool::LidScrew);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(tela)]);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(tela)]);
    frame(&ctx, &mut a, vec![press(tela, true)]);
    frame(&ctx, &mut a, vec![press(tela, false)]);
    assert_eq!(a.enc.lid_screws.len(), 1, "{}", a.status);
    let [x, z] = a.enc.lid_screws[0];
    assert!(
        (x - alvo.x).abs() < 1.1 && (z + alvo.y).abs() < 1.1,
        "{x},{z}"
    );

    // a atualização automática regera a caixa com o poste
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    assert!(volume(&a) > antes + 10.0, "poste novo na caixa");
    // marcador e lista desenham
    a.tab = Tab::Enc;
    frame(&ctx, &mut a, vec![]);

    a.do_undo();
    assert!(a.enc.lid_screws.is_empty());
}

/// Renderiza a caixa com orelhas, parafusos livres e (quando houver) outros
/// recursos de montagem em `INSPECAO_DIR/montagem.rgb` (1000×600).
#[test]
#[ignore]
fn inspecao_visual_da_montagem() {
    let Ok(dir) = std::env::var("INSPECAO_DIR") else {
        return;
    };
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(60.0, 12.0, 45.0),
    )));
    a.enc.ears.layout = enclosure::EarLayout::FourCorners;
    if let Ok(e) = std::env::var("EDGE_R") {
        a.enc.edge_r = e.parse().unwrap();
        a.enc.corner_r = 8.0;
    }
    a.enc.gap = 9.0;
    a.enc.lid_screws = vec![[30.0, -2.0]];
    a.enc.braces.on = true;
    a.enc.hinge.on = true;
    for (nome, part) in [
        ("montagem", enclosure::Part::Base),
        ("tampa", enclosure::Part::Lid),
    ] {
        a.generate_enclosure(part, false);
        a.solid = solid::build(&a.sk, BuildOpts::default());
        let s = a.solid.as_ref().unwrap();
        let (lo, hi) = s.bounds();
        let c = (lo + hi) / 2.0;
        let eye = if std::env::var("POR_BAIXO").is_ok() {
            c + Vec3::new(80.0, -50.0, 90.0) // de frente e de baixo, para ver o fundo
        } else {
            c + Vec3::new(60.0, 90.0, -130.0) // por trás da caixa
        };
        let view = glam::camera::rh::view::look_at_mat4(eye, c, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(
            45f32.to_radians(),
            1000.0 / 600.0,
            1.0,
            20000.0,
        );
        let img = render::render(
            1000,
            600,
            proj * view,
            eye,
            Some(s),
            &[],
            false,
            &a.material,
        );
        let raw: Vec<u8> = img
            .pixels
            .iter()
            .flat_map(|px| {
                let al = px.a() as f32 / 255.0;
                [px.r(), px.g(), px.b()].map(|c| (c as f32 + 38.0 * (1.0 - al)) as u8)
            })
            .collect();
        std::fs::write(format!("{dir}/{nome}.rgb"), raw).unwrap();
    }
}

/// Em todos os projetos de exemplo, a caixa gerada não invade nenhum componente.
#[test]
#[ignore]
fn todos_os_projetos_reais_sem_invasao_de_componentes() {
    let Some((mut index, files)) = examples() else {
        return;
    };
    let (mut testados, mut ruins) = (0, vec![]);
    for file in files {
        let mut a = app();
        a.fz.index = std::mem::take(&mut index);
        a.fz.proj = file.to_string_lossy().into();
        a.fz.replace = true;
        a.import_fz_project();
        index = std::mem::take(&mut a.fz.index);
        if a.molds.is_empty() {
            continue;
        }
        a.generate_enclosure(enclosure::Part::Base, false);
        let Some(sol) = solid::build(&a.sk, BuildOpts::default()) else {
            continue;
        };
        let v: Vec<f32> = sol.verts.iter().flat_map(|v| v.to_array()).collect();
        let i: Vec<u32> = sol.tris.iter().flatten().copied().collect();
        let Ok(caixa) = manifold3d::Manifold::from_mesh_f32(&v, 3, &i) else {
            continue;
        };
        testados += 1;
        for m in a.molds.iter().filter(|m| m.visible) {
            let (lo, hi) = m.body_box();
            let corpo = manifold3d::Manifold::cube(
                (hi.x - lo.x) as f64,
                (hi.y - lo.y) as f64,
                (hi.z - lo.z) as f64,
                false,
            )
            .translate(lo.x as f64, lo.y as f64, lo.z as f64);
            let inv = caixa.intersection(&corpo).volume().abs();
            if inv > 0.05 {
                ruins.push(format!(
                    "{} · {}: {inv:.1} mm³",
                    file.file_name().unwrap().to_string_lossy(),
                    m.comp.name
                ));
            }
        }
    }
    println!("{testados} projetos testados");
    assert!(
        ruins.is_empty(),
        "{} invasões:\n{}",
        ruins.len(),
        ruins.join("\n")
    );
}

/// Mede o custo por quadro ao arrastar um componente na vista Superior, com a
/// caixa em atualização automática (o caso que travava).
#[test]
#[ignore]
fn medicao_do_arrasto_de_componente() {
    let Some((mut index, files)) = examples() else {
        return;
    };
    let mut a = app();
    for file in files {
        a.fz.index = std::mem::take(&mut index);
        a.fz.proj = file.to_string_lossy().into();
        a.fz.replace = true;
        a.import_fz_project();
        index = std::mem::take(&mut a.fz.index);
        if a.molds.len() >= 5 {
            break;
        }
    }
    a.enc_auto = std::env::var("SEM_AUTO").is_err();
    a.mark_on_box();
    a.enc_auto = std::env::var("SEM_AUTO").is_err();
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    let ctx = egui::Context::default();
    if std::env::var("GRADE").is_err() {
        a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    }
    a.focus_content();
    a.set_tool(Tool::Select);
    a.tab = Tab::Molds;
    for _ in 0..4 {
        frame(&ctx, &mut a, vec![]);
    }
    let area = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    let area = if std::env::var("GRADE").is_ok() {
        a.layout.rects(a.layout_area)[0].1
    } else {
        area
    };
    // pega o centro do componente maior
    let (lo, hi) = a
        .molds
        .iter()
        .map(|m| m.body_box())
        .max_by(|x, y| ((x.1 - x.0).length()).total_cmp(&(y.1 - y.0).length()))
        .unwrap();
    let c = (lo + hi) / 2.0;
    let start = to_screen(area, vw, Vec2::new(c.x, -c.z));
    println!(
        "projeto: {} componentes, {} formas na caixa",
        a.molds.len(),
        a.sk.views.iter().map(Vec::len).sum::<usize>()
    );
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(start)]);
    frame(&ctx, &mut a, vec![press(start, true)]);
    let mut tempos = vec![];
    for i in 1..=24 {
        let p = start + egui::vec2(i as f32 * 3.0, i as f32 * 1.5);
        let t = std::time::Instant::now();
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
        tempos.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let fim = start + egui::vec2(72.0, 36.0);
    let t = std::time::Instant::now();
    frame(&ctx, &mut a, vec![press(fim, false)]);
    let solta = t.elapsed().as_secs_f64() * 1000.0;
    let t = std::time::Instant::now();
    frame(&ctx, &mut a, vec![]);
    let depois = t.elapsed().as_secs_f64() * 1000.0;
    let media = tempos.iter().sum::<f64>() / tempos.len() as f64;
    let pior = tempos.iter().cloned().fold(0.0, f64::max);
    println!(
        "arrasto: média {media:.1} ms, pior {pior:.1} ms; ao soltar {solta:.1} ms; quadro seguinte {depois:.1} ms"
    );
}

/// Durante o arrasto de um componente a caixa não é regerada a cada quadro;
/// ao soltar, ela acompanha a nova posição.
#[test]
fn caixa_so_e_regerada_ao_soltar_o_componente() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(40.0, 12.0, 25.0),
    )));
    a.enc_auto = true;
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.tab = Tab::Molds;
    a.set_tool(Tool::Select);
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let area = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    let (lo, hi) = a.molds[0].body_box();
    let c = (lo + hi) / 2.0;
    let start = to_screen(area, vw, Vec2::new(c.x, -c.z));
    let antes = serde_json::to_string(&a.sk).unwrap();
    let key0 = a.enc_key;

    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(start)]);
    frame(&ctx, &mut a, vec![press(start, true)]);
    let mut p = start;
    for _ in 0..6 {
        p += egui::vec2(12.0, 0.0);
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
    }
    assert!(
        a.molds[0].pos.x > 1.0,
        "o componente acompanha o mouse: {}",
        a.molds[0].pos.x
    );
    assert_eq!(
        serde_json::to_string(&a.sk).unwrap(),
        antes,
        "caixa intacta durante o arrasto"
    );
    assert_eq!(a.enc_key, key0);

    frame(&ctx, &mut a, vec![press(p, false)]);
    frame(&ctx, &mut a, vec![]);
    assert_ne!(a.enc_key, key0, "regerada ao soltar");
    assert_ne!(
        serde_json::to_string(&a.sk).unwrap(),
        antes,
        "caixa acompanha o componente"
    );
}

/// "Só este" molda a caixa em volta do componente escolhido; desfazer restaura.
#[test]
fn caixa_so_em_volta_do_componente_escolhido() {
    let mut a = app();
    for (n, x) in [("A", 0.0), ("B", 120.0)] {
        let mut m = PlacedMold::new(mold::custom_component(n, Vec3::new(40.0, 12.0, 25.0)));
        m.pos = Vec3::new(x, 0.0, 0.0);
        a.molds.push(m);
    }
    a.generate_enclosure(enclosure::Part::Base, false);
    let larga = enclosure::layout(&a.molds, &a.enc).unwrap();
    assert!(larga.out_max.x - larga.out_min.x > 150.0);
    let formas_antes = serde_json::to_string(&a.sk).unwrap();

    a.box_around_only(0);
    assert!(a.molds[0].in_box && !a.molds[1].in_box);
    let estreita = enclosure::layout(&a.molds, &a.enc).unwrap();
    assert!(
        estreita.out_max.x - estreita.out_min.x < 80.0,
        "só em volta de A"
    );
    assert_ne!(
        serde_json::to_string(&a.sk).unwrap(),
        formas_antes,
        "a caixa foi regerada"
    );
    assert!(a.status.contains("só em volta de A"), "{}", a.status);

    a.box_around_all();
    assert!(a.molds.iter().all(|m| m.in_box));
    a.do_undo();
    assert!(
        a.molds[0].in_box && !a.molds[1].in_box,
        "desfazer volta ao estado anterior"
    );

    // a árvore e o 3D desenham com um componente fora da caixa
    let ctx = egui::Context::default();
    a.select_ribbon_tab(RibbonTab::Enclosure);
    frame(&ctx, &mut a, vec![]);
}

/// Textos desenhados num quadro (percorre formas aninhadas do egui).
fn texts_in(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    fn walk(s: &egui::epaint::Shape, out: &mut Vec<String>) {
        match s {
            egui::epaint::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
            egui::epaint::Shape::Text(t) => out.push(t.galley.text().to_string()),
            _ => {}
        }
    }
    let mut out = vec![];
    for c in shapes {
        walk(&c.shape, &mut out);
    }
    out
}

fn texts_of_frame(a: &mut App, ctx: &egui::Context) -> Vec<String> {
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            ..Default::default()
        },
        |ui| a.draw_ui(ui),
    );
    out.textures_delta.clear();
    texts_in(&out.shapes)
}

/// Um texto gravado (dezenas de formas) não enche a vista de rótulos: só a
/// forma selecionada mostra "cego ...".
#[test]
fn rotulos_de_profundidade_so_na_selecao() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(60.0, 12.0, 40.0),
    )));
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    let (p, n) = top_hit(&a).unwrap();
    let v = picking::face_view(n);
    a.finish.text = "ECHOES TESTE".into();
    a.place_finish_3d(
        v,
        view_point(v, p),
        p[v.depth_axis()],
        n[v.depth_axis()].signum(),
    );
    let n_formas =
        a.sk.view(v)
            .iter()
            .filter(|s| !s.auto && s.group != 0)
            .count();
    assert!(n_formas > 30, "texto com muitas formas: {n_formas}");
    a.layout.focus = Some(Pane::Flat(v));
    let ctx = egui::Context::default();
    let conta = |t: &[String]| {
        t.iter()
            .filter(|s| s.starts_with("cego") || s.starts_with("une"))
            .count()
    };

    // com uma forma do texto selecionada: só o rótulo dela
    assert!(a.selected.is_some());
    let _ = texts_of_frame(&mut a, &ctx);
    let com_selecao = conta(&texts_of_frame(&mut a, &ctx));
    assert!(
        com_selecao <= 1,
        "{com_selecao} rótulos com uma forma selecionada"
    );
    // sem seleção e sem mouse sobre as formas: nenhum rótulo de profundidade
    a.selected = None;
    let _ = texts_of_frame(&mut a, &ctx);
    let sem = conta(&texts_of_frame(&mut a, &ctx));
    assert_eq!(sem, 0, "{sem} rótulos para {n_formas} formas de texto");
}

/// A legenda cobre as cores realmente usadas nas formas.
#[test]
fn legenda_usa_as_mesmas_cores_das_vistas() {
    use crate::app::layout::LEGEND;
    assert_eq!(legend_color(0), egui::Color32::from_rgb(80, 150, 255));
    assert_eq!(legend_color(2), egui::Color32::from_rgb(255, 90, 90));
    assert_eq!(LEGEND.len(), 9);
    let nomes: Vec<_> = LEGEND.iter().map(|(n, _)| *n).collect();
    assert!(nomes.iter().any(|n| n.contains("Corte")));
    assert!(nomes.iter().any(|n| n.contains("construção")));
}

/// Recursos agrupados (texto) não giram e as propriedades dele não oferecem
/// editar uma letra; formas soltas continuam girando.
#[test]
fn recurso_agrupado_nao_gira_e_forma_solta_gira() {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(60.0, 12.0, 40.0),
    )));
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    let (p, n) = top_hit(&a).unwrap();
    let v = picking::face_view(n);
    a.finish.text = "AB".into();
    a.place_finish_3d(
        v,
        view_point(v, p),
        p[v.depth_axis()],
        n[v.depth_axis()].signum(),
    );
    let antes = serde_json::to_string(a.sk.view(v)).unwrap();
    a.rotate_selected();
    assert_eq!(
        serde_json::to_string(a.sk.view(v)).unwrap(),
        antes,
        "texto intacto"
    );
    assert!(a.status.contains("agrupados"), "{}", a.status);

    a.add_shape(
        v,
        Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Cut,
        ),
    );
    let tam = a.sk.view(v).last().unwrap().size();
    a.rotate_selected();
    let depois = a.sk.view(v).last().unwrap().size().unwrap();
    assert_eq!(
        tam.map(|t| (t.1, t.0)),
        Some(depois),
        "retângulo solto girou 90°"
    );

    // propriedades de um grupo desenham sem as medidas de uma letra
    a.selected = Some((
        v,
        a.sk.view(v)
            .iter()
            .position(|s| s.group != 0 && !s.auto)
            .unwrap(),
    ));
    a.select_ribbon_tab(RibbonTab::Sketch);
    let ctx = egui::Context::default();
    let _ = texts_of_frame(&mut a, &ctx);
    let _ = texts_of_frame(&mut a, &ctx);
    let t = texts_of_frame(&mut a, &ctx).join("\n");
    assert!(t.contains("formas agrupadas"), "{t}");
    assert!(
        !t.contains("Larg"),
        "não oferece editar a largura de uma letra"
    );
}

/// Roda um quadro no instante `t` (segundos) e devolve textos e cursor.
fn frame_at(
    ctx: &egui::Context,
    a: &mut App,
    t: f64,
    events: Vec<egui::Event>,
) -> (Vec<String>, egui::CursorIcon) {
    let mut out = ctx.run_ui(
        egui::RawInput {
            time: Some(t),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            events,
            ..Default::default()
        },
        |ui| a.draw_ui(ui),
    );
    out.textures_delta.clear();
    (texts_in(&out.shapes), out.platform_output.cursor_icon)
}

fn has(t: &[String], s: &str) -> bool {
    t.iter().any(|x| x.contains(s))
}

/// A faixa de etapas acompanha o trabalho e o botão certo aparece em cada fase.
#[test]
fn faixa_de_etapas_sugere_o_proximo_passo() {
    let mut a = app();
    let ctx = egui::Context::default();
    let (t, _) = frame_at(&ctx, &mut a, 0.0, vec![]);
    assert!(has(&t, "Fluxo") && has(&t, "Detalhes (opcional)"), "{t:?}");
    assert!(has(&t, "Próximo: Adicionar componentes"), "{t:?}");

    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa",
        Vec3::new(40.0, 10.0, 25.0),
    )));
    let (t, _) = frame_at(&ctx, &mut a, 0.1, vec![]);
    assert!(has(&t, "Próximo: Gerar caixa e tampa"), "{t:?}");

    a.run_step(flow::Step::Enclosure);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    let (t, _) = frame_at(&ctx, &mut a, 0.2, vec![]);
    assert!(has(&t, "Próximo: Verificar e exportar"), "{t:?}");

    let tmp = std::env::temp_dir().join(format!("etapas-{}", std::process::id()));
    a.file = tmp.to_string_lossy().into();
    a.export(false);
    let _ = std::fs::remove_file(format!("{}.stl", a.file));
    let (t, _) = frame_at(&ctx, &mut a, 0.3, vec![]);
    assert!(has(&t, "Tudo pronto"), "{t:?}");
}

/// A faixa de dica mostra a ferramenta ativa e o que o Esc faz; o cursor muda.
#[test]
fn dica_da_ferramenta_cursor_e_esc() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.set_tool(Tool::Rect);
    let _ = frame_at(&ctx, &mut a, 0.0, vec![]);
    let centro = a.layout_area.center();
    let _ = frame_at(&ctx, &mut a, 0.1, vec![egui::Event::PointerMoved(centro)]);
    let (t, cursor) = frame_at(&ctx, &mut a, 0.2, vec![egui::Event::PointerMoved(centro)]);
    assert!(has(&t, "Clique no 1º canto"), "{t:?}");
    assert!(has(&t, "Esc volta a Selecionar"));
    assert_eq!(cursor, egui::CursorIcon::Crosshair);

    // Esc: sem desenho em andamento volta a Selecionar
    let _ = frame_at(
        &ctx,
        &mut a,
        0.3,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert_eq!(a.tool, Tool::Select);
    let (t, cursor) = frame_at(&ctx, &mut a, 0.4, vec![egui::Event::PointerMoved(centro)]);
    assert!(has(&t, "Clique numa forma ou componente"), "{t:?}");
    assert_eq!(cursor, egui::CursorIcon::Default);

    // polilinha em andamento: Esc cancela o desenho primeiro, e só depois troca
    a.set_tool(Tool::Poly);
    a.poly = Some((ViewKind::Top, vec![Vec2::ZERO, Vec2::new(4.0, 0.0)]));
    let (t, _) = frame_at(&ctx, &mut a, 0.5, vec![]);
    assert!(
        has(&t, "2 ponto(s) marcado(s)") && has(&t, "Esc cancela o desenho"),
        "{t:?}"
    );
    let _ = frame_at(
        &ctx,
        &mut a,
        0.6,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert!(
        a.poly.is_none() && a.tool == Tool::Poly,
        "1º Esc só cancela"
    );
    let _ = frame_at(
        &ctx,
        &mut a,
        0.7,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert_eq!(a.tool, Tool::Select, "2º Esc volta a Selecionar");
}

/// Esc com a ajuda aberta só fecha a ajuda (não mexe na ferramenta).
#[test]
fn esc_com_ajuda_aberta_nao_troca_de_ferramenta() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.set_tool(Tool::Circle);
    a.chrome.show_help = true;
    let _ = frame_at(&ctx, &mut a, 0.0, vec![]);
    let _ = frame_at(
        &ctx,
        &mut a,
        0.1,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert!(!a.chrome.show_help);
    assert_eq!(a.tool, Tool::Circle);
}

/// O aviso flutuante mostra o resultado da ação e some; a mensagem velha da
/// barra de status vira a dica da ferramenta.
#[test]
fn aviso_flutuante_aparece_some_e_status_envelhece() {
    let mut a = app();
    let ctx = egua_ctx();
    let _ = frame_at(&ctx, &mut a, 0.0, vec![]);
    let _ = frame_at(&ctx, &mut a, 0.1, vec![]);
    a.status = "Furo redondo aplicado na face Superior.".into();
    let ocorrencias = |t: &[String]| {
        t.iter()
            .filter(|x| x.contains("Furo redondo aplicado"))
            .count()
    };
    let _ = frame_at(&ctx, &mut a, 1.0, vec![]);
    let (t, _) = frame_at(&ctx, &mut a, 1.2, vec![]);
    // barra de status + rodapé do painel lateral + aviso flutuante
    assert_eq!(ocorrencias(&t), 3, "{t:?}");
    let (t, _) = frame_at(&ctx, &mut a, 6.0, vec![]);
    assert_eq!(ocorrencias(&t), 2, "aviso sumiu: {t:?}");
    let (t, _) = frame_at(&ctx, &mut a, 20.0, vec![]);
    assert_eq!(
        ocorrencias(&t),
        1,
        "a barra de status deu lugar à dica: {t:?}"
    );
    let dica = t
        .iter()
        .filter(|x| x.contains("Clique no 1º canto"))
        .count();
    assert_eq!(dica, 2, "faixa de dica + barra de status: {t:?}");
}

fn egua_ctx() -> egui::Context {
    egui::Context::default()
}

/// Como `frame_at`, com as teclas modificadoras (Ctrl, Shift) pressionadas.
fn frame_mods(
    ctx: &egui::Context,
    a: &mut App,
    t: f64,
    mods: egui::Modifiers,
    events: Vec<egui::Event>,
) {
    let mut all = vec![egui::Event::ModifiersChanged(mods)];
    all.extend(events);
    // solta os modificadores no quadro seguinte, como o teclado de verdade
    let mut out = ctx.run_ui(
        egui::RawInput {
            time: Some(t),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            events: all,
            ..Default::default()
        },
        |ui| a.draw_ui(ui),
    );
    out.textures_delta.clear();
    let mut out = ctx.run_ui(
        egui::RawInput {
            time: Some(t + 0.001),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            events: vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)],
            ..Default::default()
        },
        |ui| a.draw_ui(ui),
    );
    out.textures_delta.clear();
}

fn right_click(pos: Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

fn key_mod(k: egui::Key, m: egui::Modifiers) -> Vec<egui::Event> {
    vec![
        egui::Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: true,
            repeat: false,
            modifiers: m,
        },
        egui::Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: false,
            repeat: false,
            modifiers: m,
        },
    ]
}

/// App com um retângulo selecionado na vista Superior, enquadrado em escala 5.
fn app_com_retangulo() -> (App, egui::Context, Rect, View2D) {
    let mut a = app();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.views[ViewKind::Top.index()] = View2D {
        pan: Vec2::new(10.0, 5.0),
        zoom: 5.0,
    };
    a.snap = 1.0;
    a.add_shape(
        ViewKind::Top,
        Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Cut,
        ),
    );
    a.set_tool(Tool::Select);
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let area = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    (a, ctx, area, vw)
}

/// Arrastar uma alça do canto redimensiona a forma; desfazer volta de uma vez.
#[test]
fn alca_do_canto_redimensiona_e_desfaz_de_uma_vez() {
    let (mut a, ctx, area, vw) = app_com_retangulo();
    assert_eq!(a.selected, Some((ViewKind::Top, 0)));
    assert!(a.can_handle(ViewKind::Top, 0));
    let canto = to_screen(area, vw, Vec2::new(20.0, 10.0));
    let alvo = to_screen(area, vw, Vec2::new(30.0, 16.0));
    let _ = frame_at(&ctx, &mut a, 0.0, vec![egui::Event::PointerMoved(canto)]);
    let (_, cursor) = frame_at(&ctx, &mut a, 0.05, vec![egui::Event::PointerMoved(canto)]);
    assert_eq!(
        cursor,
        egui::CursorIcon::ResizeNeSw,
        "cursor de redimensionar sobre a alça"
    );
    let _ = frame_at(&ctx, &mut a, 0.1, vec![press(canto, true)]);
    let mut p = canto;
    for k in 1..=10 {
        p = canto + (alvo - canto) * (k as f32 / 10.0);
        let _ = frame_at(
            &ctx,
            &mut a,
            0.1 + k as f64 * 0.02,
            vec![egui::Event::PointerMoved(p)],
        );
    }
    let _ = frame_at(&ctx, &mut a, 0.5, vec![press(p, false)]);
    // o egui informa o fim do arrasto um quadro depois de soltar o botão
    let _ = frame_at(&ctx, &mut a, 0.55, vec![]);
    assert_eq!(a.sk.view(ViewKind::Top)[0].size(), Some((30.0, 16.0)));
    assert!(a.drag_handle.is_none(), "alça solta");
    // o canto oposto não se mexeu
    match &a.sk.view(ViewKind::Top)[0].geom {
        Geometry::Rect { min, .. } => assert!(min.length() < 1e-4, "{min:?}"),
        _ => panic!(),
    }
    a.do_undo();
    assert_eq!(
        a.sk.view(ViewKind::Top)[0].size(),
        Some((20.0, 10.0)),
        "um Ctrl+Z desfaz todo o arrasto"
    );
}

/// Texto agrupado e peça gerada não oferecem alças.
#[test]
fn recursos_agrupados_e_pecas_geradas_nao_tem_alcas() {
    let (mut a, _ctx, _area, _vw) = app_com_retangulo();
    a.sk.view_mut(ViewKind::Top)[0].group = 3;
    assert!(!a.can_handle(ViewKind::Top, 0));
    a.sk.view_mut(ViewKind::Top)[0].group = 0;
    a.sk.view_mut(ViewKind::Top)[0].auto = true;
    assert!(!a.can_handle(ViewKind::Top, 0));
    a.edit_auto = Some((ViewKind::Top, 0));
    assert!(
        a.can_handle(ViewKind::Top, 0),
        "liberado por 'Editar mesmo assim'"
    );
}

/// Ctrl+D duplica, setas movem (Shift = ×10) e várias setas são um só desfazer.
#[test]
fn ctrl_d_e_setas() {
    let (mut a, ctx, _area, _vw) = app_com_retangulo();
    let n0 = a.sk.view(ViewKind::Top).len();
    frame_mods(
        &ctx,
        &mut a,
        0.0,
        egui::Modifiers::COMMAND,
        key_mod(egui::Key::D, egui::Modifiers::COMMAND),
    );
    assert_eq!(a.sk.view(ViewKind::Top).len(), n0 + 1, "{}", a.status);
    assert_eq!(
        a.selected,
        Some((ViewKind::Top, n0)),
        "a cópia fica selecionada"
    );
    assert_eq!(
        a.sk.view(ViewKind::Top)[n0].group,
        0,
        "forma solta continua solta"
    );
    a.do_undo();
    assert_eq!(a.sk.view(ViewKind::Top).len(), n0);

    // setas
    a.selected = Some((ViewKind::Top, 0));
    let c0 = a.sk.view(ViewKind::Top)[0].center();
    let undo0 = a.history.undo.len();
    let _ = frame_at(
        &ctx,
        &mut a,
        10.0,
        key_mod(egui::Key::ArrowRight, egui::Modifiers::NONE),
    );
    let _ = frame_at(
        &ctx,
        &mut a,
        10.1,
        key_mod(egui::Key::ArrowRight, egui::Modifiers::NONE),
    );
    let _ = frame_at(
        &ctx,
        &mut a,
        10.2,
        key_mod(egui::Key::ArrowUp, egui::Modifiers::NONE),
    );
    let c = a.sk.view(ViewKind::Top)[0].center();
    assert!(
        (c - c0 - Vec2::new(2.0, 1.0)).length() < 1e-3,
        "{c:?} vs {c0:?}"
    );
    assert_eq!(
        a.history.undo.len(),
        undo0 + 1,
        "setas seguidas = um passo de desfazer"
    );
    frame_mods(
        &ctx,
        &mut a,
        10.3,
        egui::Modifiers::SHIFT,
        key_mod(egui::Key::ArrowLeft, egui::Modifiers::SHIFT),
    );
    let c = a.sk.view(ViewKind::Top)[0].center();
    assert!(
        (c - c0 - Vec2::new(-8.0, 1.0)).length() < 1e-3,
        "Shift = ×10: {c:?}"
    );
    // depois de uma pausa, nova sequência vira outro passo
    let _ = frame_at(
        &ctx,
        &mut a,
        12.0,
        key_mod(egui::Key::ArrowDown, egui::Modifiers::NONE),
    );
    assert_eq!(a.history.undo.len(), undo0 + 2);
    a.do_undo();
    a.do_undo();
    assert!(
        (a.sk.view(ViewKind::Top)[0].center() - c0).length() < 1e-3,
        "tudo volta ao original"
    );
}

/// Setas movem um componente selecionado (visto de cima) e Ctrl+D o duplica
/// sem levar as ligações elétricas do original.
#[test]
fn setas_e_duplicar_para_componentes() {
    let mut a = app();
    let mut m = PlacedMold::new(mold::custom_component("Placa", Vec3::new(40.0, 10.0, 25.0)));
    m.instance = "u1".into();
    a.molds.push(m);
    a.sel_mold = Some(0);
    a.nudge_selected(3.0, 2.0, 0.0);
    assert_eq!(
        a.molds[0].pos,
        Vec3::new(3.0, 0.0, -2.0),
        "direita +x, cima = -z"
    );
    a.duplicate_selected();
    assert_eq!(a.molds.len(), 2);
    assert_eq!(a.sel_mold, Some(1));
    assert!(a.molds[1].comp.name.contains("(cópia)"));
    assert!(
        a.molds[1].instance.is_empty(),
        "a cópia não herda a instância do Fritzing"
    );
    a.do_undo();
    assert_eq!(a.molds.len(), 1);
}

/// Botão direito sobre uma forma a seleciona e abre o menu com as ações.
#[test]
fn menu_de_contexto_seleciona_e_oferece_acoes() {
    let (mut a, ctx, area, vw) = app_com_retangulo();
    a.selected = None;
    let dentro = to_screen(area, vw, Vec2::new(8.0, 4.0));
    let _ = frame_at(&ctx, &mut a, 0.0, right_click(dentro));
    assert_eq!(
        a.selected,
        Some((ViewKind::Top, 0)),
        "botão direito seleciona"
    );
    let (t, _) = frame_at(&ctx, &mut a, 0.1, vec![]);
    let t = t.join("\n");
    assert!(
        t.contains("Duplicar    Ctrl+D") && t.contains("Excluir    Del"),
        "{t}"
    );

    // fora de qualquer forma: só enquadrar
    let (mut b, ctx, area, vw) = app_com_retangulo();
    let fora = to_screen(area, vw, Vec2::new(-30.0, -20.0));
    let _ = frame_at(&ctx, &mut b, 0.0, right_click(fora));
    assert!(b.selected.is_none());
    let (t, _) = frame_at(&ctx, &mut b, 0.1, vec![]);
    assert!(has(&t, "Enquadrar tudo"), "{t:?}");
}

/// Duplo clique numa forma abre as propriedades dela.
#[test]
fn duplo_clique_abre_as_propriedades() {
    let (mut a, ctx, _, _) = app_com_retangulo();
    a.selected = None;
    a.select_ribbon_tab(RibbonTab::Enclosure);
    // trocar de aba esconde o painel de formas e muda o tamanho das vistas
    let _ = frame_at(&ctx, &mut a, -1.0, vec![]);
    let p = to_screen(
        a.layout_area,
        a.views[ViewKind::Top.index()],
        Vec2::new(8.0, 4.0),
    );
    let _ = frame_at(&ctx, &mut a, 0.0, vec![egui::Event::PointerMoved(p)]);
    for (t, evs) in [
        (0.10, vec![press(p, true)]),
        (0.15, vec![press(p, false)]),
        (0.20, vec![press(p, true)]),
        (0.25, vec![press(p, false)]),
    ] {
        let _ = frame_at(&ctx, &mut a, t, evs);
    }
    assert_eq!(a.selected, Some((ViewKind::Top, 0)));
    assert_eq!(
        a.ribbon,
        RibbonTab::Sketch,
        "abre a aba de esboço com as propriedades"
    );
}

/// Durante o arrasto de uma alça a forma acompanha o mouse passo a passo, sem
/// grudar na própria quina antiga (snap a objetos).
#[test]
fn alca_acompanha_o_mouse_sem_grudar_na_propria_quina() {
    let (mut a, ctx, area, vw) = app_com_retangulo();
    assert!(a.obj_snap, "o snap a objetos está ligado por padrão");
    let canto = to_screen(area, vw, Vec2::new(20.0, 10.0));
    let _ = frame_at(&ctx, &mut a, 0.0, vec![egui::Event::PointerMoved(canto)]);
    let _ = frame_at(&ctx, &mut a, 0.05, vec![press(canto, true)]);
    let mut tamanhos = vec![];
    for k in 1..=12 {
        let p = canto + egui::vec2(k as f32 * 2.5, k as f32 * 1.25); // 0,5 mm por passo
        let _ = frame_at(
            &ctx,
            &mut a,
            0.05 + k as f64 * 0.02,
            vec![egui::Event::PointerMoved(p)],
        );
        tamanhos.push(a.sk.view(ViewKind::Top)[0].size().unwrap().0);
    }
    // largura cresce de forma regular: nunca fica parada por vários quadros
    // (ignora os quadros iniciais, antes de o egui considerar que é um arrasto)
    let inicio = tamanhos
        .iter()
        .position(|t| *t != 20.0)
        .expect("a forma mudou");
    let paradas = tamanhos[inicio..]
        .windows(3)
        .filter(|w| w[0] == w[1] && w[1] == w[2])
        .count();
    assert_eq!(paradas, 0, "a forma travou na própria quina: {tamanhos:?}");
    assert!(tamanhos.last().unwrap() >= &24.0, "{tamanhos:?}");
}

/// Lê o maior Z (altura de impressão) e o tamanho em X e Y de um STL binário.
fn stl_extent(bytes: &[u8]) -> (Vec3, Vec3) {
    let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for t in 0..n {
        let base = 84 + t * 50 + 12; // pula a normal
        for v in 0..3 {
            let o = base + v * 12;
            let f =
                |k: usize| f32::from_le_bytes(bytes[o + k * 4..o + k * 4 + 4].try_into().unwrap());
            let p = Vec3::new(f(0), f(1), f(2));
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    (lo, hi)
}

fn app_com_caixa() -> App {
    let mut a = app();
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(60.0, 12.0, 40.0),
    )));
    a.mark_on_box();
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    // o sólido já está montado: sem isso o primeiro quadro o reconstruiria
    a.dirty = false;
    a
}

/// A verificação roda na caixa gerada, aponta a montagem sem interferência,
/// envelhece quando o sólido muda e aparece na aba Imprimir.
#[test]
fn verificacao_de_impressao_na_caixa_gerada() {
    let mut a = app_com_caixa();
    a.run_print_check();
    let r = a.print.report.as_ref().expect("relatório");
    assert_eq!(r.version, a.solid_version);
    assert_eq!(
        r.interference.map(|v| v < 0.01),
        Some(true),
        "{:?}",
        r.interference
    );
    assert_eq!(r.ranking.len(), 6, "as seis faces avaliadas");
    assert!(
        !r.gaps.is_empty() && r.gaps.iter().all(|g| g.ok()),
        "{:?}",
        r.gaps
    );
    assert!(a.print.thick.is_some(), "a espessura também roda");

    // a tela mostra os resultados
    a.select_ribbon_tab(RibbonTab::Print);
    let ctx = egui::Context::default();
    let alta = |a: &mut App, t: f64| {
        // janela alta: o egui não desenha o que fica fora da área visível
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 3200.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        out.textures_delta.clear();
        texts_in(&out.shapes)
    };
    let _ = alta(&mut a, 0.0);
    let t = alta(&mut a, 0.1);
    for esperado in [
        "Verificação de impressão",
        "Balanços",
        "Detalhes",
        "Caixa e tampa montadas não se sobrepõem",
        "Orientação",
    ] {
        assert!(has(&t, esperado), "falta '{esperado}': {t:?}");
    }
    // mudou o sólido: o relatório fica velho
    a.solid_version += 1;
    let _ = alta(&mut a, 0.2);
    let t = alta(&mut a, 0.3);
    assert!(
        has(&t, "O sólido mudou desde a última verificação"),
        "{t:?}"
    );
}

/// Furo pequeno, folga apertada e peça em T aparecem como pontos de atenção, e
/// a orientação sugerida resolve o balanço.
#[test]
fn verificacao_aponta_problemas_e_sugere_orientacao() {
    let mut a = app();
    let rect = |lo: (f32, f32), hi: (f32, f32)| {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(lo.0, lo.1),
                max: Vec2::new(hi.0, hi.1),
                corner: Corner::default(),
            },
            Op::Add,
        )
    };
    // "T" com balanço longo (15 mm de cada lado) e um furo de Ø0,6
    a.sk.view_mut(ViewKind::Front).push(Shape::new(
        Geometry::Poly {
            pts: vec![
                Vec2::new(15.0, 0.0),
                Vec2::new(25.0, 0.0),
                Vec2::new(25.0, 20.0),
                Vec2::new(40.0, 20.0),
                Vec2::new(40.0, 24.0),
                Vec2::new(0.0, 24.0),
                Vec2::new(0.0, 20.0),
                Vec2::new(15.0, 20.0),
            ],
            corners: vec![Corner::default(); 8],
        },
        Op::Add,
    ));
    a.sk.view_mut(ViewKind::Top)
        .push(rect((0.0, -10.0), (40.0, 0.0)));
    a.sk.view_mut(ViewKind::Front).push(Shape::new(
        Geometry::Circle {
            center: Vec2::new(20.0, 10.0),
            radius: 0.3,
        },
        Op::Cut,
    ));
    a.enc.fit = 0.02;
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    a.run_print_check();
    let r = a.print.report.clone().unwrap();
    assert!(r.overhang.support_area > 100.0, "{:?}", r.overhang);
    assert!(
        r.small.iter().any(|f| (f.size - 0.6).abs() < 1e-3),
        "{:?}",
        r.small
    );
    assert!(r.gaps.iter().any(|g| !g.ok()));
    assert!(
        r.interference.is_none(),
        "sem tampa gerada não mede interferência"
    );
    assert!(r.warnings() >= 3, "{}", r.warnings());
    // desenha com as marcas de balanço ligadas (3D visível)
    let ctx = egui::Context::default();
    a.print.show_overhangs = true;
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    let r = a.print.report.clone().unwrap();
    let sug = r.suggestion().expect("deve sugerir girar a peça");
    // o T em pé precisa de apoio; qualquer face que o deite ou vire resolve
    assert!(sug.support_area < 1.0, "{sug:?}");
    assert_ne!(sug.face.down(false), -Vec3::Y);

    // aplicar a sugestão resolve o balanço
    a.print.face = sug.face;
    a.run_print_check();
    let r = a.print.report.as_ref().unwrap();
    assert!(r.overhang.support_area < 1.0, "{:?}", r.overhang);
    assert!(r.suggestion().is_none(), "já é a melhor");
}

/// A face escolhida vale na exportação: o STL sai girado e apoiado em Z = 0.
#[test]
fn exportacao_usa_a_face_escolhida_na_mesa() {
    let mut a = app_com_caixa();
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    let dim = hi - lo; // x, y (altura), z (profundidade) do modelo
    let tmp = std::env::temp_dir().join(format!("face-{}", std::process::id()));
    a.file = tmp.to_string_lossy().into();
    a.profile.apply_on_export = false;
    let ler = |a: &mut App| {
        a.export(false);
        let b = std::fs::read(format!("{}.stl", a.file)).unwrap();
        let _ = std::fs::remove_file(format!("{}.stl", a.file));
        stl_extent(&b)
    };
    // padrão: fundo para baixo; a altura de impressão (Z do STL) é a do modelo
    let (l0, h0) = ler(&mut a);
    // (a exportação padrão não encosta em Z=0: isso é feito pelo fatiador)
    assert!(((h0.z - l0.z) - dim.y).abs() < 0.01, "{l0:?} {h0:?}");
    // lado direito para baixo: a altura passa a ser a largura (X) do modelo
    a.print.face = printcheck::PrintFace::Right;
    let (l1, h1) = ler(&mut a);
    assert!(l1.z.abs() < 1e-3, "apoiado em Z=0: {l1:?}");
    assert!(
        (h1.z - dim.x).abs() < 0.01,
        "altura {} vs largura {}",
        h1.z,
        dim.x
    );
    // topo para baixo equivale a virar 180°: mesma altura, apoiado em 0
    a.print.face = printcheck::PrintFace::Top;
    let (l2, h2) = ler(&mut a);
    assert!(l2.z.abs() < 1e-3 && (h2.z - dim.y).abs() < 0.01);
    // a opção automática continua seguindo "virar ao exportar"
    a.print.face = printcheck::PrintFace::Auto;
    a.print.flip = true;
    let (l3, h3) = ler(&mut a);
    assert!(l3.z.abs() < 1e-3 && (h3.z - dim.y).abs() < 0.01);
}

/// A face na mesa é salva no projeto; projetos antigos abrem com Automática.
#[test]
fn face_na_mesa_vai_para_o_projeto() {
    let mut a = app();
    a.print.face = printcheck::PrintFace::Back;
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = app();
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.print.face, printcheck::PrintFace::Back);
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("print_face");
    let mut c = app();
    c.restore_project(serde_json::from_value(v).unwrap());
    assert_eq!(c.print.face, printcheck::PrintFace::Auto);
}

/// O 3MF exportado leva a cor da aparência só quando a opção está ligada.
#[test]
fn exportar_3mf_com_e_sem_cor() {
    let mut a = app_com_caixa();
    a.material.color = [10, 200, 30];
    let tmp = std::env::temp_dir().join(format!("cor-{}", std::process::id()));
    a.file = tmp.to_string_lossy().into();
    let ler = |a: &mut App| {
        a.export(true);
        let b = std::fs::read(format!("{}.3mf", a.file)).unwrap();
        let _ = std::fs::remove_file(format!("{}.3mf", a.file));
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        let mut m = String::new();
        std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut m).unwrap();
        m
    };
    assert!(ler(&mut a).contains("displaycolor=\"#0AC81E\""));
    a.print.color = false;
    assert!(!ler(&mut a).contains("basematerials"));
}

// ---------- Objetos 3D importados ----------

fn cubo_obj(dir: &std::path::Path, nome: &str, lado: f32) -> String {
    let l = lado;
    let txt = format!(
        "v 0 0 0\nv {l} 0 0\nv {l} 0 {l}\nv 0 0 {l}\nv 0 {l} 0\nv {l} {l} 0\nv {l} {l} {l}\nv 0 {l} {l}\n\
         f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n"
    );
    let p = dir.join(nome);
    std::fs::write(&p, txt).unwrap();
    p.to_string_lossy().to_string()
}

fn pasta_temp(nome: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("modelador3d_{nome}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn importa_seleciona_e_transforma_objetos_em_grupo() {
    let dir = pasta_temp("objetos");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "a.obj", 10.0));
    a.import_model(&cubo_obj(&dir, "b.obj", 20.0));
    assert_eq!(a.obj.list.len(), 2);
    // o segundo entra ao lado do primeiro, sem sobrepor
    let (_, h0) = a.obj.list[0].bounds().unwrap();
    let (l1, _) = a.obj.list[1].bounds().unwrap();
    assert!(l1.x >= h0.x + 9.9, "{l1:?} {h0:?}");
    // o último importado fica selecionado; Todos seleciona os dois
    assert_eq!(a.obj.selected, vec![a.obj.list[1].id]);
    a.select_all_objects();
    assert_eq!(a.obj.selected.len(), 2);
    // escalar o conjunto por 2
    let antes = a.obj.list[0].pos.distance(a.obj.list[1].pos);
    a.scale_objects(2.0);
    assert!((a.obj.list[0].pos.distance(a.obj.list[1].pos) - 2.0 * antes).abs() < 1e-3);
    // desfazer volta à escala original
    a.do_undo();
    assert!((a.obj.list[0].scale - Vec3::ONE).length() < 1e-5);
    assert!(
        a.obj.list.iter().all(|o| o.mesh.is_some()),
        "malhas reanexadas"
    );
    // selecionar só um e apoiar no plano
    a.select_object(a.obj.list[0].id, false);
    a.obj.list[0].pos.y = 8.0;
    a.drop_objects_to_floor();
    assert!(a.obj.list[0].bounds().unwrap().0.y.abs() < 1e-4);
    // Ctrl alterna na seleção
    let id1 = a.obj.list[1].id;
    a.select_object(id1, true);
    assert_eq!(a.obj.selected.len(), 2);
    a.select_object(id1, true);
    assert_eq!(a.obj.selected.len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn enquadrar_selecao_ignora_objeto_distante() {
    let dir = pasta_temp("enquadrar_selecao");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "perto.obj", 10.0));
    a.import_model(&cubo_obj(&dir, "longe.obj", 20.0));
    // uma peça solta a 1 m deixaria a seleção minúscula no enquadramento geral
    a.obj.list[1].pos.x += 1000.0;
    a.select_object(a.obj.list[0].id, false);
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    a.focus_selection();
    assert_eq!(a.focus_box, Some((lo, hi)));
    assert!((a.view3d.target - (lo + hi) / 2.0).length() < 1e-4);
    assert!(
        a.view3d.dist < 100.0,
        "enquadrou o objeto distante: {}",
        a.view3d.dist
    );
    // o próximo quadro consome a caixa e centraliza também as vistas 2D
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let vw = a.views[ViewKind::Top.index()];
    let centro = (lo + hi) / 2.0;
    assert!(
        (vw.pan.x - centro.x).abs() < 1.0 && (vw.pan.y + centro.z).abs() < 1.0,
        "vista Superior fora da seleção: {:?}",
        vw.pan
    );
    // sem seleção, volta a enquadrar tudo
    a.obj.selected.clear();
    a.focus_selection();
    assert!(a.focus_box.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn objetos_duplicam_excluem_e_voltam_com_desfazer() {
    let dir = pasta_temp("objetos_dup");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "c.obj", 10.0));
    a.duplicate_selected();
    assert_eq!(a.obj.list.len(), 2);
    assert_ne!(a.obj.list[0].id, a.obj.list[1].id);
    assert_eq!(a.obj.selected, vec![a.obj.list[1].id]);
    a.delete_selected();
    assert_eq!(a.obj.list.len(), 1);
    a.do_undo();
    assert_eq!(a.obj.list.len(), 2);
    assert!(a.obj.list.iter().all(|o| o.mesh.is_some()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn objetos_vao_para_o_projeto_e_recarregam_a_malha() {
    let dir = pasta_temp("objetos_proj");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "d.obj", 10.0));
    a.obj.list[0].pos = Vec3::new(5.0, 1.0, 2.0);
    a.obj.list[0].rot = Vec3::new(0.0, 30.0, 0.0);
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = App::new();
    b.fz.rx = None;
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.obj.list.len(), 1);
    assert!(b.obj.list[0].mesh.is_some(), "relida do arquivo de origem");
    assert!((b.obj.list[0].pos - Vec3::new(5.0, 1.0, 2.0)).length() < 1e-5);
    assert!((b.obj.list[0].rot.y - 30.0).abs() < 1e-3);
    // arquivo sumiu: o projeto abre e avisa
    std::fs::remove_file(&a.obj.list[0].source).unwrap();
    let mut c = App::new();
    c.fz.rx = None;
    c.restore_project(serde_json::from_str(&json).unwrap());
    assert!(c.status.contains("com problema"), "{}", c.status);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn objetos_aparecem_na_arvore_no_3d_e_nas_vistas() {
    let dir = pasta_temp("objetos_tela");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "e.obj", 10.0));
    assert!(
        a.ghosts(false).iter().any(|g| g.alpha > 0.8),
        "objeto no 3D"
    );
    let k0 = a.obj.visual_hash();
    a.obj.list[0].pos.x += 1.0;
    assert_ne!(
        a.obj.visual_hash(),
        k0,
        "mexer no objeto invalida o quadro 3D"
    );
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let (t, _) = frame_at(&ctx, &mut a, 0.1, vec![]);
    assert!(texts_in_has(&t, "Objetos 3D (1)"), "{t:?}");
    assert!(texts_in_has(&t, "e"), "nome do objeto nas vistas/árvore");
    let _ = std::fs::remove_dir_all(dir);
}

fn texts_in_has(t: &[String], s: &str) -> bool {
    t.iter().any(|x| x.contains(s))
}

fn volume_do_objeto(a: &App, i: usize) -> f32 {
    a.obj.list[i].to_solid().unwrap().volume().abs()
}

#[test]
fn clicar_no_objeto_com_o_corte_3d_fura_o_objeto() {
    let dir = pasta_temp("obj_furo");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "f.obj", 20.0));
    a.dirty = false;
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    a.view3d.target = (lo + hi) / 2.0;
    a.view3d.dist = 80.0;
    a.layout.focus = Some(Pane::Iso);
    // de frente: o centro da tela acerta o meio da face (na diagonal seria a quina)
    a.view3d.yaw = 0.0;
    a.view3d.pitch = 0.0;
    a.set_tool(Tool::Cut3d);
    a.cut_spec.diameter = 4.0;
    a.obj.cut_depth = 0.0;
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let center = a.layout_area.center();
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(center)]);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(center)]);
    assert!(a.cut_hover.is_some(), "pré-visualização sobre o objeto");
    let antes = volume_do_objeto(&a, 0);
    frame(&ctx, &mut a, vec![press(center, true)]);
    frame(&ctx, &mut a, vec![press(center, false)]);
    assert_eq!(a.obj.list[0].ops.len(), 1, "{}", a.status);
    assert!(
        volume_do_objeto(&a, 0) < antes - 100.0,
        "o furo tirou volume: {antes} -> {} {:?}",
        volume_do_objeto(&a, 0),
        a.obj.list[0].ops
    );
    // desfazer devolve o objeto inteiro
    a.do_undo();
    assert!(a.obj.list[0].ops.is_empty());
    assert!((volume_do_objeto(&a, 0) - antes).abs() < 0.5);
    a.do_redo();
    assert_eq!(a.obj.list[0].ops.len(), 1);
    assert!(
        volume_do_objeto(&a, 0) < antes - 100.0,
        "refazer reaplica o furo"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn furo_acompanha_o_objeto_girado_e_vai_para_o_projeto() {
    let dir = pasta_temp("obj_furo_rot");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "g.obj", 20.0));
    let id = a.obj.list[0].id;
    // gira 90° em X e fura a face que ficou virada para cima
    a.obj.list[0].rot = Vec3::new(90.0, 0.0, 0.0);
    a.cut_spec.diameter = 6.0;
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    let topo = Vec3::new((lo.x + hi.x) / 2.0, hi.y, (lo.z + hi.z) / 2.0);
    a.cut_object_face(id, topo, Vec3::Y);
    let v1 = volume_do_objeto(&a, 0);
    assert!(
        (v1 - (8000.0 - std::f32::consts::PI * 9.0 * 20.0)).abs() < 8.0,
        "{v1}"
    );
    // mover o objeto leva o furo junto
    a.obj.list[0].pos += Vec3::new(50.0, 0.0, 0.0);
    assert!((volume_do_objeto(&a, 0) - v1).abs() < 1.0);
    // o projeto guarda as operações e a malha é refeita ao abrir
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = App::new();
    b.fz.rx = None;
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.obj.list[0].ops.len(), 1);
    assert!(
        (volume_do_objeto(&b, 0) - v1).abs() < 0.5,
        "{}",
        volume_do_objeto(&b, 0)
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn corte_por_plano_e_lista_de_operacoes() {
    let dir = pasta_temp("obj_plano");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "h.obj", 20.0));
    let id = a.obj.list[0].id;
    a.obj.list[0].pos = Vec3::new(10.0, 0.0, 0.0);
    // remove tudo acima de y = 15 e depois tudo à direita de x = 10
    a.plane_cut_object(id, 1, 15.0, true);
    a.plane_cut_object(id, 0, 10.0, true);
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    assert!(
        (hi.y - 15.0).abs() < 1e-3 && (hi.x - 10.0).abs() < 1e-3,
        "{lo:?} {hi:?}"
    );
    assert!((volume_do_objeto(&a, 0) - 10.0 * 15.0 * 20.0).abs() < 1.0);
    // um corte que apagaria tudo é recusado e nada muda
    let antes = a.obj.list[0].ops.len();
    a.plane_cut_object(id, 1, -5.0, true);
    assert_eq!(a.obj.list[0].ops.len(), antes);
    assert!(a.status.contains("Não foi possível"), "{}", a.status);
    // a lista aparece na aba e remover um item reaplica o resto
    a.obj.selected = vec![id];
    a.tab = Tab::Objects;
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let (t, _) = frame_at(&ctx, &mut a, 0.1, vec![]);
    assert!(t.iter().any(|x| x.contains("Operações (2)")), "{t:?}");
    a.obj.list[0].ops.remove(0);
    a.obj.list[0].rebuild().unwrap();
    assert!((volume_do_objeto(&a, 0) - 10.0 * 20.0 * 20.0).abs() < 1.0);
    let _ = std::fs::remove_dir_all(dir);
}

// ---------- Caixa × objetos ----------

/// Caixa gerada + um cubo de 20 mm que invade a parede lateral dela.
fn caixa_e_cubo(dir: &std::path::Path) -> App {
    let mut a = app_com_caixa();
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    a.import_model(&cubo_obj(dir, "x.obj", 20.0));
    // cubo centrado em Z, com 8 mm para dentro da lateral direita
    a.obj.list[0].pos = Vec3::new(hi.x + 2.0, lo.y, (lo.z + hi.z) / 2.0);
    a.update_combined();
    a
}

#[test]
fn sobreposicao_aparece_e_cada_modo_muda_o_resultado() {
    let dir = pasta_temp("cx_modos");
    let mut a = caixa_e_cubo(&dir);
    let id = a.obj.list[0].id;
    let caixa = a.solid.as_ref().unwrap().volume().abs();
    let ov = a.obj.combined.overlaps[&id];
    assert!(
        ov.volume > 50.0 && ov.area > 5.0 && ov.perimeter > 5.0,
        "{ov:?}"
    );
    assert!(
        a.obj.combined.box_shown.is_none(),
        "manter: a caixa fica como está"
    );
    // objeto fura a caixa: ela perde volume
    a.obj.list[0].box_mode = crate::combine::BoxMode::CutBox;
    a.update_combined();
    let v = a.view_solid().unwrap().volume().abs();
    assert!(v < caixa - 10.0, "{v} vs {caixa}");
    // caixa fura o objeto: o objeto cortado aparece nos fantasmas
    a.obj.list[0].box_mode = crate::combine::BoxMode::CutObject;
    a.update_combined();
    let cortado = a.obj.combined.cut_objects[&id].volume().abs();
    assert!((cortado - (8000.0 - ov.volume)).abs() < 1.0, "{cortado}");
    // fundir: a caixa ganha o volume do objeto e ele some à parte
    a.obj.list[0].box_mode = crate::combine::BoxMode::Fuse;
    a.update_combined();
    assert!(a.obj.combined.merged.contains(&id));
    assert!(a.view_solid().unwrap().volume().abs() > caixa + 100.0);
    // os modos e o deslocamento vão para o projeto
    a.obj.box_offset = Vec3::new(3.0, 0.0, 0.0);
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = App::new();
    b.fz.rx = None;
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.obj.list[0].box_mode, crate::combine::BoxMode::Fuse);
    assert_eq!(b.obj.box_offset, Vec3::new(3.0, 0.0, 0.0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn deslocar_a_caixa_passa_a_sobrepor_e_volta() {
    let dir = pasta_temp("cx_offset");
    let mut a = app_com_caixa();
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    a.import_model(&cubo_obj(&dir, "y.obj", 20.0));
    a.obj.list[0].pos = Vec3::new(hi.x + 40.0, lo.y, (lo.z + hi.z) / 2.0);
    a.update_combined();
    assert!(a.obj.combined.overlaps.is_empty(), "longe: nada a combinar");
    a.obj.box_offset = Vec3::new(35.0, 0.0, 0.0);
    a.update_combined();
    assert!(
        !a.obj.combined.overlaps.is_empty(),
        "a caixa foi arrastada sobre o objeto"
    );
    let shown = a.view_solid().unwrap().bounds().0;
    assert!(
        (shown.x - (lo.x + 35.0)).abs() < 1e-3,
        "a caixa aparece deslocada"
    );
    // os fantasmas dos componentes acompanham
    let g = a.ghosts(false);
    assert!(
        g.iter().any(|g| g.verts.iter().any(|v| v.x > hi.x)),
        "componentes deslocados"
    );
    a.obj.box_offset = Vec3::ZERO;
    a.update_combined();
    assert!(a.obj.combined.overlaps.is_empty() && a.obj.combined.box_shown.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn arrastar_a_caixa_no_3d_move_so_com_a_opcao_ligada() {
    let dir = pasta_temp("cx_arrasto");
    let mut a = app_com_caixa();
    a.import_model(&cubo_obj(&dir, "z.obj", 10.0));
    a.obj.list[0].pos = Vec3::new(500.0, 0.0, 500.0); // longe, fora do caminho
    a.obj.selected.clear();
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    a.view3d.target = (lo + hi) / 2.0;
    a.view3d.dist = (hi - lo).length() * 1.4;
    a.view3d.yaw = 0.0;
    a.view3d.pitch = 0.0;
    a.layout.focus = Some(Pane::Iso);
    a.set_tool(Tool::Select);
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let c = a.layout_area.center();
    let fim = c + egui::vec2(60.0, 0.0);
    let arrastar = |a: &mut App| {
        frame(&ctx, a, vec![egui::Event::PointerMoved(c)]);
        frame(&ctx, a, vec![press(c, true)]);
        for k in 1..=6 {
            let p = c + (fim - c) * (k as f32 / 6.0);
            frame(&ctx, a, vec![egui::Event::PointerMoved(p)]);
        }
        frame(&ctx, a, vec![press(fim, false)]);
        frame(&ctx, a, vec![]);
    };
    a.obj.move_box = false;
    arrastar(&mut a);
    assert_eq!(a.obj.box_offset, Vec3::ZERO, "sem a opção a caixa não anda");
    a.obj.move_box = true;
    arrastar(&mut a);
    assert!(a.obj.box_offset.x.abs() > 1.0, "{:?}", a.obj.box_offset);
    assert_eq!(a.obj.box_offset.y, 0.0);
    // desfazer devolve a caixa
    a.do_undo();
    assert_eq!(a.obj.box_offset, Vec3::ZERO);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn painel_mostra_a_sobreposicao_e_o_modo() {
    let dir = pasta_temp("cx_painel");
    let mut a = caixa_e_cubo(&dir);
    a.tab = Tab::Objects;
    let ctx = egui::Context::default();
    let mut alta = |t: f64| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 3200.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        out.textures_delta.clear();
        texts_in(&out.shapes)
    };
    let _ = alta(0.0);
    let t = alta(0.1);
    assert!(t.iter().any(|x| x.contains("Caixa e objetos")), "{t:?}");
    assert!(t.iter().any(|x| x.contains("Sobrepõe a caixa")), "{t:?}");
    assert!(t.iter().any(|x| x.contains("Manter separados")), "{t:?}");
    let _ = std::fs::remove_dir_all(dir);
}

// ---------- Exportação e verificação com objetos ----------

fn objetos_no_3mf(a: &mut App, nome: &str) -> String {
    a.file = std::env::temp_dir()
        .join(format!("{nome}-{}", std::process::id()))
        .to_string_lossy()
        .into();
    a.export(true);
    let caminho = format!("{}.3mf", a.file);
    let bytes = std::fs::read(&caminho).unwrap_or_else(|e| panic!("{e}: {}", a.status));
    let _ = std::fs::remove_file(&caminho);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut m = String::new();
    std::io::Read::read_to_string(&mut z.by_name("3D/3dmodel.model").unwrap(), &mut m).unwrap();
    m
}

#[test]
fn exportar_combinacao_leva_caixa_e_objetos_com_cores() {
    use crate::combine::BoxMode;
    let dir = pasta_temp("exp_comb");
    let mut a = caixa_e_cubo(&dir);
    a.profile.apply_on_export = false;
    // só a caixa: um objeto no 3MF
    assert_eq!(
        objetos_no_3mf(&mut a, "so-caixa")
            .matches("<object ")
            .count(),
        1
    );
    // combinação em modo Manter: caixa + cubo, e o aviso de interpenetração
    a.print.scope = ExportScope::Combination;
    let m = objetos_no_3mf(&mut a, "comb-manter");
    assert_eq!(m.matches("<object ").count(), 2, "{m:.200}");
    assert_eq!(m.matches("<base ").count(), 2, "uma cor por peça");
    assert!(a.status.contains("se interpenetram"), "{}", a.status);
    // caixa fura o objeto: continuam duas peças e o aviso some
    a.obj.list[0].box_mode = BoxMode::CutObject;
    a.update_combined();
    let m = objetos_no_3mf(&mut a, "comb-corta");
    assert_eq!(m.matches("<object ").count(), 2);
    assert!(!a.status.contains("se interpenetram"), "{}", a.status);
    // fundir: vira uma peça só
    a.obj.list[0].box_mode = BoxMode::Fuse;
    a.update_combined();
    assert_eq!(
        objetos_no_3mf(&mut a, "comb-funde")
            .matches("<object ")
            .count(),
        1
    );
    // sem a cor, sem materiais
    a.print.color = false;
    assert!(!objetos_no_3mf(&mut a, "comb-sem-cor").contains("basematerials"));
    // só os objetos (ele está fundido, mas "objetos" exporta o objeto inteiro)
    a.print.scope = ExportScope::Objects;
    let m = objetos_no_3mf(&mut a, "so-objetos");
    assert_eq!(m.matches("<object ").count(), 1);
    assert!(a.status.contains("1 peça"), "{}", a.status);
    // o escopo vai para o projeto
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = App::new();
    b.fz.rx = None;
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.print.scope, ExportScope::Objects);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn exportar_stl_junta_as_pecas_e_respeita_a_face_na_mesa() {
    let dir = pasta_temp("exp_stl");
    let mut a = caixa_e_cubo(&dir);
    a.profile.apply_on_export = false;
    a.print.scope = ExportScope::Combination;
    a.file = std::env::temp_dir()
        .join(format!("juntas-{}", std::process::id()))
        .to_string_lossy()
        .into();
    let ler = |a: &mut App| {
        a.export(false);
        let c = format!("{}.stl", a.file);
        let b = std::fs::read(&c).unwrap();
        let _ = std::fs::remove_file(&c);
        stl_extent(&b)
    };
    let (lo, hi) = ler(&mut a);
    // o cubo invade a lateral: o conjunto é mais largo que a caixa sozinha
    let (blo, bhi) = a.solid.as_ref().unwrap().bounds();
    assert!(hi.x - lo.x > bhi.x - blo.x + 5.0, "{lo:?} {hi:?}");
    // lado direito para baixo: tudo gira junto e se apoia em Z = 0
    a.print.face = printcheck::PrintFace::Right;
    let (lo2, hi2) = ler(&mut a);
    assert!(lo2.z.abs() < 1e-3, "{lo2:?}");
    assert!(
        (hi2.z - (hi.x - lo.x)).abs() < 0.05,
        "altura = largura do conjunto"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn objetos_sem_nada_visivel_nao_exportam() {
    let mut a = app_com_caixa();
    a.print.scope = ExportScope::Objects;
    a.file = std::env::temp_dir()
        .join(format!("vazio-{}", std::process::id()))
        .to_string_lossy()
        .into();
    a.export(false);
    assert!(a.status.contains("Nenhum objeto"), "{}", a.status);
    assert!(!std::path::Path::new(&format!("{}.stl", a.file)).exists());
    a.run_print_check();
    assert!(a.status.contains("Nenhum objeto"), "{}", a.status);
}

#[test]
fn verificacao_roda_sobre_a_combinacao_e_avisa_sobreposicao() {
    use crate::combine::BoxMode;
    let dir = pasta_temp("exp_check");
    let mut a = caixa_e_cubo(&dir);
    a.print.scope = ExportScope::Combination;
    a.run_print_check();
    let r = a.print.report.clone().unwrap();
    assert!(r.world, "analisada no referencial do mundo");
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    assert!(r.notes[0].contains("modo Manter"));
    assert!(r.warnings() >= 1);
    assert_eq!(r.version, a.check_stamp());
    // o relatório da caixa sozinha tem outro alcance
    a.print.scope = ExportScope::Box;
    assert_ne!(
        r.version,
        a.check_stamp(),
        "mudar o escopo envelhece o relatório"
    );
    a.run_print_check();
    let r2 = a.print.report.clone().unwrap();
    assert!(!r2.world && r2.notes.is_empty());
    assert_eq!(r2.version, a.solid_version);
    // fundir resolve o aviso; mexer no objeto envelhece o relatório
    a.print.scope = ExportScope::Combination;
    a.obj.list[0].box_mode = BoxMode::Fuse;
    a.update_combined();
    a.run_print_check();
    assert!(a.print.report.as_ref().unwrap().notes.is_empty());
    let v = a.check_stamp();
    a.obj.list[0].pos.x += 1.0;
    a.update_combined();
    assert_ne!(a.check_stamp(), v);
    // o painel mostra o escopo e o aviso quando há
    a.obj.list[0].box_mode = BoxMode::Keep;
    a.update_combined();
    a.run_print_check();
    a.select_ribbon_tab(RibbonTab::Print);
    let ctx = egui::Context::default();
    let alta = |a: &mut App, t: f64| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 3200.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        out.textures_delta.clear();
        texts_in(&out.shapes)
    };
    let _ = alta(&mut a, 0.0);
    let t = alta(&mut a, 0.1);
    assert!(
        t.iter().any(|x| x.contains("Caixa combinada + objetos")),
        "{t:?}"
    );
    assert!(
        t.iter()
            .any(|x| x.contains("invade a caixa em modo Manter")),
        "{t:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Esfera UV em OBJ (fechada, faces para fora) com `seg × seg/2` quadrados.
fn esfera_obj(dir: &std::path::Path, nome: &str, raio: f32, seg: u32) -> String {
    let aneis = seg / 2;
    let mut t = String::new();
    t.push_str(&format!("v 0 {} 0\n", -raio));
    for i in 1..aneis {
        let phi = std::f32::consts::PI * i as f32 / aneis as f32;
        for j in 0..seg {
            let th = 2.0 * std::f32::consts::PI * j as f32 / seg as f32;
            t.push_str(&format!(
                "v {} {} {}\n",
                raio * phi.sin() * th.cos(),
                -raio * phi.cos(),
                raio * phi.sin() * th.sin()
            ));
        }
    }
    t.push_str(&format!("v 0 {} 0\n", raio));
    let topo = 2 + (aneis - 1) * seg;
    let id = |i: u32, j: u32| 2 + (i - 1) * seg + (j % seg);
    for j in 0..seg {
        t.push_str(&format!("f 1 {} {}\n", id(1, j + 1), id(1, j)));
    }
    for i in 1..aneis - 1 {
        for j in 0..seg {
            t.push_str(&format!(
                "f {} {} {} {}\n",
                id(i, j),
                id(i, j + 1),
                id(i + 1, j + 1),
                id(i + 1, j)
            ));
        }
    }
    for j in 0..seg {
        t.push_str(&format!(
            "f {topo} {} {}\n",
            id(aneis - 1, j),
            id(aneis - 1, j + 1)
        ));
    }
    let p = dir.join(nome);
    std::fs::write(&p, t).unwrap();
    p.to_string_lossy().to_string()
}

/// Mede o tempo por quadro ao arrastar um objeto pesado sobre a caixa.
/// Rode: `cargo test --release -- --ignored --nocapture medicao_do_arrasto_de_objeto`
#[test]
#[ignore]
fn medicao_do_arrasto_de_objeto() {
    use crate::combine::BoxMode;
    let dir = pasta_temp("med_obj");
    let seg: u32 = std::env::var("SEG")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    for modo in [BoxMode::Keep, BoxMode::CutBox] {
        let mut a = app_com_caixa();
        let (lo, hi) = a.solid.as_ref().unwrap().bounds();
        a.import_model(&esfera_obj(&dir, "esfera.obj", 25.0, seg));
        let tris = a.obj.list[0].mesh.as_ref().unwrap().tris.len();
        a.obj.list[0].box_mode = modo;
        a.obj.list[0].pos = Vec3::new(hi.x - 5.0, lo.y, (lo.z + hi.z) / 2.0);
        a.tab = Tab::Objects;
        a.view3d.target = (lo + hi) / 2.0;
        a.view3d.dist = (hi - lo).length() * 1.6;
        a.view3d.yaw = 0.6;
        a.view3d.pitch = 0.5;
        a.layout.focus = Some(Pane::Iso);
        a.set_tool(Tool::Select);
        let ctx = egui::Context::default();
        for _ in 0..3 {
            frame(&ctx, &mut a, vec![]);
        }
        let c = a.layout_area.center();
        // acha um ponto da tela que acerta a esfera
        let pos0 = a.obj.list[0].pos;
        let mut alvo = c;
        'busca: for dy in (-120..=120).step_by(20) {
            for dx in (-120..=120).step_by(20) {
                let p = c + egui::vec2(dx as f32, dy as f32);
                frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
                frame(&ctx, &mut a, vec![press(p, true)]);
                // o arrasto só começa depois que o ponteiro anda com o botão apertado
                for k in 1..=3 {
                    let q = p + egui::vec2(3.0 * k as f32, 0.0);
                    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(q)]);
                }
                let achou = a.obj.drag.is_some();
                frame(&ctx, &mut a, vec![press(p + egui::vec2(9.0, 0.0), false)]);
                frame(&ctx, &mut a, vec![]);
                a.obj.list[0].pos = pos0;
                if achou {
                    alvo = p;
                    break 'busca;
                }
            }
        }
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(alvo)]);
        frame(&ctx, &mut a, vec![press(alvo, true)]);
        let antes = a.obj.list[0].pos;
        let mut tempos = vec![];
        for k in 1..=24 {
            let p = alvo + egui::vec2(k as f32 * 2.5, 0.0);
            let t0 = std::time::Instant::now();
            frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
            tempos.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        frame(
            &ctx,
            &mut a,
            vec![press(alvo + egui::vec2(60.0, 0.0), false)],
        );
        let t0 = std::time::Instant::now();
        frame(&ctx, &mut a, vec![]);
        let solto = t0.elapsed().as_secs_f64() * 1000.0;
        tempos.sort_by(|x, y| x.total_cmp(y));
        println!(
            "movimento {:?} (arrasto ativo ao soltar? {})",
            a.obj.list[0].pos - antes,
            a.obj.drag.is_some()
        );
        println!(
            "{:?}: {tris} triângulos · arrasto mediana {:.1} ms, pior {:.1} ms · quadro ao soltar {solto:.1} ms · posição {:?}",
            modo,
            tempos[tempos.len() / 2],
            tempos[tempos.len() - 1],
            a.obj.list[0].pos
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Custo de cada etapa de um quadro com objeto pesado (diagnóstico).
#[test]
#[ignore]
fn medicao_das_etapas_com_objeto_pesado() {
    use crate::combine::BoxMode;
    let dir = pasta_temp("med_etapas");
    let mut a = app_com_caixa();
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    a.import_model(&esfera_obj(&dir, "esfera.obj", 25.0, 200));
    a.obj.list[0].pos = Vec3::new(hi.x - 5.0, lo.y, (lo.z + hi.z) / 2.0);
    let t = |nome: &str, f: &mut dyn FnMut()| {
        let t0 = std::time::Instant::now();
        for _ in 0..5 {
            f();
        }
        println!("{nome}: {:.2} ms", t0.elapsed().as_secs_f64() * 200.0);
    };
    t("object_key", &mut || {
        std::hint::black_box(a.obj.visual_hash());
    });
    t("world_verts", &mut || {
        std::hint::black_box(a.obj.list[0].world_verts());
    });
    t("to_solid", &mut || {
        std::hint::black_box(a.obj.list[0].to_solid());
    });
    t("ghosts", &mut || {
        std::hint::black_box(a.ghosts(false));
    });
    for modo in [BoxMode::Keep, BoxMode::CutBox, BoxMode::CutObject] {
        a.obj.list[0].box_mode = modo;
        let mut n = 0.0;
        t(&format!("update_combined {modo:?}"), &mut || {
            n += 0.1;
            a.obj.list[0].pos.x += n;
            a.update_combined();
        });
    }
    let (b, ctx) = (&mut a, egui::Context::default());
    b.layout.focus = Some(Pane::Iso);
    for _ in 0..3 {
        frame(&ctx, b, vec![]);
    }
    let mut n = 0.0;
    t("quadro completo (3D)", &mut || {
        n += 0.1;
        b.obj.list[0].pos.z += n;
        frame(&ctx, b, vec![]);
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn malha_pesada_vira_caixa_so_durante_o_movimento() {
    let dir = pasta_temp("prev_pesada");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&esfera_obj(&dir, "e.obj", 20.0, 200));
    let tris = a.obj.list[0].mesh.as_ref().unwrap().tris.len();
    assert!(tris > super::state::HEAVY_MESH_TRIS);
    let parado = a.ghosts(false);
    let movendo = a.ghosts(true);
    assert_eq!(parado.len(), 1);
    assert_eq!(movendo.len(), 1);
    assert!(parado[0].tris.len() > 30000, "parado: a malha inteira");
    assert_eq!(
        movendo[0].tris.len(),
        12,
        "em movimento: só a caixa envolvente"
    );
    // objeto leve continua inteiro
    let mut b = App::new();
    b.fz.rx = None;
    b.import_model(&cubo_obj(&dir, "c.obj", 10.0));
    assert_eq!(b.ghosts(true)[0].tris.len(), 12);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn arrastar_objeto_adia_a_combinacao_e_ao_soltar_ela_sai_exata() {
    use crate::combine::BoxMode;
    let dir = pasta_temp("prev_adiada");
    let mut a = caixa_e_cubo(&dir);
    let id = a.obj.list[0].id;
    a.obj.list[0].box_mode = BoxMode::CutBox;
    a.update_combined();
    let caixa = a.solid.as_ref().unwrap().volume().abs();
    let cortada = a.view_solid().unwrap().volume().abs();
    assert!(cortada < caixa - 10.0);
    // começa a arrastar: o objeto anda, mas o resultado exato espera
    a.begin_object_drag(Vec3::ZERO);
    a.obj.list[0].pos.x += 30.0;
    a.update_combined();
    assert!(a.obj.combined_stale);
    assert!(
        (a.view_solid().unwrap().volume().abs() - caixa).abs() < 0.5,
        "prévia: caixa inteira"
    );
    assert!(
        a.obj.combined.overlaps.contains_key(&id),
        "a sobreposição anterior continua visível"
    );
    // soltar recalcula (o cubo saiu da parede: sem corte e sem sobreposição)
    a.obj.drag = None;
    a.update_combined();
    assert!(!a.obj.combined_stale);
    assert!(a.obj.combined.overlaps.is_empty());
    assert!((a.view_solid().unwrap().volume().abs() - caixa).abs() < 0.5);
    let _ = std::fs::remove_dir_all(dir);
}

/// A fonte padrão do egui não desenha estes símbolos (viram quadrados vazios).
/// Eles não podem aparecer em texto de interface.
#[test]
fn interface_nao_usa_simbolos_que_a_fonte_nao_desenha() {
    const PROIBIDOS: &str = "▲▼✕→←↑↓⚠≤≥";
    fn varrer(dir: &std::path::Path, achados: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                varrer(&p, achados);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let nome = p.to_string_lossy().to_string();
                if nome.contains("tests") || nome.contains("e2e") {
                    continue;
                }
                for (n, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
                    let t = l.trim_start();
                    if t.starts_with("//") {
                        continue;
                    }
                    if let Some(c) = l.chars().find(|c| PROIBIDOS.contains(*c)) {
                        achados.push(format!("{nome}:{}: '{c}'", n + 1));
                    }
                }
            }
        }
    }
    let mut achados = vec![];
    varrer(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut achados,
    );
    assert!(
        achados.is_empty(),
        "símbolos sem glifo na fonte: {achados:#?}"
    );
}

#[test]
fn previa_do_furo_no_objeto_usa_o_plano_real_da_face() {
    let dir = pasta_temp("previa_furo");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&cubo_obj(&dir, "p.obj", 20.0));
    let id = a.obj.list[0].id;
    a.cut_spec.diameter = 6.0;
    a.obj.cut_depth = 4.0;
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    let centro = (lo + hi) / 2.0;
    // face +X: o contorno fica no plano x = hi.x, com raio 3 em torno do ponto
    let p = Vec3::new(hi.x, centro.y, centro.z);
    let (anel, eixo) = a.object_cut_preview(id, p, Vec3::X).unwrap();
    assert!(
        anel.iter().all(|q| (q.x - hi.x).abs() < 0.1),
        "no plano da face"
    );
    assert!(
        anel.iter().all(|q| ((*q - p).length() - 3.0).abs() < 0.1),
        "raio do furo"
    );
    assert!(
        (eixo[1] - eixo[0]).length() - 4.0 < 1e-3,
        "o eixo tem a profundidade"
    );
    assert!(
        (eixo[1].x - (hi.x - 4.0)).abs() < 1e-3,
        "o eixo entra no objeto"
    );
    // objeto girado 90° em Y: o plano e o raio acompanham a face girada
    a.obj.list[0].rot = Vec3::new(0.0, 90.0, 0.0);
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    let c = (lo + hi) / 2.0;
    let p = Vec3::new(c.x, c.y, hi.z);
    let (anel, _) = a.object_cut_preview(id, p, Vec3::Z).unwrap();
    assert!(anel.iter().all(|q| (q.z - hi.z).abs() < 0.1));
    assert!(anel.iter().all(|q| ((*q - p).length() - 3.0).abs() < 0.1));
    // o furo real acontece onde a pré-visualização mostrou
    let antes = a.obj.list[0].to_solid().unwrap().volume().abs();
    a.cut_object_face(id, p, Vec3::Z);
    let depois = a.obj.list[0].to_solid().unwrap().volume().abs();
    let esperado = std::f32::consts::PI * 9.0 * 4.0;
    assert!(
        (antes - depois - esperado).abs() < 3.0,
        "{antes} -> {depois}"
    );
    // a prévia é desenhada com o mouse sobre o objeto, sem quebrar o quadro
    a.set_tool(Tool::Cut3d);
    a.view3d.yaw = 0.0;
    a.view3d.pitch = 0.0;
    a.view3d.target = c;
    a.view3d.dist = 80.0;
    a.layout.focus = Some(Pane::Iso);
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let m = a.layout_area.center();
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(m)]);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(m)]);
    assert!(a.obj.hover_cut.is_some(), "o alvo da prévia é o objeto");
    a.set_tool(Tool::Select);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(m)]);
    assert!(a.obj.hover_cut.is_none(), "fora do Corte 3D não há prévia");
    let _ = std::fs::remove_dir_all(dir);
}

// ---------- Seletor de arquivos ----------

/// Simula a escolha do usuário no gerenciador de arquivos: o diálogo real roda
/// numa thread e entrega o caminho por este mesmo canal.
fn escolher(a: &mut App, alvo: DialogTarget, caminho: Option<&str>) {
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(caminho.map(std::path::PathBuf::from)).unwrap();
    a.dialog = Some(super::dialogs::PendingDialog { target: alvo, rx });
    a.poll_dialog();
}

fn stl_ascii(dir: &std::path::Path, nome: &str) -> String {
    // tetraedro simples
    let t = "solid t\n\
        facet normal 0 0 -1\nouter loop\nvertex 0 0 0\nvertex 0 10 0\nvertex 10 0 0\nendloop\nendfacet\n\
        facet normal 0 -1 0\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 0 10\nendloop\nendfacet\n\
        facet normal -1 0 0\nouter loop\nvertex 0 0 0\nvertex 0 0 10\nvertex 0 10 0\nendloop\nendfacet\n\
        facet normal 1 1 1\nouter loop\nvertex 10 0 0\nvertex 0 10 0\nvertex 0 0 10\nendloop\nendfacet\n\
        endsolid t\n";
    let p = dir.join(nome);
    std::fs::write(&p, t).unwrap();
    p.to_string_lossy().to_string()
}

#[test]
fn arquivo_escolhido_no_gerenciador_ja_e_importado() {
    let dir = pasta_temp("dialogos");
    let mut a = App::new();
    a.fz.rx = None;
    // modelo 3D vira objeto
    let obj = cubo_obj(&dir, "d.obj", 10.0);
    escolher(&mut a, DialogTarget::Model3D, Some(&obj));
    assert_eq!(a.obj.list.len(), 1, "{}", a.status);
    assert_eq!(a.obj.path, obj, "o campo mostra o caminho escolhido");
    assert!(a.dialog.is_none());
    // STL de molde
    let stl = stl_ascii(&dir, "m.stl");
    escolher(&mut a, DialogTarget::MoldStl, Some(&stl));
    assert_eq!(a.molds.len(), 1, "{}", a.status);
    assert!(a.status.contains("STL importado"), "{}", a.status);
    // salvar o projeto num caminho sem extensão ganha .json, e abrir o devolve
    let proj = dir.join("meu").to_string_lossy().to_string();
    escolher(&mut a, DialogTarget::ProjectSave, Some(&proj));
    assert_eq!(a.project_path, format!("{proj}.json"));
    assert!(
        std::path::Path::new(&a.project_path).exists(),
        "{}",
        a.status
    );
    a.obj.list.clear();
    a.molds.clear();
    let salvo = a.project_path.clone();
    escolher(&mut a, DialogTarget::ProjectOpen, Some(&salvo));
    assert_eq!(a.obj.list.len(), 1, "{}", a.status);
    assert_eq!(a.molds.len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cancelar_o_dialogo_nao_muda_nada() {
    let mut a = App::new();
    a.fz.rx = None;
    escolher(&mut a, DialogTarget::Model3D, None);
    assert!(a.obj.list.is_empty() && a.dialog.is_none());
    assert_eq!(a.status, "Nenhum arquivo escolhido.");
    // canal sem resposta: continua aguardando, sem travar
    let (_tx, rx) = std::sync::mpsc::channel();
    a.dialog = Some(super::dialogs::PendingDialog {
        target: DialogTarget::Model3D,
        rx,
    });
    a.poll_dialog();
    assert!(a.dialog.is_some(), "ainda esperando a escolha");
    // se a janela do diálogo fechar sem resposta, o aplicativo segue normalmente
    let (tx, rx) = std::sync::mpsc::channel::<Option<std::path::PathBuf>>();
    drop(tx);
    a.dialog = Some(super::dialogs::PendingDialog {
        target: DialogTarget::Model3D,
        rx,
    });
    a.poll_dialog();
    assert!(a.dialog.is_none());
}

#[test]
fn botoes_de_escolher_arquivo_aparecem_e_travam_com_dialogo_aberto() {
    let mut a = App::new();
    a.fz.rx = None;
    let ctx = egui::Context::default();
    let alta = |a: &mut App, t: f64| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 3200.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        out.textures_delta.clear();
        texts_in(&out.shapes)
    };
    // só o que fica visível por padrão (seções recolhidas não desenham o conteúdo)
    for (aba, esperado) in [
        (Tab::Objects, "Escolher arquivo…"),
        (Tab::Molds, "Escolher arquivo…"),
        (Tab::Fritz, "Escolher projeto…"),
        (Tab::Print, "Abrir…"),
        (Tab::Print, "Salvar como…"),
    ] {
        a.tab = aba;
        let _ = alta(&mut a, 0.0);
        let t = alta(&mut a, 0.1);
        assert!(
            t.iter().any(|x| x == esperado),
            "{aba:?}: falta '{esperado}': {t:?}"
        );
    }
    // com um diálogo aberto, abrir outro é recusado
    let (_tx, rx) = std::sync::mpsc::channel();
    a.dialog = Some(super::dialogs::PendingDialog {
        target: DialogTarget::Model3D,
        rx,
    });
    a.browse(&ctx, DialogTarget::FzPart);
    assert!(a.status.contains("Já há uma janela"), "{}", a.status);
    assert_eq!(a.dialog.as_ref().unwrap().target, DialogTarget::Model3D);
}

// ---------- Arquivos FreeCAD (.FCStd) ----------

const FC_CILINDRO: &str = m3d_scene::fixtures::CILINDRO;
const FC_CUBO: &str = m3d_scene::fixtures::CUBO;

/// Um .FCStd mínimo: cilindro e cubo visíveis, outro cubo oculto e um esboço
/// visível sem forma.
fn fcstd_de_teste(dir: &std::path::Path, nome: &str) -> String {
    use std::io::Write;
    let xml = r#"<?xml version='1.0' encoding='utf-8'?>
<Document SchemaVersion="4">
 <Objects Count="4">
  <Object type="Part::Cylinder" name="Cylinder" id="1"/>
  <Object type="Part::Box" name="Box" id="2"/>
  <Object type="Part::Box" name="Hidden" id="3"/>
  <Object type="Sketcher::SketchObject" name="Sketch" id="4"/>
 </Objects>
 <ObjectData Count="4">
  <Object name="Cylinder"><Properties Count="3">
   <Property name="Label" type="App::PropertyString"><String value="Cilindro"/></Property>
   <Property name="Shape" type="Part::PropertyPartShape"><Part file="Cylinder.Shape.brp"/></Property>
   <Property name="Visibility" type="App::PropertyBool"><Bool value="true"/></Property>
  </Properties></Object>
  <Object name="Box"><Properties Count="3">
   <Property name="Label" type="App::PropertyString"><String value="Cubo"/></Property>
   <Property name="Shape" type="Part::PropertyPartShape"><Part file="Box.Shape.brp"/></Property>
   <Property name="Visibility" type="App::PropertyBool"><Bool value="true"/></Property>
  </Properties></Object>
  <Object name="Hidden"><Properties Count="3">
   <Property name="Label" type="App::PropertyString"><String value="Oculto"/></Property>
   <Property name="Shape" type="Part::PropertyPartShape"><Part file="Box.Shape.brp"/></Property>
   <Property name="Visibility" type="App::PropertyBool"><Bool value="false"/></Property>
  </Properties></Object>
  <Object name="Sketch"><Properties Count="2">
   <Property name="Label" type="App::PropertyString"><String value="Esboço"/></Property>
   <Property name="Visibility" type="App::PropertyBool"><Bool value="true"/></Property>
  </Properties></Object>
 </ObjectData>
</Document>"#;
    let caminho = dir.join(nome);
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        for (n, c) in [
            ("Document.xml", xml),
            ("Cylinder.Shape.brp", FC_CILINDRO),
            ("Box.Shape.brp", FC_CUBO),
        ] {
            z.start_file(n, o).unwrap();
            z.write_all(c.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    std::fs::write(&caminho, buf.into_inner()).unwrap();
    caminho.to_string_lossy().to_string()
}

#[test]
fn importa_fcstd_com_os_objetos_visiveis_na_posicao_certa() {
    let dir = pasta_temp("fcstd_import");
    let arq = fcstd_de_teste(&dir, "peca.FCStd");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&arq);
    // só os visíveis com forma: cilindro e cubo (o oculto e o esboço ficam de fora)
    assert_eq!(a.obj.list.len(), 2, "{}", a.status);
    let nomes: Vec<&str> = a.obj.list.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(nomes, ["Cilindro", "Cubo"]);
    assert!(a.status.contains("2 objeto(s)"), "{}", a.status);
    assert_eq!(
        a.obj.selected.len(),
        2,
        "o conjunto importado fica selecionado"
    );
    // eixos: o cilindro tem 70 de altura no Z do FreeCAD, que vira Y do modelo
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    assert!((hi.y - lo.y - 70.0).abs() < 0.01, "{lo:?} {hi:?}");
    assert!((hi.x - lo.x - 50.0).abs() < 0.5, "diâmetro 50 em X");
    assert!(lo.y.abs() < 0.01, "o conjunto apoia a base em y = 0");
    // a posição relativa entre as peças do arquivo se mantém: o cubo do arquivo
    // começa 20,5 mm à direita do centro do cilindro (que vai de -25 a 25)
    let (clo, _) = a.obj.list[1].bounds().unwrap();
    assert!((clo.x - lo.x - 45.5).abs() < 0.5, "{} vs {}", clo.x, lo.x);
    // o volume bate com o cilindro exato (malha inscrita, até 1% abaixo)
    let v = a.obj.list[0].to_solid().unwrap().volume().abs() as f64;
    let esperado = std::f64::consts::PI * 25.0 * 25.0 * 70.0;
    assert!(v < esperado && v > esperado * 0.99, "{v} vs {esperado}");
    // malha fechada: o cubo exato de 75 mm³ do arquivo
    let cubo = a.obj.list[1].to_solid().unwrap().volume().abs();
    assert!((cubo - 75.0).abs() < 0.01, "{cubo}");
    // importar de novo entra ao lado, sem sobrepor
    a.import_model(&arq);
    assert_eq!(a.obj.list.len(), 4);
    let direita = a.obj.list[..2]
        .iter()
        .filter_map(|o| o.bounds())
        .map(|b| b.1.x)
        .fold(f32::MIN, f32::max);
    let esquerda = a.obj.list[2..]
        .iter()
        .filter_map(|o| o.bounds())
        .map(|b| b.0.x)
        .fold(f32::MAX, f32::min);
    assert!(esquerda >= direita + 9.9, "{esquerda} vs {direita}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn tolerancia_menor_da_malha_mais_fina_e_o_projeto_relê_o_fcstd() {
    let dir = pasta_temp("fcstd_proj");
    let arq = fcstd_de_teste(&dir, "peca.FCStd");
    let mut a = App::new();
    a.fz.rx = None;
    a.obj.fc_tol = 1.0;
    a.import_model(&arq);
    let grossa = a.obj.list[0].mesh.as_ref().unwrap().tris.len();
    let mut b = App::new();
    b.fz.rx = None;
    b.obj.fc_tol = 0.02;
    b.import_model(&arq);
    let fina = b.obj.list[0].mesh.as_ref().unwrap().tris.len();
    assert!(fina > grossa * 2, "{fina} vs {grossa}");
    // o projeto guarda a peça e a tolerância; a malha volta do arquivo
    b.obj.list[0].pos.x += 3.0;
    let json = serde_json::to_string(&b.project()).unwrap();
    assert!(json.contains("\"part\":\"Cylinder\""), "nome da peça salvo");
    let mut c = App::new();
    c.fz.rx = None;
    c.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(c.obj.list.len(), 2);
    assert_eq!(
        c.obj.list[0].mesh.as_ref().unwrap().tris.len(),
        fina,
        "mesma tolerância, mesma malha"
    );
    assert!((c.obj.list[0].pos - b.obj.list[0].pos).length() < 1e-5);
    // o arquivo mudou e a peça sumiu: o projeto abre e avisa
    let sem_peca = fcstd_de_teste(&dir, "outra.FCStd");
    let mut d = App::new();
    d.fz.rx = None;
    d.import_model(&sem_peca);
    d.obj.list[0].part = Some("NaoExiste".into());
    let json = serde_json::to_string(&d.project()).unwrap();
    let mut e = App::new();
    e.fz.rx = None;
    e.restore_project(serde_json::from_str(&json).unwrap());
    assert!(
        e.status.contains("não está mais no arquivo"),
        "{}",
        e.status
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn objeto_do_fcstd_aceita_furo_porque_a_malha_e_um_solido_fechado() {
    let dir = pasta_temp("fcstd_furo");
    let arq = fcstd_de_teste(&dir, "peca.FCStd");
    let mut a = App::new();
    a.fz.rx = None;
    a.import_model(&arq);
    let id = a.obj.list[0].id;
    let (lo, hi) = a.obj.list[0].bounds().unwrap();
    let antes = a.obj.list[0].to_solid().unwrap().volume().abs();
    // fura o topo do cilindro com Ø 10, 5 mm de fundo
    a.cut_spec.diameter = 10.0;
    a.obj.cut_depth = 5.0;
    a.cut_object_face(
        id,
        Vec3::new((lo.x + hi.x) / 2.0, hi.y, (lo.z + hi.z) / 2.0),
        Vec3::Y,
    );
    assert_eq!(a.obj.list[0].ops.len(), 1, "{}", a.status);
    let depois = a.obj.list[0].to_solid().unwrap().volume().abs();
    let esperado = std::f32::consts::PI * 25.0 * 5.0;
    assert!(
        (antes - depois - esperado).abs() < 8.0,
        "{antes} -> {depois}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn fcstd_invalido_ou_sem_visiveis_avisa_sem_travar() {
    let dir = pasta_temp("fcstd_erro");
    let mut a = App::new();
    a.fz.rx = None;
    // não é um zip
    let ruim = dir.join("ruim.FCStd");
    std::fs::write(&ruim, "isto nao e um fcstd").unwrap();
    a.import_model(&ruim.to_string_lossy());
    assert!(a.obj.list.is_empty());
    assert!(
        a.status.contains("Não foi possível importar o FCStd"),
        "{}",
        a.status
    );
    // arquivo que não existe
    a.import_model("/nao/existe/x.fcstd");
    assert!(
        a.status.contains("Não foi possível importar"),
        "{}",
        a.status
    );
    // sem nada visível
    let arq = fcstd_de_teste(&dir, "peca.FCStd");
    let mut z = zip::ZipArchive::new(std::fs::File::open(&arq).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut z.by_name("Document.xml").unwrap(), &mut xml).unwrap();
    let invisivel = xml.replace("<Bool value=\"true\"/>", "<Bool value=\"false\"/>");
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        w.start_file("Document.xml", o).unwrap();
        w.write_all(invisivel.as_bytes()).unwrap();
        w.finish().unwrap();
    }
    let vazio = dir.join("vazio.FCStd");
    std::fs::write(&vazio, buf.into_inner()).unwrap();
    a.import_model(&vazio.to_string_lossy());
    assert!(a.obj.list.is_empty());
    assert!(
        a.status.contains("nenhum") || a.status.contains("visíveis"),
        "{}",
        a.status
    );
    // o seletor de arquivos também entrega .FCStd
    escolher(&mut a, DialogTarget::Model3D, Some(&arq));
    assert_eq!(a.obj.list.len(), 2, "{}", a.status);
    let _ = std::fs::remove_dir_all(dir);
}

/// Importa os .FCStd de `FCSTD_ARQUIVOS` pelo caminho do app e mostra o resultado.
#[test]
#[ignore]
fn importacao_de_fcstd_reais_pelo_app() {
    let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
        return;
    };
    for caminho in lista.split(':').filter(|c| !c.is_empty()) {
        let mut a = App::new();
        a.fz.rx = None;
        let ini = std::time::Instant::now();
        a.import_model(caminho);
        let ms = ini.elapsed().as_secs_f64() * 1000.0;
        let tris: usize = a
            .obj
            .list
            .iter()
            .filter_map(|o| o.mesh.as_ref())
            .map(|m| m.tris.len())
            .sum();
        let fechados = a
            .obj
            .list
            .iter()
            .filter(|o| {
                o.to_solid().is_some_and(|s| {
                    crate::fcstd::tessellate::is_closed(&crate::mold::MeshData {
                        verts: s.verts.clone(),
                        tris: s.tris.clone(),
                    })
                })
            })
            .count();
        let nome = caminho.rsplit('/').next().unwrap_or(caminho);
        let tam = a.obj.list.iter().filter_map(|o| o.bounds()).fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(l, h), (a, b)| (l.min(a), h.max(b)),
        );
        println!(
            "{nome}: {} objetos ({fechados} fechados), {tris} triângulos, {ms:.0} ms, conjunto {:.0}×{:.0}×{:.0} mm",
            a.obj.list.len(),
            tam.1.x - tam.0.x,
            tam.1.z - tam.0.z,
            tam.1.y - tam.0.y
        );
        if std::env::var_os("FCSTD_DETALHES").is_some() {
            for o in &a.obj.list {
                let (b, n) = o.bounds().map_or(("sem limites".into(), 0), |(l, h)| {
                    (
                        format!(
                            "{:.1}×{:.1}×{:.1} em ({:.1},{:.1},{:.1})",
                            h.x - l.x,
                            h.z - l.z,
                            h.y - l.y,
                            (l.x + h.x) / 2.0,
                            (l.z + h.z) / 2.0,
                            (l.y + h.y) / 2.0
                        ),
                        o.mesh.as_ref().map_or(0, |m| m.tris.len()),
                    )
                });
                let estado = if o.to_solid().is_some_and(|s| {
                    crate::fcstd::tessellate::is_closed(&crate::mold::MeshData {
                        verts: s.verts.clone(),
                        tris: s.tris.clone(),
                    })
                }) {
                    "fechada"
                } else {
                    "ABERTA"
                };
                println!("  {} [{estado}]: {n} tri, {b}", o.name);
            }
        }
    }
}

#[test]
fn importacao_de_fcstd_roda_em_segundo_plano_e_pode_ser_cancelada() {
    let dir = pasta_temp("fcstd_cancela");
    let arq = fcstd_de_teste(&dir, "peca.FCStd");
    // a leitura percebe o cancelamento e devolve o erro padrão
    let caminho = arq.clone();
    let job = crate::jobs::Job::spawn("teste", move || {
        while !crate::jobs::cancelada() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        crate::fcstd::read_file(&caminho, &Default::default()).map(|_| ())
    });
    job.cancel();
    assert_eq!(job.wait().unwrap_err(), crate::jobs::CANCELADO);

    // no app: a chamada não bloqueia; o resultado chega pelo quadro (poll)
    let mut a = App::new();
    a.fz.rx = None;
    a.tasks.sincronas = false;
    a.import_model(&arq);
    let ctx = egui::Context::default();
    for _ in 0..500 {
        a.poll_tarefas(&ctx);
        if !a.tasks.ocupado() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!a.tasks.ocupado(), "a importação não terminou");
    assert!(!a.obj.list.is_empty(), "{}", a.status);

    // cancelar logo após pedir não importa nada
    let mut b = App::new();
    b.fz.rx = None;
    b.tasks.sincronas = false;
    b.import_model(&arq);
    b.cancelar_tarefas();
    assert!(!b.tasks.ocupado());
    for _ in 0..50 {
        b.poll_tarefas(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(b.obj.list.is_empty());
    assert!(b.status.contains("cancelada"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn verificar_exportar_e_abrir_nao_bloqueiam_e_dao_o_mesmo_resultado() {
    let dir = pasta_temp("async_pesadas");
    let monta = || {
        let mut a = app();
        a.molds.push(PlacedMold::new(a.library[0].clone()));
        a.mark_on_box();
        a.solid = solid::build(&a.sk, BuildOpts::default());
        a.solid_version += 1;
        a
    };
    let ctx = egui::Context::default();
    let espera = |a: &mut App| {
        for _ in 0..1000 {
            a.poll_tarefas(&ctx);
            if !a.tasks.ocupado() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("a tarefa não terminou: {}", a.status);
    };
    // verificação: igual com a tarefa síncrona (teste) e assíncrona (uso real)
    let mut s = monta();
    s.run_print_check();
    let mut b = monta();
    b.tasks.sincronas = false;
    b.run_print_check();
    assert!(b.tasks.ocupado(), "deveria ter ido para segundo plano");
    assert!(b.print.report.is_none(), "o resultado só chega no poll");
    espera(&mut b);
    assert!(s.print.report.is_some() && b.print.report.is_some());
    assert_eq!(
        s.print.report.as_ref().unwrap().warnings(),
        b.print.report.as_ref().unwrap().warnings()
    );
    assert_eq!(s.status, b.status);
    assert!(b.print.report_is_current(b.check_stamp()));

    // exportação em segundo plano grava o mesmo arquivo
    let mut c = monta();
    c.tasks.sincronas = false;
    c.file = dir.join("peca").to_string_lossy().into();
    c.export(false);
    assert!(c.tasks.ocupado());
    espera(&mut c);
    assert!(c.status.starts_with("Exportado"), "{}", c.status);
    assert!(dir.join("peca.stl").metadata().unwrap().len() > 100);

    // abrir projeto em segundo plano restaura os componentes
    let mut d = monta();
    d.project_path = dir.join("p.json").to_string_lossy().into();
    d.save_project();
    let mut e = app();
    e.tasks.sincronas = false;
    e.project_path = d.project_path.clone();
    e.load_project();
    assert!(e.tasks.ocupado() && e.molds.is_empty());
    espera(&mut e);
    assert_eq!(e.molds.len(), 1, "{}", e.status);
    assert!(e.status.starts_with("Projeto aberto"), "{}", e.status);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn desfazer_e_refazer_mostram_o_nome_da_acao() {
    let mut a = app();
    assert_eq!(a.dica_desfazer(), "Desfazer (Ctrl+Z)");
    let r = Shape::new(
        Geometry::Rect {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(10.0, 10.0),
            corner: Corner::default(),
        },
        Op::Add,
    );
    a.add_shape(ViewKind::Top, r);
    assert_eq!(a.dica_desfazer(), "Desfazer: Desenhar forma (Ctrl+Z)");
    a.do_undo();
    assert_eq!(a.status, "Desfeito: Desenhar forma");
    assert_eq!(a.dica_refazer(), "Refazer: Desenhar forma (Ctrl+Y)");
    assert_eq!(a.dica_desfazer(), "Desfazer (Ctrl+Z)");
    a.do_redo();
    assert_eq!(a.status, "Refeito: Desenhar forma");
    assert_eq!(a.sk.view(ViewKind::Top).len(), 1);
}

/// Esfera UV com `n` faixas (≈ 2·n² triângulos), em mm, para medir o renderizador.
fn esfera_para_medir(n: usize) -> Solid {
    let mut verts = vec![];
    let mut tris = vec![];
    for i in 0..=n {
        let phi = std::f32::consts::PI * i as f32 / n as f32;
        for j in 0..=(2 * n) {
            let th = std::f32::consts::PI * j as f32 / n as f32;
            verts.push(Vec3::new(
                40.0 * phi.sin() * th.cos(),
                40.0 * phi.cos(),
                40.0 * phi.sin() * th.sin(),
            ));
        }
    }
    let w = (2 * n + 1) as u32;
    for i in 0..n as u32 {
        for j in 0..(2 * n) as u32 {
            let a = i * w + j;
            tris.push([a, a + w, a + 1]);
            tris.push([a + 1, a + w, a + w + 1]);
        }
    }
    Solid {
        verts,
        tris,
        edges: vec![],
    }
}

#[test]
fn renderizador_cpu_atras_do_trait_gera_a_mesma_imagem_do_rasterizador() {
    use crate::render::{CpuRaster, Frame, Renderer};
    let s = esfera_para_medir(24);
    let eye = Vec3::new(0.0, 30.0, 140.0);
    let vp = glam::camera::rh::proj::opengl::perspective(45f32.to_radians(), 1.5, 1.0, 5000.0)
        * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
    let mat = render::Material::default();
    let direto = render::render_ss(300, 200, vp, eye, Some(&s), &[], false, &mat, 1);
    let r = CpuRaster;
    assert_eq!(r.name(), "CPU (z-buffer)");
    let via_trait = r.render(&Frame {
        width: 300,
        height: 200,
        view_proj: vp,
        eye,
        solid: Some(&s),
        ghosts: &[],
        wireframe: false,
        material: &mat,
        max_ss: 1,
    });
    assert_eq!(direto.pixels, via_trait.pixels);
    assert!(direto.pixels.iter().any(|p| p.a() > 0), "imagem vazia");
}

/// Mede o rasterizador por software contra o número de triângulos (para decidir
/// quando um backend de GPU passa a valer a pena). Rode com `--ignored --nocapture`.
#[test]
#[ignore]
fn medir_renderizador_cpu_por_triangulos() {
    use crate::render::{CpuRaster, Frame, Renderer};
    let eye = Vec3::new(0.0, 30.0, 140.0);
    let vp = glam::camera::rh::proj::opengl::perspective(
        45f32.to_radians(),
        1400.0 / 900.0,
        1.0,
        5000.0,
    ) * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
    let mat = render::Material::default();
    for n in [35, 70, 100, 140, 200, 316, 450] {
        let s = esfera_para_medir(n);
        let r = CpuRaster;
        for (nome, ss) in [("em movimento (ss1)", 1), ("final (ss2)", 2)] {
            let t = std::time::Instant::now();
            let reps = 3;
            for _ in 0..reps {
                r.render(&Frame {
                    width: 1400,
                    height: 900,
                    view_proj: vp,
                    eye,
                    solid: Some(&s),
                    ghosts: &[],
                    wireframe: false,
                    material: &mat,
                    max_ss: ss,
                });
            }
            println!(
                "{:>7} triângulos, {nome}: {:.1} ms",
                s.tris.len(),
                t.elapsed().as_secs_f64() * 1e3 / reps as f64
            );
        }
    }
}

#[test]
fn tarefa_lenta_estoura_o_prazo_e_o_usuario_ve_o_motivo() {
    let mut a = app();
    a.tasks.sincronas = false;
    let job = crate::jobs::Job::spawn_com_prazo(
        "lenta",
        Some(std::time::Duration::from_millis(20)),
        || {
            while !crate::jobs::cancelada() {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            crate::jobs::traduzir_prazo::<u8>(Err(crate::jobs::CANCELADO.into())).map(|_| ())
        },
    );
    let e = job.wait().unwrap_err();
    assert!(e.contains("demorou demais"), "{e}");
    let _ = &mut a;
}

/// Desenho estilo AutoCAD: dois cliques (canto, canto) criam a forma, e o
/// arrasto continua funcionando.
#[test]
fn desenhar_por_dois_cliques_e_por_arrasto() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.snap = 0.0;
    a.obj_snap = false;
    a.set_tool(Tool::Rect);
    frame(&ctx, &mut a, vec![]);
    let c = a.layout_area.center();
    let p1 = c + egui::vec2(-60.0, -40.0);
    let p2 = c + egui::vec2(80.0, 50.0);
    let n0 = a.sk.view(ViewKind::Top).len();

    // 1º clique: só marca o ponto inicial
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p1)]);
    frame(&ctx, &mut a, vec![press(p1, true)]);
    frame(&ctx, &mut a, vec![press(p1, false)]);
    assert!(a.draft.is_some(), "o primeiro clique inicia o rascunho");
    assert_eq!(a.sk.view(ViewKind::Top).len(), n0);
    // mover o mouse não cria nada
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p2)]);
    assert_eq!(a.sk.view(ViewKind::Top).len(), n0);
    // 2º clique: cria o retângulo
    frame(&ctx, &mut a, vec![press(p2, true)]);
    frame(&ctx, &mut a, vec![press(p2, false)]);
    frame(&ctx, &mut a, vec![]);
    assert!(a.draft.is_none());
    assert_eq!(
        a.sk.view(ViewKind::Top).len(),
        n0 + 1,
        "um retângulo criado"
    );
    let (w, h) = a.sk.view(ViewKind::Top)[n0].size().unwrap();
    assert!(w > 1.0 && h > 1.0, "{w} x {h}");

    // Esc no meio do desenho cancela sem criar
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p1)]);
    frame(&ctx, &mut a, vec![press(p1, true)]);
    frame(&ctx, &mut a, vec![press(p1, false)]);
    assert!(a.draft.is_some());
    a.escape();
    assert!(a.draft.is_none());
    assert_eq!(a.sk.view(ViewKind::Top).len(), n0 + 1);

    // arrasto: pressiona, move, solta
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p1)]);
    frame(&ctx, &mut a, vec![press(p1, true)]);
    frame(
        &ctx,
        &mut a,
        vec![egui::Event::PointerMoved(p1 + egui::vec2(40.0, 30.0))],
    );
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p2)]);
    frame(&ctx, &mut a, vec![press(p2, false)]);
    frame(&ctx, &mut a, vec![]);
    assert_eq!(
        a.sk.view(ViewKind::Top).len(),
        n0 + 2,
        "arrastar também cria"
    );
}

/// Linha de comando e medidas digitadas, com eventos de teclado de verdade.
#[test]
fn digitar_comando_e_medidas_no_teclado() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.snap = 0.0;
    a.obj_snap = false;
    a.set_tool(Tool::Select);
    frame(&ctx, &mut a, vec![]);
    let texto = |s: &str| egui::Event::Text(s.to_string());
    let enter = || [key(egui::Key::Enter, true), key(egui::Key::Enter, false)];

    // "rec" + Enter escolhe o retângulo
    frame(&ctx, &mut a, vec![texto("r"), texto("e"), texto("c")]);
    assert_eq!(a.chrome.cmd.buf, "rec");
    assert_eq!(a.tool, Tool::Select, "só executa no Enter");
    frame(&ctx, &mut a, enter().to_vec());
    assert_eq!(a.tool, Tool::Rect);
    assert!(a.chrome.cmd.buf.is_empty());

    // clica o 1º canto, digita 30,20 + Enter: cria o retângulo exato
    let c = a.layout_area.center();
    let p1 = c + egui::vec2(-50.0, -30.0);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p1)]);
    frame(&ctx, &mut a, vec![press(p1, true)]);
    frame(&ctx, &mut a, vec![press(p1, false)]);
    let p2 = p1 + egui::vec2(60.0, 40.0);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p2)]);
    assert!(a.draft.is_some());
    let n = a.sk.view(ViewKind::Top).len();
    frame(
        &ctx,
        &mut a,
        vec![texto("3"), texto("0"), texto(","), texto("2"), texto("0")],
    );
    assert_eq!(a.chrome.cmd.buf, "30,20");
    frame(&ctx, &mut a, enter().to_vec());
    assert_eq!(a.sk.view(ViewKind::Top).len(), n + 1);
    let (w, h) = a.sk.view(ViewKind::Top)[n].size().unwrap();
    assert!(
        (w - 30.0).abs() < 1e-3 && (h - 20.0).abs() < 1e-3,
        "{w} x {h}"
    );

    // Esc limpa o texto sem trocar de ferramenta
    frame(&ctx, &mut a, vec![texto("x"), texto("y")]);
    assert_eq!(a.chrome.cmd.buf, "xy");
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert!(a.chrome.cmd.buf.is_empty());
    assert_eq!(a.tool, Tool::Rect);

    // números soltos, sem desenho em andamento, ainda focam a vista (tecla 1-4)
    a.layout.focus = None;
    frame(
        &ctx,
        &mut a,
        vec![
            texto("1"),
            key(egui::Key::Num1, true),
            key(egui::Key::Num1, false),
        ],
    );
    assert!(a.chrome.cmd.buf.is_empty());
}

/// Zoom janela (ZW): arrastar um retângulo enquadra aquela área, sem desenhar nada.
#[test]
fn zoom_janela_enquadra_a_area_arrastada() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.set_tool(Tool::Rect);
    frame(&ctx, &mut a, vec![]);
    let i = ViewKind::Top.index();
    let antes = a.views[i].zoom;
    a.chrome.cmd.buf = "zw".into();
    a.run_command();
    assert!(a.chrome.cmd.zoom_window);
    let c = a.layout_area.center();
    let (p1, p2) = (c + egui::vec2(-20.0, -15.0), c + egui::vec2(20.0, 15.0));
    let n = a.sk.view(ViewKind::Top).len();
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p1)]);
    frame(&ctx, &mut a, vec![press(p1, true)]);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p2)]);
    frame(&ctx, &mut a, vec![press(p2, false)]);
    frame(&ctx, &mut a, vec![]);
    assert!(!a.chrome.cmd.zoom_window, "o modo termina ao soltar");
    assert!(
        a.views[i].zoom > antes * 2.0,
        "{} -> {}",
        antes,
        a.views[i].zoom
    );
    assert_eq!(a.sk.view(ViewKind::Top).len(), n, "não desenhou");
}

/// Botão direito numa divisória (linha azul) devolve as vistas ao tamanho padrão.
#[test]
fn botao_direito_na_divisoria_volta_ao_padrao() {
    let mut a = app();
    let ctx = egui::Context::default();
    // o painel Formas ajusta a largura ao conteúdo no 2º quadro: espera assentar
    for _ in 0..4 {
        frame(&ctx, &mut a, vec![]);
    }
    let area = a.layout_area;
    let padrao = a.layout.rects(area);
    // desloca a divisória horizontal e a vertical
    for d in a.layout.dividers(area) {
        let p = d.band.center() + egui::vec2(40.0, 40.0);
        a.layout.drag_divider(&d, p);
    }
    assert_ne!(a.layout.rects(area), padrao);
    // clica com o botão direito no cruzamento das linhas (reseta as duas direções)
    let ds = a.layout.dividers(area);
    let v = ds
        .iter()
        .find(|d| d.band.height() > d.band.width())
        .unwrap();
    let h = ds
        .iter()
        .find(|d| d.band.width() > d.band.height())
        .unwrap();
    let ponto = egui::pos2(v.band.center().x, h.band.center().y);
    let sec = |pressed| egui::Event::PointerButton {
        pos: ponto,
        button: PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(ponto)]);
    frame(&ctx, &mut a, vec![sec(true)]);
    frame(&ctx, &mut a, vec![sec(false)]);
    frame(&ctx, &mut a, vec![]);
    let depois = a.layout.rects(a.layout_area);
    for ((p0, r0), (p1, r1)) in padrao.iter().zip(&depois) {
        assert_eq!(p0, p1);
        assert!(
            (r0.min - r1.min).length() < 1.0 && (r0.max - r1.max).length() < 1.0,
            "{p0:?}: {r0:?} x {r1:?}"
        );
    }
}

/// Polilinha: o ponto novo é puxado para 90° do segmento anterior ao clicar.
#[test]
fn polilinha_puxa_o_ponto_para_90_graus() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.snap = 0.0;
    a.obj_snap = true;
    a.set_tool(Tool::Poly);
    a.poly = Some((
        ViewKind::Top,
        vec![Vec2::new(0.0, 0.0), Vec2::new(30.0, 0.0)],
    ));
    frame(&ctx, &mut a, vec![]);
    let rect = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    // ~3° fora da vertical a partir de (30, 0)
    let alvo = Vec2::new(31.5, 28.0);
    let tela = to_screen(rect, vw, alvo);
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(tela)]);
    frame(&ctx, &mut a, vec![press(tela, true)]);
    frame(&ctx, &mut a, vec![press(tela, false)]);
    let (_, pts) = a.poly.clone().unwrap();
    assert_eq!(pts.len(), 3);
    assert!(
        (pts[2].x - 30.0).abs() < 1e-3,
        "ficou vertical, 90° do segmento anterior: {:?}",
        pts[2]
    );
    assert!(pts[2].y > 20.0);
}

/// O 3D só nasce quando há vistas suficientes: uma vista sozinha só projeta
/// a linha amarela nas outras.
#[test]
fn desenhar_uma_vista_nao_gera_3d_mas_duas_geram() {
    let mut a = app();
    let ctx = egui::Context::default();
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(x0, y0),
                max: Vec2::new(x1, y1),
                corner: Corner::default(),
            },
            Op::Add,
        )
    };
    a.add_shape(ViewKind::Top, rect(0.0, -30.0, 40.0, 0.0));
    frame(&ctx, &mut a, vec![]);
    assert!(a.solid.is_none(), "só a Superior: sem 3D");
    assert!(
        a.status.contains("Falta desenhar outra vista"),
        "{}",
        a.status
    );
    // a projeção nas outras vistas continua existindo
    assert!(!a.projections(ViewKind::Front).is_empty());
    a.add_shape(ViewKind::Front, rect(0.0, 0.0, 40.0, 20.0));
    frame(&ctx, &mut a, vec![]);
    assert!(a.solid.is_some(), "Superior + Frontal geram o 3D");
}

/// Polilinha nasce oca (parede escolhida no painel) e a espessura sobrevive ao salvar.
#[test]
fn polilinha_nasce_oca_com_a_parede_do_painel() {
    let mut a = app();
    a.wall_default = 3.0;
    a.poly = Some((
        ViewKind::Top,
        vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(20.0, 30.0),
        ],
    ));
    a.finish_poly();
    let s = a.sk.view(ViewKind::Top)[0].clone();
    assert_eq!(s.wall, 3.0);
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = app();
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.sk.view(ViewKind::Top)[0].wall, 3.0);
    // retângulo continua maciço
    a.add_shape(
        ViewKind::Front,
        Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(10.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        ),
    );
    assert_eq!(a.sk.view(ViewKind::Front)[0].wall, 0.0);
}

/// Camada travada não se seleciona; oculta some das projeções; formas novas
/// vão para a camada ativa.
#[test]
fn camadas_travam_ocultam_e_recebem_formas_novas() {
    let mut a = app();
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(x0, y0),
                max: Vec2::new(x1, y1),
                corner: Corner::default(),
            },
            Op::Add,
        )
    };
    a.add_shape(ViewKind::Top, rect(0.0, 0.0, 20.0, 20.0));
    let id = a.sk.add_layer("Tampa");
    a.sk.active_layer = id;
    a.add_shape(ViewKind::Top, rect(30.0, 0.0, 50.0, 20.0));
    assert_eq!(a.sk.view(ViewKind::Top)[0].layer, 0);
    assert_eq!(
        a.sk.view(ViewKind::Top)[1].layer,
        id,
        "a nova vai para a camada ativa"
    );

    // travar: clicar na forma não a seleciona
    a.sk.layers[1].locked = true;
    a.select_at(ViewKind::Top, Vec2::new(40.0, 10.0), 1.0);
    assert!(a.selected.is_none());
    a.select_at(ViewKind::Top, Vec2::new(10.0, 10.0), 1.0);
    assert_eq!(a.selected, Some((ViewKind::Top, 0)));

    // ocultar: a forma some das projeções das outras vistas
    a.sk.layers[1].locked = false;
    let n = a.projections(ViewKind::Front).len();
    a.sk.layers[1].visible = false;
    assert_eq!(a.projections(ViewKind::Front).len(), n - 1);
    a.select_at(ViewKind::Top, Vec2::new(40.0, 10.0), 1.0);
    assert!(a.selected.is_none(), "oculta não é clicável");

    // as camadas sobrevivem ao salvar e ao desfazer
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = app();
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.sk.layers.len(), 2);
    assert!(!b.sk.layers[1].visible);
    assert_eq!(b.sk.active_layer, id);
}

/// O conteúdo de nenhuma aba pode empurrar o painel lateral: ele mantém a
/// largura padrão (menor que antes) e o que não couber rola na horizontal.
/// Também confere com um projeto real (componentes, caixa, forma selecionada).
#[test]
fn painel_lateral_nao_cresce_com_o_conteudo() {
    let abas = [
        Tab::Draw,
        Tab::Molds,
        Tab::Fritz,
        Tab::Enc,
        Tab::Print,
        Tab::Finish,
        Tab::Objects,
    ];
    let mut a = app();
    if let Some((mut index, files)) = examples()
        && let Some(file) = files.first()
    {
        a.fz.index = std::mem::take(&mut index);
        a.fz.proj = file.to_string_lossy().into();
        a.fz.replace = true;
        a.import_fz_project();
        a.sel_mold = Some(0);
        a.mark_on_box();
    }
    a.add_shape(
        ViewKind::Top,
        Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        ),
    );
    for tab in abas {
        let ctx = egui::Context::default();
        a.tab = tab;
        for _ in 0..4 {
            frame(&ctx, &mut a, vec![]);
        }
        let painel = a.layout_area.min.x;
        assert!(painel < 300.0, "{tab:?}: painel com {painel} px");
    }
}

/// Clicar na aba ativa da barra de comandos recolhe; clicar de novo abre.
/// (A barra começa aberta desde o P3; este teste media o contrário.)
#[test]
fn clicar_na_aba_ativa_recolhe_a_barra() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.select_ribbon_tab(RibbonTab::Components);
    assert!(a.chrome.ribbon_open, "começa aberta");
    frame(&ctx, &mut a, vec![]);
    let aba = Pos2::new(80.0, 16.0); // 1ª aba: Componentes (ativa)
    let clique = |a: &mut App, ctx: &egui::Context| {
        frame(ctx, a, vec![egui::Event::PointerMoved(aba)]);
        frame(ctx, a, vec![press(aba, true)]);
        frame(ctx, a, vec![press(aba, false)]);
        frame(ctx, a, vec![]);
    };
    let altura = |a: &App| a.layout_area.min.y;
    let aberta = altura(&a);
    clique(&mut a, &ctx); // mesma aba de novo: recolhe
    let fechada = altura(&a);
    assert!(
        fechada < aberta - 60.0 && !a.chrome.ribbon_open,
        "recolheu: {aberta} -> {fechada}"
    );
    clique(&mut a, &ctx); // abre de novo
    assert!(
        altura(&a) > fechada + 20.0 && a.chrome.ribbon_open,
        "abriu: {fechada} -> {}",
        altura(&a)
    );
}

/// Clicar de novo no que já está selecionado tira a seleção (formas, objetos, abas).
#[test]
fn clicar_de_novo_tira_a_selecao() {
    // forma numa vista 2D
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.snap = 0.0;
    a.obj_snap = false;
    a.add_shape(
        ViewKind::Top,
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(-20.0, -20.0),
                max: Vec2::new(20.0, 20.0),
                corner: Corner::default(),
            },
            Op::Add,
        ),
    );
    a.set_tool(Tool::Select);
    a.selected = None;
    frame(&ctx, &mut a, vec![]);
    let c = to_screen(
        a.layout_area,
        a.views[ViewKind::Top.index()],
        Vec2::new(5.0, 5.0),
    );
    let clique = |a: &mut App| {
        frame(&ctx, a, vec![egui::Event::PointerMoved(c)]);
        frame(&ctx, a, vec![press(c, true)]);
        frame(&ctx, a, vec![press(c, false)]);
        frame(&ctx, a, vec![]);
    };
    clique(&mut a);
    assert_eq!(a.selected, Some((ViewKind::Top, 0)), "1º clique seleciona");
    // intervalo longo para não virar duplo clique
    frame_at(&ctx, &mut a, 5.0, vec![]);
    clique(&mut a);
    assert_eq!(a.selected, None, "2º clique tira a seleção");

    // objetos 3D e componentes (listas)
    a.obj.selected = vec![7];
    a.select_object(7, false);
    assert!(a.obj.selected.is_empty());
    a.select_object(7, false);
    assert_eq!(a.obj.selected, vec![7]);

    // aba da barra de comandos
    a.chrome.ribbon_open = true;
    a.ribbon = RibbonTab::Components;
    a.toggle_ribbon_tab(RibbonTab::Components);
    assert!(!a.chrome.ribbon_open, "a ativa recolhe");
    a.toggle_ribbon_tab(RibbonTab::Components);
    assert!(a.chrome.ribbon_open, "de novo abre");
    a.toggle_ribbon_tab(RibbonTab::Print);
    assert!(
        a.chrome.ribbon_open && a.ribbon == RibbonTab::Print,
        "outra aba só troca"
    );
}

/// "R" sozinho gira a forma selecionada depois de uma breve espera; "REC" continua comando.
#[test]
fn tecla_r_gira_e_rec_continua_comando() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.set_tool(Tool::Select);
    a.add_shape(
        ViewKind::Top,
        Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(40.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        ),
    );
    let texto = |s: &str| egui::Event::Text(s.to_string());
    a.selected = Some((ViewKind::Top, 0));
    frame_at(&ctx, &mut a, 0.0, vec![]);
    frame_at(&ctx, &mut a, 1.0, vec![texto("r")]);
    let tam = |a: &App| a.sk.view(ViewKind::Top)[0].size().unwrap();
    assert_eq!(tam(&a), (40.0, 10.0), "espera um instante antes de girar");
    frame_at(&ctx, &mut a, 1.1, vec![]);
    assert_eq!(tam(&a), (40.0, 10.0));
    frame_at(&ctx, &mut a, 1.5, vec![]);
    let (w, h) = tam(&a);
    assert!(
        (w - 10.0).abs() < 1e-3 && (h - 40.0).abs() < 1e-3,
        "girou: {w} x {h}"
    );
    assert!(a.chrome.cmd.buf.is_empty());

    // R seguido de mais letras não gira: vira o comando REC
    a.selected = Some((ViewKind::Top, 0));
    frame_at(&ctx, &mut a, 2.0, vec![texto("r")]);
    frame_at(&ctx, &mut a, 2.1, vec![texto("e"), texto("c")]);
    frame_at(&ctx, &mut a, 3.0, vec![]);
    assert_eq!(a.chrome.cmd.buf, "rec");
    assert_eq!(tam(&a).0.round(), 10.0, "não girou de novo");
}

#[test]
fn programa_abre_no_primeiro_passo_do_fluxo() {
    let mut a = app();
    a.aba_inicial();
    assert_eq!(a.ribbon, RibbonTab::Components);
    assert_eq!(a.tab, Tab::Fritz);
    assert!(a.chrome.ribbon_open, "a barra de comandos abre aberta (P3)");
}

/// S-14: salvar ou exportar por cima de um arquivo que já existia pergunta antes;
/// depois de confirmado (ou de gravado nesta sessão) não pergunta de novo.
#[test]
fn substituir_arquivo_existente_pede_confirmacao() {
    let dir = std::env::temp_dir().join(format!("m3d-confirma-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let alvo = dir.join("proj.json");
    std::fs::write(&alvo, "ANTIGO").unwrap();
    let mut a = app();
    let ctx = egui::Context::default();
    a.project_path = alvo.to_string_lossy().into();
    a.save_project();
    assert!(a.chrome.confirmar.is_some(), "deveria perguntar");
    assert_eq!(
        std::fs::read_to_string(&alvo).unwrap(),
        "ANTIGO",
        "nada foi gravado ainda"
    );
    // cancelar (Esc) mantém o arquivo
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)],
    );
    assert!(a.chrome.confirmar.is_none());
    assert_eq!(std::fs::read_to_string(&alvo).unwrap(), "ANTIGO");
    // de novo, e confirmar
    a.save_project();
    a.chrome.confirmar = None;
    a.chrome.gravados.push(a.project_path.clone());
    a.save_project();
    assert_ne!(
        std::fs::read_to_string(&alvo).unwrap(),
        "ANTIGO",
        "confirmado: gravou"
    );
    // gravado nesta sessão: não pergunta mais
    a.save_project();
    assert!(a.chrome.confirmar.is_none());
    // arquivo novo nunca pergunta
    a.project_path = dir.join("novo.json").to_string_lossy().into();
    a.save_project();
    assert!(a.chrome.confirmar.is_none() && dir.join("novo.json").exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// Seleção múltipla: Ctrl+clique, janela, camada; mover, girar, duplicar e excluir juntas.
#[test]
fn selecao_multipla_move_copia_gira_e_exclui_juntas() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.snap = 0.0;
    a.obj_snap = false;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(x0, y0),
                max: Vec2::new(x1, y1),
                corner: Corner::default(),
            },
            Op::Add,
        )
    };
    for (x0, y0, x1, y1) in [
        (0.0, 0.0, 10.0, 6.0),
        (20.0, 0.0, 30.0, 6.0),
        (60.0, 0.0, 70.0, 6.0),
    ] {
        a.add_shape(ViewKind::Top, rect(x0, y0, x1, y1));
    }
    a.set_tool(Tool::Select);
    a.selected = None;
    frame(&ctx, &mut a, vec![]);
    let top = |a: &App, i: usize| a.sk.view(ViewKind::Top)[i].center();

    // janela da esquerda para a direita pega só as duas primeiras (inteiras dentro)
    a.selecionar_janela(
        ViewKind::Top,
        Vec2::new(-5.0, -5.0),
        Vec2::new(40.0, 20.0),
        false,
    );
    assert_eq!(a.todas_selecionadas().len(), 2);
    // Ctrl+clique tira uma e põe a outra
    a.alternar_selecao(ViewKind::Top, 0);
    assert_eq!(a.todas_selecionadas(), vec![(ViewKind::Top, 1)]);
    a.alternar_selecao(ViewKind::Top, 2);
    a.alternar_selecao(ViewKind::Top, 0);
    assert_eq!(a.todas_selecionadas().len(), 3);

    // setas movem todas juntas
    let antes: Vec<Vec2> = (0..3).map(|i| top(&a, i)).collect();
    a.nudge_selected(5.0, 0.0, 0.0);
    for i in 0..3 {
        assert!(
            (top(&a, i) - antes[i] - Vec2::new(5.0, 0.0)).length() < 1e-4,
            "forma {i}"
        );
    }
    // girar: cada uma vira 6 x 10
    a.rotate_selected();
    for i in 0..3 {
        let (w, h) = a.sk.view(ViewKind::Top)[i].size().unwrap();
        assert!(
            (w - 6.0).abs() < 1e-3 && (h - 10.0).abs() < 1e-3,
            "forma {i}: {w} x {h}"
        );
    }
    // duplicar: 3 cópias, e as cópias ficam selecionadas
    a.duplicate_selected();
    assert_eq!(a.sk.view(ViewKind::Top).len(), 6);
    assert_eq!(
        a.todas_selecionadas(),
        vec![(ViewKind::Top, 3), (ViewKind::Top, 4), (ViewKind::Top, 5)]
    );
    // excluir as cópias de uma vez; as originais ficam
    a.delete_selected();
    assert_eq!(a.sk.view(ViewKind::Top).len(), 3);
    assert!(a.todas_selecionadas().is_empty());
    // desfazer devolve as 3 cópias
    a.do_undo();
    assert_eq!(a.sk.view(ViewKind::Top).len(), 6);

    // camada: seleciona todas da camada, de qualquer vista
    let id = a.sk.add_layer("L");
    for i in [0usize, 2] {
        a.sk.view_mut(ViewKind::Top)[i].layer = id;
    }
    a.selecionar_camada(id);
    assert_eq!(a.todas_selecionadas().len(), 2);
    // índices velhos (a lista mudou) descartam os extras em vez de errar a forma
    a.add_shape(ViewKind::Top, rect(100.0, 0.0, 110.0, 6.0));
    assert_eq!(a.todas_selecionadas().len(), 1, "só a forma nova");
    // Esc limpa tudo
    a.selecionar_camada(id);
    a.escape();
    assert!(a.todas_selecionadas().is_empty());

    // arrastar o vazio com o mouse faz a janela
    a.set_tool(Tool::Select);
    a.selected = None;
    frame(&ctx, &mut a, vec![]);
    let vw = a.views[ViewKind::Top.index()];
    let area = a.layout_area;
    let (p1, p2) = (
        to_screen(area, vw, Vec2::new(-5.0, 12.0)),
        to_screen(area, vw, Vec2::new(45.0, -12.0)),
    );
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p1)]);
    frame(&ctx, &mut a, vec![press(p1, true)]);
    frame(
        &ctx,
        &mut a,
        vec![egui::Event::PointerMoved(p1 + egui::vec2(30.0, 30.0))],
    );
    frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p2)]);
    frame(&ctx, &mut a, vec![press(p2, false)]);
    frame(&ctx, &mut a, vec![]);
    assert!(
        a.todas_selecionadas().len() >= 2,
        "janela pegou {:?}",
        a.todas_selecionadas()
    );
}

/// M + cliques na vista: o comando de mover funciona com o mouse de verdade.
#[test]
fn comando_mover_com_cliques_do_mouse() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.layout.focus = Some(Pane::Flat(ViewKind::Top));
    a.snap = 0.0;
    a.obj_snap = false;
    a.add_shape(
        ViewKind::Top,
        Shape::new(
            Geometry::Rect {
                min: Vec2::new(0.0, 0.0),
                max: Vec2::new(10.0, 6.0),
                corner: Corner::default(),
            },
            Op::Add,
        ),
    );
    a.set_tool(Tool::Select);
    a.definir_selecao(vec![(ViewKind::Top, 0)]);
    frame(&ctx, &mut a, vec![]);
    let texto = |s: &str| egui::Event::Text(s.to_string());
    frame(&ctx, &mut a, vec![texto("m")]);
    frame(
        &ctx,
        &mut a,
        vec![key(egui::Key::Enter, true), key(egui::Key::Enter, false)],
    );
    assert!(a.editando(), "{}", a.status);
    let area = a.layout_area;
    let vw = a.views[ViewKind::Top.index()];
    let base = to_screen(area, vw, Vec2::new(5.0, 3.0));
    let destino = to_screen(area, vw, Vec2::new(35.0, 3.0));
    for p in [base, destino] {
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
        frame(&ctx, &mut a, vec![press(p, true)]);
        frame(&ctx, &mut a, vec![press(p, false)]);
    }
    frame(&ctx, &mut a, vec![]);
    let c = a.sk.view(ViewKind::Top)[0].center();
    assert!((c.x - 35.0).abs() < 0.6, "moveu 30 mm: centro em {c:?}");
    assert!(!a.editando());
}

/// Linha de construção e ranhura também são puxadas para os eixos (90°).
#[test]
fn linha_de_construcao_e_ranhura_travam_na_vertical() {
    for ferramenta in [Tool::Guide, Tool::Slot] {
        let mut a = app();
        let ctx = egui::Context::default();
        a.layout.focus = Some(Pane::Flat(ViewKind::Top));
        a.snap = 0.0;
        a.obj_snap = true;
        a.set_tool(ferramenta);
        frame(&ctx, &mut a, vec![]);
        let area = a.layout_area;
        let vw = a.views[ViewKind::Top.index()];
        let ini = to_screen(area, vw, Vec2::new(10.0, -10.0));
        // ~3° fora da vertical, 30 mm acima do início
        let fim = to_screen(area, vw, Vec2::new(11.5, 20.0));
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(ini)]);
        frame(&ctx, &mut a, vec![press(ini, true)]);
        frame(&ctx, &mut a, vec![press(ini, false)]);
        frame(&ctx, &mut a, vec![egui::Event::PointerMoved(fim)]);
        frame(&ctx, &mut a, vec![press(fim, true)]);
        frame(&ctx, &mut a, vec![press(fim, false)]);
        frame(&ctx, &mut a, vec![]);
        match ferramenta {
            Tool::Guide => {
                let (p, q) = a.guides.view(ViewKind::Top)[0];
                assert!((p.x - q.x).abs() < 1e-3, "guia vertical: {p:?} {q:?}");
            }
            _ => {
                let Geometry::Slot { angle, .. } = a.sk.view(ViewKind::Top)[0].geom else {
                    panic!("ranhura não criada")
                };
                assert!(
                    (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-3,
                    "ângulo {angle}"
                );
            }
        }
    }
}

/// Contorno real da placa: a caixa em L gera um sólido em L, menor que o retângulo.
#[test]
fn caixa_acompanha_o_contorno_da_placa_no_solido() {
    let mut a = app();
    let ptos = [
        (0.0, 0.0),
        (60.0, 0.0),
        (60.0, 15.0),
        (25.0, 15.0),
        (25.0, 40.0),
        (0.0, 40.0),
    ];
    let mut placa = PlacedMold::new(mold::custom_component("PCB", Vec3::new(60.0, 6.0, 40.0)));
    let mut sem_contorno = placa.clone();
    // contorno definido pela polilinha na vista Superior (x, -z)
    placa.set_outline_from_top(&ptos.map(|(x, z)| Vec2::new(x, -z)));
    assert_eq!(placa.comp.outline.len(), 6);
    a.molds = vec![placa];
    a.mark_on_box();
    a.generate_enclosure(crate::enclosure::Part::Base, false);
    let s_l = solid::build_defined(&a.sk, BuildOpts::default()).expect("sólido em L");
    let externo =
        a.sk.view(ViewKind::Top)
            .iter()
            .find(|s| s.auto && s.op == Op::Add)
            .unwrap()
            .clone();
    assert!(
        matches!(&externo.geom, Geometry::Poly { pts, .. } if pts.len() > 8),
        "a forma externa da caixa segue o contorno em L"
    );
    a.molds = vec![{
        sem_contorno.comp.outline.clear();
        sem_contorno
    }];
    a.mark_on_box();
    a.generate_enclosure(crate::enclosure::Part::Base, false);
    let s_r = solid::build_defined(&a.sk, BuildOpts::default()).expect("sólido retangular");
    assert!(
        s_l.volume() < s_r.volume(),
        "L {} x retângulo {}",
        s_l.volume(),
        s_r.volume()
    );
    assert!(s_l.volume() > 1000.0);
}

/// P9: Abrir projeto fica no topo, em qualquer aba, e um clique abre o seletor.
#[test]
fn abrir_projeto_esta_no_topo_em_qualquer_aba_com_um_clique() {
    for ribbon in RibbonTab::ALL {
        let mut a = app();
        let tmp = std::env::temp_dir().join(format!("m3d_p9_{ribbon:?}.json"));
        a.project_path = tmp.to_string_lossy().into();
        let _ = std::fs::remove_file(&tmp);
        let ctx = egui::Context::default();
        a.select_ribbon_tab(ribbon);
        frame(&ctx, &mut a, vec![]);
        // varre os ícones rápidos, à esquerda de Formas e Ajuda (a partir de x = 1280
        // numa janela de 1400 px; clicar neles abriria a ajuda)
        let mut achou = false;
        let mut x = 1272.0;
        while x > 1100.0 && !achou {
            let p = Pos2::new(x, 16.0);
            frame(&ctx, &mut a, vec![egui::Event::PointerMoved(p)]);
            frame(&ctx, &mut a, vec![press(p, true)]);
            frame(&ctx, &mut a, vec![press(p, false)]);
            frame(&ctx, &mut a, vec![]);
            achou = a
                .dialog
                .as_ref()
                .is_some_and(|d| d.target == dialogs::DialogTarget::ProjectOpen);
            x -= 4.0;
        }
        let _ = std::fs::remove_file(&tmp);
        assert!(
            achou,
            "{ribbon:?}: um clique no topo deveria abrir o seletor de projeto"
        );
    }
}

/// P15: digitar uma medida mostra, na faixa de dicas, como ela será lida.
#[test]
fn faixa_de_dicas_mostra_a_leitura_da_medida_digitada() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.set_tool(Tool::Rect);
    a.draft = Some((ViewKind::Top, Vec2::ZERO));
    a.chrome.cmd.buf = "40,5".into();
    let (t, _) = frame_at(&ctx, &mut a, 0.0, vec![]);
    assert!(has(&t, "40 × 5 mm"), "{t:?}");
    assert!(has(&t, "decimal é ponto"), "{t:?}");
    a.chrome.cmd.buf = "40x5".into();
    let (t, _) = frame_at(&ctx, &mut a, 0.1, vec![]);
    assert!(has(&t, "40 × 5 mm") && !has(&t, "decimal é ponto"), "{t:?}");
    a.chrome.cmd.buf.clear();
    let (t, _) = frame_at(&ctx, &mut a, 0.2, vec![]);
    assert!(!has(&t, "lido como") && has(&t, "40x20"), "{t:?}");
}

/// P12: na aba Caixa não existe "Limpar"; os botões dizem o que removem.
#[test]
fn aba_caixa_nomeia_o_que_cada_remocao_apaga() {
    let mut a = app();
    let ctx = egui::Context::default();
    a.select_ribbon_tab(RibbonTab::Enclosure);
    frame_at(&ctx, &mut a, 0.0, vec![]);
    let (t, _) = frame_at(&ctx, &mut a, 0.1, vec![]);
    assert!(!has(&t, "Limpar") && !has(&t, "Remover gerado"), "{t:?}");
    // botão da barra (duas linhas) e botão do painel lateral (uma linha)
    assert!(
        t.iter().any(|x| x == "Remover") && t.iter().any(|x| x == "caixa gerada"),
        "{t:?}"
    );
    assert!(t.iter().any(|x| x == "Remover caixa gerada"), "{t:?}");
    assert!(t.iter().any(|x| x == "parafusos"), "{t:?}");

    // remover a caixa gerada mantém o que foi desenhado à mão e desfaz com Ctrl+Z
    a.molds.push(PlacedMold::new(mold::custom_component(
        "Placa",
        Vec3::new(40.0, 10.0, 25.0),
    )));
    a.run_step(flow::Step::Enclosure);
    let auto = |a: &App| a.sk.views.iter().flatten().filter(|s| s.auto).count();
    assert!(auto(&a) > 0);
    a.clear_generated();
    assert_eq!(auto(&a), 0);
    assert_eq!(
        a.history.undo.last().map(|h| h.rotulo.as_str()),
        Some("Remover caixa gerada")
    );
}

/// Os rótulos de duas linhas dos botões de remover, já com 12 px, não ficam
/// maiores que um botão de 80 px (o botão alarga sozinho acima de 66 px).
#[test]
fn rotulos_de_remover_cabem_no_botao() {
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        for linha in ["Remover", "caixa gerada", "parafusos"] {
            let w = ui
                .painter()
                .layout_no_wrap(
                    linha.to_string(),
                    egui::FontId::proportional(tema::TEXTO_MIN_PX),
                    egui::Color32::WHITE,
                )
                .size()
                .x;
            assert!(w + 10.0 <= 80.0, "{linha}: {w} px");
        }
    });
}
