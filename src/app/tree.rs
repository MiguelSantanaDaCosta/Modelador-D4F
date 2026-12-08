//! Árvore de recursos (estilo SolidWorks): componentes, caixa e tampa com seus
//! esboços por vista, e linhas de construção. Clicar seleciona o item.

use super::*;
use crate::sketch::Shape;

/// Texto curto de uma forma para a árvore.
pub(crate) fn describe(s: &Shape) -> String {
    if !s.name.is_empty() {
        return s.name.clone();
    }
    let what = match &s.geom {
        Geometry::Rect { min, max, .. } => {
            let d = (*max - *min).abs();
            format!("Retângulo {:.1}×{:.1}", d.x, d.y)
        }
        Geometry::Circle { radius, .. } => format!("Círculo Ø{:.1}", radius * 2.0),
        Geometry::Slot { length, width, .. } => format!("Ranhura {length:.1}×{width:.1}"),
        Geometry::Poly { pts, .. } => format!("Polígono ({} pontos)", pts.len()),
    };
    format!("{what} · {}", s.op.short())
}

/// Rótulo de uma linha da árvore: recursos de várias formas mostram a contagem.
pub(crate) fn row_label(shapes: &[Shape], i: usize, n: usize) -> String {
    let s = &shapes[i];
    match (n > 1, s.name.is_empty()) {
        (true, false) => format!("{} · {n} formas", s.name),
        (true, true) => format!("Recurso {} · {n} formas", s.group),
        _ => describe(s),
    }
}

/// Linhas visíveis de uma vista: só formas do usuário (as geradas ficam num
/// item recolhido), com um item por recurso agrupado. Devolve (índice da forma
/// que representa a linha, formas na linha).
pub(crate) fn rows(shapes: &[Shape]) -> Vec<(usize, usize)> {
    let mut seen: Vec<u32> = vec![];
    let mut out = vec![];
    for (i, s) in shapes.iter().enumerate().filter(|(_, s)| !s.auto) {
        if s.group == 0 {
            out.push((i, 1));
        } else if !seen.contains(&s.group) {
            seen.push(s.group);
            out.push((
                i,
                shapes
                    .iter()
                    .filter(|x| !x.auto && x.group == s.group)
                    .count(),
            ));
        }
    }
    out
}

/// (formas do usuário, formas geradas) de um conjunto de esboços.
pub(crate) fn counts(sk: &crate::sketch::Sketches) -> (usize, usize) {
    let all = sk.views.iter().flatten();
    let auto = all.clone().filter(|s| s.auto).count();
    (all.count() - auto, auto)
}

impl App {
    fn select_shape_from_tree(&mut self, view: ViewKind, i: usize) {
        self.selected = Some((view, i));
        self.sel_mold = None;
        self.sel_guide = None;
        self.set_tool(Tool::Select);
    }

    pub(crate) fn feature_tree(&mut self, ui: &mut egui::Ui) {
        let height = (ui.available_height() * 0.32).clamp(130.0, 300.0);
        egui::ScrollArea::vertical()
            .id_salt("arvore")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                self.tree_components(ui);
                self.tree_objects(ui);
                for part in [enclosure::Part::Base, enclosure::Part::Lid] {
                    self.tree_part(ui, part);
                }
                self.tree_guides(ui);
            });
    }

    fn tree_components(&mut self, ui: &mut egui::Ui) {
        let title = format!("Componentes ({})", self.molds.len());
        egui::CollapsingHeader::new(egui::RichText::new(title).strong())
            .id_salt("tree_molds")
            .default_open(true)
            .show(ui, |ui| {
                if self.molds.is_empty() {
                    ui.small("Nenhum componente. Use a aba Componentes.");
                } else {
                    ui.small("Colunas: visível · na caixa (a caixa é moldada em volta dos marcados)");
                }
                let mut pick = None;
                for (i, m) in self.molds.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut m.visible, "")
                            .on_hover_text("Mostrar ou ocultar");
                        ui.checkbox(&mut m.in_box, "")
                            .on_hover_text("Na caixa: a caixa e a tampa são geradas em volta dos componentes marcados");
                        if ui
                            .selectable_label(self.sel_mold == Some(i), &m.comp.name)
                            .clicked()
                        {
                            pick = Some(i);
                        }
                    });
                }
                if let Some(i) = pick {
                    // clicar de novo no selecionado tira a seleção
                    if self.sel_mold == Some(i) {
                        self.sel_mold = None;
                        return;
                    }
                    self.sel_mold = Some(i);
                    self.selected = None;
                    self.sel_guide = None;
                    self.tab = Tab::Molds;
                }
            });
    }

    fn tree_part(&mut self, ui: &mut egui::Ui, part: enclosure::Part) {
        let active = self.enc_part == part;
        let name = if part == enclosure::Part::Base {
            "Caixa"
        } else {
            "Tampa"
        };
        let (mine, auto) = counts(if active { &self.sk } else { &self.other_sk });
        let title = if active {
            format!("{name} (peça ativa)")
        } else {
            name.to_string()
        };
        let text = if active {
            egui::RichText::new(title)
                .strong()
                .color(super::icons::ACCENT)
        } else {
            egui::RichText::new(title)
        };
        egui::CollapsingHeader::new(text)
            .id_salt(("tree_part", part as u8))
            .default_open(active)
            .show(ui, |ui| {
                if !active {
                    ui.label(format!("{mine} suas · {auto} geradas"));
                    if ui
                        .button("Ativar esta peça")
                        .on_hover_text("Recortes manuais e exportação passam a usar esta peça")
                        .clicked()
                    {
                        self.set_active_part(part);
                    }
                    return;
                }
                let mut any = false;
                for view in ViewKind::ALL {
                    any |= self.tree_sketch(ui, view);
                }
                if !any {
                    ui.weak("Nada seu aqui ainda. Desenhe, use o painel Formas ou aplique um recurso.");
                }
                if auto > 0 {
                    egui::CollapsingHeader::new(format!("Gerado automaticamente ({auto})"))
                        .id_salt(("tree_auto", part as u8))
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.weak(
                                "Cavidade, postes, suportes e recortes. Mude na aba Caixa; gerar de novo substitui.",
                            );
                        });
                }
            });
    }

    /// Lista os esboços do usuário de uma vista; devolve se havia algum.
    fn tree_sketch(&mut self, ui: &mut egui::Ui, view: ViewKind) -> bool {
        let list = rows(self.sk.view(view));
        if list.is_empty() {
            return false;
        }
        egui::CollapsingHeader::new(format!("Esboço {} ({})", view.name(), list.len()))
            .id_salt(("tree_sketch", view.index()))
            .default_open(true)
            .show(ui, |ui| {
                let mut pick = None;
                for (i, n) in &list {
                    let shapes = self.sk.view(view);
                    let label = row_label(shapes, *i, *n);
                    let s = &shapes[*i];
                    let on = self.selected.is_some_and(|(v, j)| {
                        v == view && (j == *i || (s.group != 0 && shapes[j].group == s.group))
                    });
                    if ui.selectable_label(on, label).clicked() {
                        pick = Some(*i);
                    }
                }
                if let Some(i) = pick {
                    let on = self.selected.is_some_and(|(v, j)| {
                        v == view
                            && (j == i
                                || (self.sk.view(view)[i].group != 0
                                    && self.sk.view(view)[j].group == self.sk.view(view)[i].group))
                    });
                    if on {
                        self.selected = None;
                        return;
                    }
                    self.select_shape_from_tree(view, i);
                }
            });
        true
    }

    fn tree_guides(&mut self, ui: &mut egui::Ui) {
        let total: usize = ViewKind::ALL
            .iter()
            .map(|v| self.guides.view(*v).len())
            .sum();
        if total == 0 {
            return;
        }
        egui::CollapsingHeader::new(format!("Linhas de construção ({total})"))
            .id_salt("tree_guides")
            .default_open(false)
            .show(ui, |ui| {
                let mut pick = None;
                for view in ViewKind::ALL {
                    for (i, (a, b)) in self.guides.view(view).iter().enumerate() {
                        let label = format!("{} · {:.1} mm", view.name(), a.distance(*b));
                        if ui
                            .selectable_label(self.sel_guide == Some((view, i)), label)
                            .clicked()
                        {
                            pick = Some((view, i));
                        }
                    }
                }
                if let Some(g) = pick {
                    if self.sel_guide == Some(g) {
                        self.sel_guide = None;
                        return;
                    }
                    self.sel_guide = Some(g);
                    self.selected = None;
                    self.sel_mold = None;
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(group: u32, op: Op) -> Shape {
        let mut s = Shape::new(
            Geometry::Rect {
                min: Vec2::ZERO,
                max: Vec2::new(20.0, 10.0),
                corner: Corner::default(),
            },
            op,
        );
        s.group = group;
        s
    }

    #[test]
    fn descricao_usa_termos_de_cad_e_a_operacao() {
        assert_eq!(describe(&rect(0, Op::Add)), "Retângulo 20.0×10.0 · Base");
        let mut nomeada = rect(0, Op::Cut);
        nomeada.name = "Texto \"OLA\"".into();
        assert_eq!(describe(&nomeada), "Texto \"OLA\"");
        let c = Shape::new(
            Geometry::Circle {
                center: Vec2::ZERO,
                radius: 3.0,
            },
            Op::Cut,
        );
        assert_eq!(describe(&c), "Círculo Ø6.0 · Corte");
    }

    #[test]
    fn selecionar_na_arvore_marca_a_forma_e_limpa_os_outros() {
        let mut a = App::new();
        a.fz.rx = None;
        a.add_shape(ViewKind::Front, rect(0, Op::Add));
        a.add_shape(ViewKind::Top, rect(0, Op::Cut));
        a.sel_mold = Some(0);
        a.sel_guide = Some((ViewKind::Top, 0));
        a.select_shape_from_tree(ViewKind::Front, 0);
        assert_eq!(a.selected, Some((ViewKind::Front, 0)));
        assert!(a.sel_mold.is_none() && a.sel_guide.is_none());
        assert_eq!(a.tool, Tool::Select);
    }

    #[test]
    fn arvore_e_propriedades_desenham_com_selecao_em_todas_as_abas() {
        let mut a = App::new();
        a.fz.rx = None;
        a.molds.push(PlacedMold::new(mold::custom_component(
            "Placa teste",
            Vec3::new(40.0, 12.0, 25.0),
        )));
        a.generate_enclosure(enclosure::Part::Base, false);
        a.add_guide(ViewKind::Top, Vec2::ZERO, Vec2::new(10.0, 5.0));
        a.select_shape_from_tree(ViewKind::Top, 0);
        let ctx = egui::Context::default();
        for t in RibbonTab::ALL {
            a.select_ribbon_tab(t);
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1300.0, 800.0))),
                    ..Default::default()
                },
                |ui| a.draw_ui(ui),
            );
            assert!(!out.shapes.is_empty(), "{t:?}");
            out.textures_delta.clear();
        }
    }

    #[test]
    fn formas_geradas_ficam_fora_da_lista_e_recursos_usam_o_nome() {
        let mut gerada = rect(0, Op::Add);
        gerada.auto = true;
        let mut t1 = rect(4, Op::Cut);
        t1.name = "Texto \"ECHOES\"".into();
        let mut t2 = t1.clone();
        t2.auto = false;
        let mut sem_nome = rect(5, Op::Join);
        sem_nome.name.clear();
        let outro = rect(5, Op::Cut);
        let shapes = vec![gerada, t1, t2, sem_nome, outro, rect(0, Op::Add)];
        let linhas = rows(&shapes);
        // gerada some; texto (2 formas) vira 1 linha; grupo 5 (2 formas); solta
        assert_eq!(linhas, vec![(1, 2), (3, 2), (5, 1)]);
        assert_eq!(row_label(&shapes, 1, 2), "Texto \"ECHOES\" · 2 formas");
        assert_eq!(row_label(&shapes, 3, 2), "Recurso 5 · 2 formas");
        let mut sk = crate::sketch::Sketches::default();
        sk.view_mut(ViewKind::Top).extend(shapes);
        assert_eq!(counts(&sk), (5, 1));
    }

    #[test]
    fn recursos_agrupados_viram_uma_linha() {
        let shapes = vec![
            rect(0, Op::Add),
            rect(7, Op::Join),
            rect(7, Op::Cut),
            rect(0, Op::Cut),
            rect(9, Op::Cut),
        ];
        assert_eq!(rows(&shapes), vec![(0, 1), (1, 2), (3, 1), (4, 1)]);
    }
}
