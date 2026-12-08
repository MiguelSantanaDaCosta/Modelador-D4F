//! Testes das interações nas vistas e no 3D.

use super::*;

fn app() -> App {
    let mut app = App::new();
    app.fz.rx = None;
    app.molds.push(PlacedMold::new(mold::custom_component(
        "Placa teste",
        Vec3::new(40.0, 12.0, 25.0),
    )));
    app
}

/// Simula um arrasto primário entre dois pontos do mundo em uma vista.
fn drag_in_view(
    a: &mut App,
    ctx: &egui::Context,
    kind: ViewKind,
    rect: Rect,
    from: Vec2,
    to: Vec2,
) {
    let vw = a.views[kind.index()];
    let p0 = to_screen(rect, vw, from);
    let p1 = to_screen(rect, vw, to);
    let mut frame = |events| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 500.0))),
                events,
                ..Default::default()
            },
            |ui| a.view2d(ui, kind, rect),
        );
        out.textures_delta.clear();
    };
    frame(vec![]);
    frame(vec![
        egui::Event::PointerMoved(p0),
        egui::Event::PointerButton {
            pos: p0,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    frame(vec![egui::Event::PointerMoved(p1)]);
    frame(vec![egui::Event::PointerButton {
        pos: p1,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);
}

#[test]
fn slot_e_poligono_regular_sao_criados_pelo_arrasto() {
    let mut a = app();
    a.views[1] = View2D {
        pan: Vec2::new(30.0, -15.0),
        zoom: 5.0,
    };
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(500.0, 400.0));
    let ctx = egui::Context::default();

    a.tool = Tool::Slot;
    a.slot_width = 6.0;
    a.new_op = Op::Join;
    drag_in_view(
        &mut a,
        &ctx,
        ViewKind::Top,
        rect,
        Vec2::new(20.0, -15.0),
        Vec2::new(40.0, -15.0),
    );
    assert_eq!(a.sk.view(ViewKind::Top).len(), 1);
    let s = &a.sk.view(ViewKind::Top)[0];
    assert_eq!(s.op, Op::Join);
    match &s.geom {
        Geometry::Slot {
            center,
            length,
            width,
            angle,
        } => {
            assert!((*center - Vec2::new(30.0, -15.0)).length() < 1e-4);
            assert!(
                (*length - 26.0).abs() < 1e-4,
                "comprimento = centro a centro + largura"
            );
            assert!((*width - 6.0).abs() < 1e-4);
            assert!(angle.abs() < 1e-4);
        }
        _ => panic!("slot deveria ser Geometry::Slot"),
    }
    assert_eq!(a.selected, Some((ViewKind::Top, 0)));

    a.tool = Tool::Polygon;
    a.poly_sides = 5;
    drag_in_view(
        &mut a,
        &ctx,
        ViewKind::Top,
        rect,
        Vec2::new(20.0, -15.0),
        Vec2::new(25.0, -15.0),
    );
    assert_eq!(a.sk.view(ViewKind::Top).len(), 2);
    let s = &a.sk.view(ViewKind::Top)[1];
    match &s.geom {
        Geometry::Poly { pts, .. } => {
            assert_eq!(pts.len(), 5);
            for p in pts {
                assert!((p.distance(Vec2::new(20.0, -15.0)) - 5.0).abs() < 1e-4);
            }
        }
        _ => panic!("polígono regular deveria ser Geometry::Poly"),
    }
    assert_eq!(a.selected, Some((ViewKind::Top, 1)));

    a.do_undo();
    assert_eq!(a.sk.view(ViewKind::Top).len(), 1);
    a.do_undo();
    assert!(a.sk.view(ViewKind::Top).is_empty());
}

#[test]
fn girar_90_em_volta_do_centro_e_desfaz() {
    let mut a = app();
    a.add_shape(
        ViewKind::Front,
        Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            Op::Add,
        ),
    );
    a.rotate_selected();
    match &a.sk.view(ViewKind::Front)[0].geom {
        Geometry::Rect { min, max, .. } => {
            assert!((*min - Vec2::new(5.0, -5.0)).length() < 1e-4, "{min:?}");
            assert!((*max - Vec2::new(15.0, 15.0)).length() < 1e-4, "{max:?}");
        }
        _ => panic!("retângulo virou outra geometria"),
    }
    a.do_undo();
    match &a.sk.view(ViewKind::Front)[0].geom {
        Geometry::Rect { min, max, .. } => {
            assert!(min.length() < 1e-4);
            assert!((*max - Vec2::new(20.0, 10.0)).length() < 1e-4);
        }
        _ => panic!("retângulo virou outra geometria"),
    }
}

#[test]
fn linha_guia_avulsa_tem_snap_e_apaga_com_desfazer() {
    let mut a = app();
    a.views[1] = View2D {
        pan: Vec2::new(110.0, 5.0),
        zoom: 5.0,
    };
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(500.0, 400.0));
    let ctx = egui::Context::default();
    a.tool = Tool::Guide;
    drag_in_view(
        &mut a,
        &ctx,
        ViewKind::Top,
        rect,
        Vec2::new(100.0, 0.0),
        Vec2::new(120.0, 10.0),
    );
    assert_eq!(a.guides.view(ViewKind::Top).len(), 1);
    let (g0, g1) = a.guides.view(ViewKind::Top)[0];
    assert!((g0 - Vec2::new(100.0, 0.0)).length() < 1e-4);
    assert!((g1 - Vec2::new(120.0, 10.0)).length() < 1e-4);
    assert_eq!(a.sel_guide, Some((ViewKind::Top, 0)));

    // Qualquer ponto da guia serve de snap.
    let near = Vec2::new(104.4, 2.4); // longe das pontas e do meio da guia
    let screen = to_screen(rect, a.views[1], near);
    let snapped = a.snap_world(ViewKind::Top, rect, a.views[1], screen);
    let on_line = projections::nearest_on_segment(g0, g1, near);
    assert!(
        (snapped - on_line).length() < 1e-4,
        "snap {snapped:?}, guia {on_line:?}"
    );

    // A guia entra no projeto salvo e no desfazer.
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = app();
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.guides.view(ViewKind::Top).len(), 1);

    a.delete_selected();
    assert!(a.guides.view(ViewKind::Top).is_empty());
    a.do_undo();
    assert_eq!(a.guides.view(ViewKind::Top).len(), 1);
}

#[test]
fn projecoes_mostram_so_formas_manuais_das_outras_vistas() {
    let mut a = app();
    let mut s = Shape::new(
        Geometry::Rect {
            min: Vec2::new(10.0, 0.0),
            max: Vec2::new(20.0, 10.0),
            corner: Corner::default(),
        },
        Op::Join,
    );
    s.span = Some((0.0, 10.0));
    a.sk.view_mut(ViewKind::Front).push(s);

    let projs = a.projections(ViewKind::Top);
    assert_eq!(projs.len(), 1);
    assert_eq!(projs[0].0, ViewKind::Front);
    assert_eq!(projs[0].1, 0);

    let mut auto = Shape::new(
        Geometry::Circle {
            center: Vec2::ZERO,
            radius: 2.0,
        },
        Op::Cut,
    );
    auto.auto = true;
    a.sk.view_mut(ViewKind::Right).push(auto);
    assert_eq!(
        a.projections(ViewKind::Top).len(),
        1,
        "formas automáticas não geram guias"
    );

    a.show_projections = false;
    assert!(a.projections(ViewKind::Top).is_empty());
}

#[test]
fn interface_desenha_projecoes_com_selecao_e_hover() {
    let mut a = app();
    let mut s = Shape::new(
        Geometry::Circle {
            center: Vec2::new(10.0, 5.0),
            radius: 3.0,
        },
        Op::Join,
    );
    s.span = Some((0.0, 10.0));
    a.sk.view_mut(ViewKind::Front).push(s);
    a.selected = Some((ViewKind::Front, 0));
    a.views[1] = View2D {
        pan: Vec2::new(10.0, -5.0),
        zoom: 10.0,
    };
    let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(400.0, 300.0));
    let hover = to_screen(rect, a.views[1], Vec2::new(10.0, -0.2));
    let ctx = egui::Context::default();
    let mut frame = |events| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 400.0))),
                events,
                ..Default::default()
            },
            |ui| a.view2d(ui, ViewKind::Top, rect),
        );
        out.textures_delta.clear();
    };
    frame(vec![]);
    frame(vec![egui::Event::PointerMoved(hover)]);
}

#[test]
fn snap_usa_as_bordas_das_projecoes() {
    let mut a = app();
    let mut s = Shape::new(
        Geometry::Rect {
            min: Vec2::new(10.0, 0.0),
            max: Vec2::new(20.0, 10.0),
            corner: Corner::default(),
        },
        Op::Join,
    );
    s.span = Some((0.0, 10.0));
    a.sk.view_mut(ViewKind::Front).push(s);
    a.snap = 1.0;
    a.obj_snap = true;
    let vw = View2D {
        pan: Vec2::new(15.0, -5.0),
        zoom: 10.0,
    };
    let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(400.0, 300.0));
    // 0,6 mm à esquerda da borda x = 10 da projeção (6 px)
    let screen = to_screen(rect, vw, Vec2::new(10.6, -5.0));
    let snapped = a.snap_world(ViewKind::Top, rect, vw, screen);
    assert!(
        (snapped.x - 10.0).abs() < 1e-4 && (snapped.y + 5.0).abs() < 1e-4,
        "sem a guia seria (11, -5): {snapped:?}"
    );
}

#[test]
fn paleta_de_saida_corta_a_peca_ativa_com_medida_nominal_e_desfaz() {
    let mut a = app();
    let before = serde_json::to_string(&a.project()).unwrap();
    a.drop_payload(
        DragPayload::Port(PortKind::UsbC),
        ViewKind::Front,
        Vec2::new(15.0, 6.0),
        0.0,
    );
    let (v, i) = a.selected.expect("recorte selecionado");
    assert_eq!(v, ViewKind::Front);
    let s = &a.sk.view(v)[i];
    assert_eq!(s.op, Op::Cut);
    match &s.geom {
        Geometry::Rect { min, max, corner } => {
            assert!((max.x - min.x - 9.0).abs() < 1e-4, "largura nominal");
            assert!((max.y - min.y - 3.4).abs() < 1e-4, "altura nominal");
            assert!((corner.size - 1.7).abs() < 1e-4, "raio USB-C");
        }
        _ => panic!("USB-C deveria ser retângulo arredondado"),
    }
    let (a0, b0) = s.span.expect("recorte cego");
    assert!((b0 - a0 - (a.cut_depth + 1.0)).abs() < 1e-4);
    assert!(a.other_sk.views.iter().all(Vec::is_empty), "tampa intocada");
    a.do_undo();
    assert_eq!(serde_json::to_string(&a.project()).unwrap(), before);
}

#[test]
fn troca_de_peca_ativa_recebe_o_recorte_e_volta_com_desfazer() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, false);
    a.set_active_part(enclosure::Part::Lid);
    assert_eq!(a.enc_part, enclosure::Part::Lid);
    assert!(a.print.flip);
    let base = serde_json::to_string(&a.other_sk).unwrap();
    a.drop_payload(
        DragPayload::Port(PortKind::Screen),
        ViewKind::Top,
        Vec2::new(10.0, -10.0),
        0.0,
    );
    assert!(
        a.sk.view(ViewKind::Top).iter().any(|s| s.op == Op::Cut),
        "a tela entra no desenho da tampa"
    );
    assert_eq!(
        serde_json::to_string(&a.other_sk).unwrap(),
        base,
        "a caixa não muda"
    );
    a.do_undo();
    assert_eq!(a.enc_part, enclosure::Part::Lid);
    assert!(!a.sk.view(ViewKind::Top).iter().any(|s| s.op == Op::Cut));
    a.do_undo();
    assert_eq!(a.enc_part, enclosure::Part::Base);
    assert!(!a.print.flip);
}

#[test]
fn historico_restaura_molde_caixa_e_orientacao_da_tampa() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, true);
    let original = serde_json::to_string(&a.project()).unwrap();
    a.push_undo();
    a.molds[0].pos.x = 70.0;
    a.generate_enclosure(enclosure::Part::Lid, false);
    assert!(a.print.flip);
    a.do_undo();
    assert_eq!(serde_json::to_string(&a.project()).unwrap(), original);
    a.do_redo();
    assert_eq!(a.molds[0].pos.x, 70.0);
    assert!(a.print.flip);
    let data = serde_json::to_string(&a.project()).unwrap();
    let loaded: Project = serde_json::from_str(&data).unwrap();
    let mut b = app();
    b.restore_project(loaded);
    assert_eq!(b.enc_part, enclosure::Part::Lid);
    assert!(b.print.flip);
    assert!(!b.other_sk.views[0].is_empty());
}

#[test]
fn mover_grupo_em_3d_preserva_furo_e_poste_e_desfaz() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, false);
    let l = enclosure::layout(&a.molds, &a.enc).unwrap();
    a.place_surface_feature(ViewKind::Top, Vec2::new(15.0, -12.0), l.cav_min.y, 1.0);
    let (v, i) = a.selected.unwrap();
    let group = a.group_shapes(v, i);
    assert_eq!(group.len(), 2);
    let original = serde_json::to_string(&a.sk).unwrap();
    a.push_undo();
    a.move_shapes(&group, Vec3::new(5.0, 2.0, -4.0));
    for (view, i, old) in group {
        let new = &a.sk.view(view)[i];
        assert!((new.center() - old.center() - Vec2::new(5.0, 4.0)).length() < 0.001);
        assert!((new.span.unwrap().0 - old.span.unwrap().0 - 2.0).abs() < 0.001);
    }
    a.do_undo();
    assert_eq!(serde_json::to_string(&a.sk).unwrap(), original);
}

#[test]
fn interface_com_caixa_e_tampa_em_todas_as_abas() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.view3d.assembly = true;
    let ctx = egui::Context::default();
    for tab in [
        Tab::Draw,
        Tab::Molds,
        Tab::Finish,
        Tab::Fritz,
        Tab::Enc,
        Tab::Print,
    ] {
        a.tab = tab;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        assert!(!out.shapes.is_empty());
        out.textures_delta.clear();
    }
    assert!(a.view3d.assembly_solid.is_some());
}

#[test]
fn corte_na_face_do_3d_remove_material_e_desfaz() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    let before = a.solid.as_ref().unwrap().volume();
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    let face = Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, hi.z);
    let ray = Ray {
        origin: face + Vec3::new(0.0, 0.0, 50.0),
        dir: -Vec3::Z,
    };
    let (p, n) = ray.solid(a.solid.as_ref().unwrap()).expect("acerta a face");
    let v = picking::face_view(n);
    assert_eq!(v, ViewKind::Front);

    a.cut_spec.kind = cuts::CutKind::Round;
    a.cut_spec.diameter = 6.0;
    let count = a.sk.view(v).len();
    a.place_cut_3d(
        v,
        view_point(v, p),
        p[v.depth_axis()],
        n[v.depth_axis()].signum(),
    );
    assert_eq!(a.sk.view(v).len(), count + 1);
    let s = a.sk.view(v).last().unwrap();
    assert_eq!(s.op, Op::Cut);
    let (s0, s1) = s.span.expect("recorte cego");
    assert!(
        s0 < p.z && s1 > p.z,
        "{s0}..{s1} deve cruzar a face {}",
        p.z
    );
    a.dirty = true;
    a.solid = solid::build(&a.sk, BuildOpts::default());
    assert!(a.solid.as_ref().unwrap().volume() < before - 1.0);

    a.do_undo();
    assert_eq!(a.sk.view(v).len(), count);
}

#[test]
fn analise_de_espessura_mede_marca_e_fica_obsoleta_ao_mudar() {
    let mut a = app();
    a.run_thickness();
    assert!(a.print.thick.is_none(), "sem sólido não há análise");
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    a.solid_version += 1;
    a.print.thick_limit = 50.0; // tudo é "fino": garante marcas para desenhar
    a.run_thickness();
    let (v, r) = a.print.thick.as_ref().unwrap();
    assert_eq!(*v, a.solid_version);
    assert!(r.samples > 50 && !r.thin.is_empty());
    let min = r.min.unwrap();
    assert!(min > 0.3 && min <= 2.1, "parede/poste de ~1,6–2 mm: {min}");
    // desenha com as marcas e com a aba Imprimir
    let ctx = egui::Context::default();
    a.tab = Tab::Print;
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
            ..Default::default()
        },
        |ui| a.draw_ui(ui),
    );
    assert!(!out.shapes.is_empty());
    out.textures_delta.clear();
    // mudar o sólido invalida a marcação
    a.solid_version += 1;
    assert_ne!(a.print.thick.as_ref().unwrap().0, a.solid_version);
}

#[test]
fn material_vai_para_o_projeto_salvo_e_projetos_antigos_abrem() {
    let mut a = app();
    a.material.pattern = render::Pattern::Brushed;
    a.material.color = [10, 20, 30];
    let json = serde_json::to_string(&a.project()).unwrap();
    let mut b = app();
    b.restore_project(serde_json::from_str(&json).unwrap());
    assert_eq!(b.material, a.material);
    // projeto sem o campo continua abrindo com a aparência padrão
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("material");
    let mut c = app();
    c.restore_project(serde_json::from_value(v).unwrap());
    assert_eq!(c.material, render::Material::default());
}

#[test]
fn acabamentos_gravam_em_relevo_ventilam_e_desfazem() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, false);
    a.solid = solid::build(&a.sk, BuildOpts::default());
    let vol = |a: &App| solid::build(&a.sk, BuildOpts::default()).unwrap().volume();
    let base = vol(&a);
    let (lo, hi) = a.solid.as_ref().unwrap().bounds();
    let ray = Ray {
        origin: Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, hi.z + 50.0),
        dir: -Vec3::Z,
    };
    let (p, n) = ray.solid(a.solid.as_ref().unwrap()).unwrap();
    let v = picking::face_view(n);
    let (at, depth, sign) = (
        view_point(v, p),
        p[v.depth_axis()],
        n[v.depth_axis()].signum(),
    );

    // gravado: remove material
    a.finish.text = "OK".into();
    a.place_finish_3d(v, at, depth, sign);
    let gravado = vol(&a);
    assert!(gravado < base - 0.5, "{base} -> {gravado}");
    let group = a.sk.view(v).last().unwrap().group;
    assert!(group != 0);
    assert!(a.sk.view(v).iter().filter(|s| s.group == group).count() > 3);

    // relevo: acrescenta material
    a.do_undo();
    assert!((vol(&a) - base).abs() < 1e-3);
    a.finish.emboss = true;
    a.place_finish_3d(v, at, depth, sign);
    assert!(vol(&a) > base + 0.5);

    // ventilação atravessa a parede
    a.do_undo();
    a.finish.set_kind(finish::FinishKind::Slots);
    a.finish.depth = 8.0;
    a.place_finish_3d(v, at, depth, sign);
    assert!(vol(&a) < base - 5.0);
    a.do_undo();
    assert!((vol(&a) - base).abs() < 1e-3);
}

#[test]
fn interface_renderiza_com_foco_e_ordem_trocada() {
    let mut a = app();
    let ctx = egui::Context::default();
    let draw = |a: &mut App| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            },
            |ui| a.draw_ui(ui),
        );
        assert!(!out.shapes.is_empty());
        out.textures_delta.clear();
    };
    a.layout.swap(Pane::Iso, Pane::Flat(ViewKind::Front));
    draw(&mut a);
    for pane in layout::PANES {
        a.layout.focus = Some(pane);
        draw(&mut a);
    }
    a.layout.focus = None;
    draw(&mut a);
    a.layout.dock(
        Pane::Iso,
        Pane::Flat(ViewKind::Front),
        layout::DockZone::Left,
    );
    draw(&mut a);
    a.layout.hide(Pane::Flat(ViewKind::Right));
    draw(&mut a);
    a.layout.preset_main_3d();
    draw(&mut a);
    a.layout.reset();
    draw(&mut a);
    // Painel e contorno de pré-visualização do corte 3D.
    a.generate_enclosure(enclosure::Part::Base, false);
    a.set_tool(Tool::Cut3d);
    a.cut_hover = Some((Vec3::new(20.0, 10.0, 30.0), Vec3::Z));
    draw(&mut a);
    a.set_tool(Tool::Finish);
    a.cut_hover = Some((Vec3::new(20.0, 10.0, 30.0), Vec3::Z));
    draw(&mut a);
}

#[test]
fn mouse_move_molde_mesmo_com_cavidade_por_cima_no_2d() {
    let mut a = app();
    a.generate_enclosure(enclosure::Part::Base, false);
    a.tab = Tab::Molds;
    a.tool = Tool::Select;
    a.views[1] = View2D {
        pan: Vec2::new(20.0, -12.5),
        zoom: 5.0,
    };
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(400.0, 300.0));
    let p = to_screen(rect, a.views[1], Vec2::new(20.0, -12.0));
    let ctx = egui::Context::default();
    let mut frame = |events| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 400.0))),
                events,
                ..Default::default()
            },
            |ui| a.view2d(ui, ViewKind::Top, rect),
        );
        out.textures_delta.clear();
    };
    frame(vec![]);
    frame(vec![
        egui::Event::PointerMoved(p),
        egui::Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    frame(vec![egui::Event::PointerMoved(p + egui::vec2(20.0, 0.0))]);
    frame(vec![egui::Event::PointerMoved(p + egui::vec2(45.0, 0.0))]);
    frame(vec![egui::Event::PointerButton {
        pos: p + egui::vec2(45.0, 0.0),
        button: PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(a.molds[0].pos.x > 0.0);
    a.do_undo();
    assert_eq!(a.molds[0].pos, Vec3::ZERO);
}
