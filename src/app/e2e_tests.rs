//! Testes de ponta a ponta: projetos Fritzing reais passando por todo o fluxo
//! e interações de mouse simuladas nas vistas.

use super::*;
use crate::picking::Ray;

fn app() -> App {
    let mut a = App::new();
    a.fz_rx = None;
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
        a.fz_index = std::mem::take(&mut index);
        a.fz_proj = file.to_string_lossy().into();
        a.fz_replace = true;
        a.import_fz_project();
        index = std::mem::take(&mut a.fz_index);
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
        let (_, r) = a.thick.as_ref().expect("análise feita");
        let min = r.min.unwrap_or(0.0);
        assert!(min.is_finite() && min > 0.0, "{nome}: espessura {min}");

        // 5. exportações
        let s = a.solid.as_ref().unwrap();
        let stl = s.to_stl();
        let tris = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
        assert!(tris > 0 && stl.len() == 84 + 50 * tris, "{nome}: STL");
        assert!(export::to_3mf(s, "e2e").is_ok(), "{nome}: 3MF");

        // 6. salvar e abrir devolvem o mesmo desenho
        a.project_path = tmp.join("p.json").to_string_lossy().into();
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
        while !a.undo.is_empty() && n < 300 {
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
    a.target = (lo + hi) / 2.0;
    a.dist = (hi - lo).length() * 1.2;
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
