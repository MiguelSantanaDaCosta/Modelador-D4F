use crate::app::*;
use crate::egui;
use crate::enclosure::*;
use crate::ports::{self, PortKind};
use crate::sketch::ViewKind;
use eframe::egui::{Align2, Color32, FontId, Sense, Stroke, StrokeKind};
use glam::Vec2;

impl App {
    /// Paleta de saídas prontas (USB, HDMI, RJ45...), arrastável para as vistas.
    pub(crate) fn port_palette(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for kind in PortKind::PALETTE {
                let resp = port_icon(ui, kind);
                resp.dnd_set_drag_payload(DragPayload::Port(kind));
                if resp.clicked() {
                    let (w, h) = kind.nominal_size();
                    self.status = format!(
                        "Arraste {} para uma vista ou parede (nominal {:.1} × {:.1} mm).",
                        kind.label(),
                        w,
                        h
                    );
                }
                let (w, h) = kind.nominal_size();
                resp.on_hover_text(format!(
                    "{} — {:.1} × {:.1} mm nominais",
                    kind.label(),
                    w,
                    h
                ));
            }
        });
    }
}

/// Ícone da paleta: desenha o perfil em escala nominal e devolve a resposta
/// para o arrasto.
fn port_icon(ui: &mut egui::Ui, kind: PortKind) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(64.0, 48.0), Sense::click_and_drag());
    let painter = ui.painter();
    let bg = if resp.hovered() {
        Color32::from_gray(60)
    } else {
        Color32::from_gray(42)
    };
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, Color32::from_gray(88)),
        StrokeKind::Inside,
    );
    let icon = egui::Rect::from_min_max(
        rect.min + egui::vec2(5.0, 5.0),
        rect.max - egui::vec2(5.0, 14.0),
    );
    let (w, h) = kind.nominal_size();
    let s = (icon.width() / w).min(icon.height() / h);
    let geom = ports::profile(kind, Vec2::ZERO, w * s, h * s);
    let pts: Vec<egui::Pos2> = Shape::new(geom, Op::Cut)
        .outline()
        .iter()
        .map(|p| egui::pos2(icon.center().x + p.x, icon.center().y - p.y))
        .collect();
    if pts.len() >= 3 {
        painter.add(egui::Shape::closed_line(
            pts,
            Stroke::new(1.5, Color32::from_rgb(120, 190, 255)),
        ));
    }
    painter.text(
        egui::pos2(rect.center().x, rect.bottom() - 3.0),
        Align2::CENTER_BOTTOM,
        kind.short_label(),
        FontId::proportional(crate::app::tema::TEXTO_MIN_PX),
        Color32::from_gray(215),
    );
    resp
}

impl App {
    /// Troca o desenho ativo entre caixa e tampa (cada peça tem suas formas).
    pub(crate) fn set_active_part(&mut self, part: Part) {
        if part == self.enc_part {
            return;
        }
        self.push_undo_named("Trocar a peça ativa");
        std::mem::swap(&mut self.sk, &mut self.other_sk);
        self.enc_part = part;
        self.print.flip = part == Part::Lid;
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
        self.drag = None;
        self.drag3d = None;
        self.enc_key = if self.sk.views.iter().flatten().any(|s| s.auto) {
            self.enc_state_key()
        } else {
            0
        };
        self.dirty = true;
        self.view3d.assembly_key = 0;
        self.status = format!(
            "Peça ativa: {}. Recortes manuais e exportação vão para este desenho.",
            if part == Part::Base { "caixa" } else { "tampa" }
        );
    }

    /// Marca só o componente `i` como "na caixa" e regera a caixa e a tampa.
    pub(crate) fn box_around_only(&mut self, i: usize) {
        if i >= self.molds.len() {
            return;
        }
        self.push_undo_named("Caixa em volta dos componentes");
        for (j, m) in self.molds.iter_mut().enumerate() {
            m.in_box = j == i;
        }
        self.regenerate_after_box_change(format!(
            "Caixa moldada só em volta de {}.",
            self.molds[i].comp.name
        ));
    }

    /// Marca todos os componentes como "na caixa" e regera.
    pub(crate) fn box_around_all(&mut self) {
        self.push_undo_named("Caixa em volta dos componentes");
        for m in &mut self.molds {
            m.in_box = true;
        }
        self.regenerate_after_box_change("Caixa moldada em volta de todos os componentes.".into());
    }

    fn regenerate_after_box_change(&mut self, msg: String) {
        // se já há caixa gerada, acompanha a mudança agora (a atualização
        // automática também faria, mas o botão deve responder sempre)
        if self.sk.views.iter().flatten().any(|s| s.auto)
            || self.other_sk.views.iter().flatten().any(|s| s.auto)
        {
            self.mark_on_box_with_undo(false);
        }
        self.status = msg;
    }

    /// Acrescenta um parafuso livre da tampa na posição (x, z) do mundo.
    pub(crate) fn add_lid_screw(&mut self, x: f32, z: f32) {
        if layout(&self.molds, &self.enc).is_err() {
            self.status = "Adicione componentes antes de posicionar parafusos da tampa.".into();
            return;
        }
        let p = self.snap_pt(Vec2::new(x, z));
        self.push_undo_named("Parafuso da tampa");
        self.enc.lid_screws.push([p.x, p.y]);
        self.status = format!(
            "Parafuso livre em X {:.1}, Z {:.1}. A caixa e a tampa são regeradas se a atualização automática estiver ligada.",
            p.x, p.y
        );
    }

    /// Gera caixa e tampa de uma vez com os itens marcados nos componentes
    /// (portas, telas e parafusos), mantendo a peça ativa.
    pub(crate) fn mark_on_box(&mut self) {
        self.mark_on_box_with_undo(true);
    }

    /// Como `mark_on_box`, mas permite não registrar um novo ponto de desfazer
    /// (quando o chamador já registrou o seu).
    pub(crate) fn mark_on_box_with_undo(&mut self, record_undo: bool) {
        let active = self.enc_part;
        let other = if active == Part::Base {
            Part::Lid
        } else {
            Part::Base
        };
        self.generate_enclosure(other, record_undo);
        self.generate_enclosure(active, false);
        self.focus_content();
        self.status = "Itens marcados aplicados à caixa e à tampa.".into();
    }

    pub(crate) fn generate_enclosure(&mut self, part: Part, record_undo: bool) {
        match generate(&self.molds, &self.enc, part, self.next_group) {
            Err(e) => self.status = e,
            Ok(g) => {
                if record_undo {
                    self.push_undo_named("Gerar caixa ou tampa");
                }
                if part != self.enc_part {
                    std::mem::swap(&mut self.sk, &mut self.other_sk);
                }
                for v in &mut self.sk.views {
                    v.retain(|s| !s.auto);
                }
                self.next_group = g.next_group;
                let notes = g.notes.join(" ");
                for (v, s) in g.shapes {
                    self.sk.view_mut(v).push(s);
                }
                self.selected = None;
                self.sel_guide = None;
                self.enc_part = part;
                self.print.flip = part == Part::Lid;
                self.enc_key = self.enc_state_key();
                self.dirty = true;
                self.view3d.assembly_key = 0;
                if let Ok(l) = layout(&self.molds, &self.enc) {
                    let d = l.out_max - l.out_min;
                    let h = if part == Part::Lid {
                        self.enc.lid + self.enc.lip_h
                    } else {
                        d.y
                    };
                    self.status = format!(
                        "{} gerada: {:.1} × {:.1} × {:.1} mm{}",
                        if part == Part::Base { "Caixa" } else { "Tampa" },
                        d.x,
                        d.z,
                        h,
                        if part == Part::Lid {
                            " (vira 180° ao exportar)"
                        } else {
                            ""
                        }
                    );
                    if !notes.is_empty() {
                        self.status.push_str(&format!("  ATENÇÃO: {notes}"));
                    }
                }
            }
        }
    }

    pub(crate) fn clear_generated(&mut self) {
        self.push_undo_named("Remover caixa gerada");
        for v in &mut self.sk.views {
            v.retain(|s| !s.auto);
        }
        self.enc_key = 0;
        self.selected = None;
        self.sel_guide = None;
        self.dirty = true;
        self.view3d.assembly = false;
    }

    pub(crate) fn place_feature_at(&mut self, kind: ViewKind, at: Vec2) {
        let fp = FeatureParams {
            screw_d: self.enc.screw_d,
            mode: self.enc.screw_mode,
            post_wall: self.enc.post_wall,
            post_h: self.feat_post_h,
            pilot_depth: self.enc.pilot_depth,
            base_y: self.feat_base_y,
            near: self.near_face_span(kind).1,
        };
        self.next_group += 1;
        match place_feature(kind, at, self.feature, &fp, self.next_group) {
            Ok(shapes) => {
                self.push_undo_named("Colocar recurso");
                for s in shapes {
                    self.sk.view_mut(kind).push(s);
                }
                self.selected = Some((kind, self.sk.view(kind).len() - 1));
                self.sel_guide = None;
                self.dirty = true;
                self.status = format!(
                    "{} colocado em ({:.1}, {:.1})",
                    self.feature.label(),
                    at.x,
                    at.y
                );
            }
            Err(e) => self.status = e,
        }
    }

    pub(crate) fn tab_enclosure(&mut self, ui: &mut egui::Ui) {
        fn dv(ui: &mut egui::Ui, v: &mut f32, label: &str, lo: f32, hi: f32) -> bool {
            ui.add(
                egui::DragValue::new(v)
                    .speed(0.1)
                    .range(lo..=hi)
                    .prefix(label)
                    .suffix(" mm"),
            )
            .changed()
        }
        ui.small("A peça ativa (Caixa ou Tampa) recebe os recortes manuais e a exportação; troque na barra ou na árvore.");
        ui.label("Caixa ao redor dos componentes (aba Moldes / Fritzing)");
        match layout(&self.molds, &self.enc) {
            Ok(l) => {
                let d = l.out_max - l.out_min;
                let cv = l.cav_max - l.cav_min;
                ui.small(format!(
                    "Externa: {:.1} × {:.1} × {:.1} mm   Interna: {:.1} × {:.1} × {:.1} mm",
                    d.x, d.z, d.y, cv.x, cv.z, cv.y
                ));
            }
            Err(_) => {
                ui.small("Nenhum componente ainda.");
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Gerar caixa").clicked() {
                self.generate_enclosure(Part::Base, true);
                self.focus_content();
            }
            if ui.button("Gerar tampa").clicked() {
                self.generate_enclosure(Part::Lid, true);
                self.focus_content();
            }
            if ui
                .button("Remover caixa gerada")
                .on_hover_text("Remove a caixa e a tampa geradas; o que foi desenhado à mão fica (Ctrl+Z desfaz)")
                .clicked()
            {
                self.clear_generated();
            }
        });
        ui.checkbox(
            &mut self.enc_auto,
            "Atualizar sozinha ao mover componentes ou mudar medidas",
        );
        ui.checkbox(&mut self.view3d.assembly, "Ver caixa e tampa montadas");
        if self.view3d.assembly {
            ui.add(
                egui::Slider::new(&mut self.view3d.explosion, 0.0..=80.0)
                    .text("Separação da tampa (mm)"),
            );
        }
        ui.small("Caixa e tampa têm desenhos separados. Exportação: peça ativa. Regenerar substitui as formas automáticas.");
        ui.separator();

        egui::CollapsingHeader::new("Paredes e folgas")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    dv(ui, &mut self.enc.wall, "Parede ", 0.8, 10.0);
                    dv(ui, &mut self.enc.floor, "Piso ", 0.8, 10.0);
                });
                ui.horizontal_wrapped(|ui| {
                    dv(ui, &mut self.enc.lid, "Tampa ", 0.8, 10.0);
                    dv(ui, &mut self.enc.corner_r, "Raio canto ", 0.0, 30.0);
                });
                ui.horizontal_wrapped(|ui| {
                    dv(ui, &mut self.enc.gap, "Folga lateral ", 0.0, 20.0);
                    dv(ui, &mut self.enc.gap_top, "Folga topo ", 0.0, 30.0);
                });
                dv(
                    ui,
                    &mut self.enc.standoff_h,
                    "Altura dos suportes ",
                    0.0,
                    30.0,
                );
                ui.small(format!(
                    "Parede mínima do perfil: {:.2} mm",
                    self.profile.min_wall
                ));
                if self.enc.wall < self.profile.min_wall {
                    ui.colored_label(
                        Color32::from_rgb(255, 170, 60),
                        "Parede abaixo da mínima recomendada para o bico/material",
                    );
                }
            });
        egui::CollapsingHeader::new("Borda da tampa").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                dv(ui, &mut self.enc.lip_h, "Altura ", 0.5, 20.0);
                dv(ui, &mut self.enc.lip_w, "Espessura ", 0.4, 5.0);
            });
            dv(ui, &mut self.enc.fit, "Folga de encaixe ", 0.0, 1.0);
        });
        egui::CollapsingHeader::new("Parafusos")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (n, d) in [("M2", 2.0), ("M2.5", 2.5), ("M3", 3.0), ("M4", 4.0)] {
                        if ui
                            .selectable_label((self.enc.screw_d - d).abs() < 1e-3, n)
                            .clicked()
                        {
                            self.enc.screw_d = d;
                        }
                    }
                    dv(ui, &mut self.enc.screw_d, "Ø ", 1.0, 10.0);
                });
                egui::ComboBox::from_id_salt("screwmode")
                    .selected_text(self.enc.screw_mode.label())
                    .show_ui(ui, |ui| {
                        for m in [ScrewMode::SelfTap, ScrewMode::Clearance, ScrewMode::Insert] {
                            ui.selectable_value(&mut self.enc.screw_mode, m, m.label());
                        }
                    });
                ui.small(format!(
                    "Furo piloto: Ø {:.1} mm   passante: Ø {:.1} mm",
                    hole_diameter(self.enc.screw_mode, self.enc.screw_d),
                    hole_diameter(ScrewMode::Clearance, self.enc.screw_d)
                ));
                ui.horizontal_wrapped(|ui| {
                    dv(ui, &mut self.enc.post_wall, "Parede do poste ", 0.8, 6.0);
                    dv(ui, &mut self.enc.pilot_depth, "Profund. ", 2.0, 40.0);
                });
                ui.checkbox(
                    &mut self.enc.corner_posts,
                    "Postes de parafuso nos 4 cantos (tampa parafusada)",
                );
                ui.checkbox(
                    &mut self.enc.follow_outline,
                    "Acompanhar o contorno da placa (quando o componente tem um)",
                );
                ui.label(format!(
                    "Parafusos livres da tampa ({})",
                    self.enc.lid_screws.len()
                ));
                ui.small("Use a ferramenta Livre (aba Caixa) e clique na vista Superior. Os valores abaixo podem ser editados.");
                let mut remove = None;
                for (i, s) in self.enc.lid_screws.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::DragValue::new(&mut s[0]).speed(0.1).prefix("X "));
                        ui.add(egui::DragValue::new(&mut s[1]).speed(0.1).prefix("Z "));
                        if ui.small_button("Remover").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    self.enc.lid_screws.remove(i);
                }
                ui.checkbox(
                    &mut self.enc.standoffs,
                    "Suportes sob a placa (nos furos de fixação, ou nervuras)",
                );
            });
        egui::CollapsingHeader::new("Dobradiça")
            .default_open(false)
            .show(ui, |ui| {
                ui.checkbox(
                    &mut self.enc.hinge.on,
                    "Dobradiça de pino na parede de trás",
                );
                if self.enc.hinge.on {
                    ui.horizontal_wrapped(|ui| {
                        dv(ui, &mut self.enc.hinge.pin_d, "Pino Ø ", 2.0, 6.0);
                        dv(ui, &mut self.enc.hinge.gap, "Folga ", 0.2, 1.0);
                    });
                    dv(ui, &mut self.enc.hinge.width, "Largura máx. ", 20.0, 120.0);
                    let ok = layout(&self.molds, &self.enc)
                        .ok()
                        .and_then(|l| hinge_geometry(&l, &self.enc))
                        .is_some();
                    if !ok {
                        ui.colored_label(
                            Color32::from_rgb(235, 110, 90),
                            "Caixa estreita demais para a dobradiça (ou sem componentes).",
                        );
                    }
                }
                ui.small("Dois apoios na caixa e um nó com pino na tampa, atrás da parede traseira. A tampa gira até 90° sem bater. Monte flexionando levemente os apoios. Postes de parafuso muito perto da parede de trás deixam de ser gerados; use a frente para parafusar.");
            });
        egui::CollapsingHeader::new("Reforços de canto")
            .default_open(false)
            .show(ui, |ui| {
                ui.checkbox(
                    &mut self.enc.braces.on,
                    "Cotovelos triangulares nos 4 cantos internos",
                );
                if self.enc.braces.on {
                    ui.horizontal_wrapped(|ui| {
                        dv(ui, &mut self.enc.braces.size, "Cateto ", 3.0, 40.0);
                        dv(ui, &mut self.enc.braces.height, "Altura ", 2.0, 60.0);
                    });
                }
                ui.small("Reforçam as paredes. O tamanho é reduzido sozinho para não tocar nos componentes e a altura para não bater na borda da tampa.");
            });
        egui::CollapsingHeader::new("Orelhas de fixação")
            .default_open(false)
            .show(ui, |ui| {
                egui::ComboBox::from_id_salt("ears_layout")
                    .selected_text(self.enc.ears.layout.label())
                    .show_ui(ui, |ui| {
                        for l in EarLayout::ALL {
                            ui.selectable_value(&mut self.enc.ears.layout, l, l.label());
                        }
                    });
                if self.enc.ears.layout != EarLayout::None {
                    ui.horizontal_wrapped(|ui| {
                        dv(ui, &mut self.enc.ears.len, "Saída ", 4.0, 40.0);
                        dv(ui, &mut self.enc.ears.width, "Largura ", 6.0, 40.0);
                    });
                    ui.horizontal_wrapped(|ui| {
                        dv(ui, &mut self.enc.ears.thick, "Espessura ", 1.5, 10.0);
                        dv(ui, &mut self.enc.ears.hole, "Furo Ø ", 2.0, 10.0);
                    });
                }
                ui.small("Abas com furo na base da caixa, para parafusá-la numa parede ou superfície. A aba sai pelos lados menores e a largura total da peça aumenta.");
            });
        egui::CollapsingHeader::new("Recortes de conectores").show(ui, |ui| {
            ui.checkbox(
                &mut self.enc.cutouts,
                "Abrir paredes para conectores e portas (USB, jack...)",
            );
            dv(ui, &mut self.enc.cutout_margin, "Margem ", 0.0, 3.0);
        });
        egui::CollapsingHeader::new("Saídas e janelas prontas (arraste)")
            .default_open(true)
            .show(ui, |ui| {
                ui.small("Arraste um ícone para uma vista 2D ou para uma parede no 3D. O recorte cego entra na peça ativa; estas medidas são nominais.");
                self.port_palette(ui);
            });
        egui::CollapsingHeader::new("Encaixes (sem parafuso)").show(ui, |ui| {
            egui::ComboBox::from_id_salt("snap")
                .selected_text(match self.enc.snap {
                    SnapKind::None => "Nenhum",
                    SnapKind::Bump => "Ressalto (pressão)",
                    SnapKind::Hook => "Gancho flexível",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.enc.snap, SnapKind::None, "Nenhum");
                    ui.selectable_value(&mut self.enc.snap, SnapKind::Bump, "Ressalto (pressão)");
                    ui.selectable_value(&mut self.enc.snap, SnapKind::Hook, "Gancho flexível");
                });
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::DragValue::new(&mut self.enc.snap_per_side).range(1..=4).prefix("Por lado "));
                dv(ui, &mut self.enc.snap_w, "Largura ", 2.0, 40.0);
            });
            dv(ui, &mut self.enc.snap_prot, "Saliência ", 0.2, 2.0);
            ui.small("Ressalto na borda da tampa + rebaixo na parede. Gancho: língua flexível cortada na borda.");
        });

        ui.separator();
        ui.label("Recursos avulsos (clique numa vista para colocar)");
        egui::ComboBox::from_id_salt("feature")
            .selected_text(self.feature.label())
            .show_ui(ui, |ui| {
                for f in Feature::ALL {
                    ui.selectable_value(&mut self.feature, f, f.label());
                }
            });
        if matches!(
            self.feature,
            Feature::ScrewPost
                | Feature::Support
                | Feature::Hook
                | Feature::FitPin
                | Feature::FitSocket
        ) {
            ui.horizontal_wrapped(|ui| {
                dv(ui, &mut self.feat_post_h, "Altura ", 1.0, 100.0);
                dv(ui, &mut self.feat_base_y, "Base Y ", -50.0, 500.0);
            });
            if ui.small_button("Base = piso da caixa").clicked()
                && let Ok(l) = layout(&self.molds, &self.enc)
            {
                self.feat_base_y = l.cav_min.y;
            }
        }
        if ui
            .selectable_label(
                self.tool == Tool::Feature,
                "Colocar com o mouse (usa o parafuso acima)",
            )
            .clicked()
        {
            self.set_tool(if self.tool == Tool::Feature {
                Tool::Select
            } else {
                Tool::Feature
            });
        }
        let handle = ui.add(
            egui::Label::new("↗ Arraste este recurso para o 2D ou uma face 3D")
                .sense(Sense::drag()),
        );
        handle.dnd_set_drag_payload(DragPayload::Feature(self.feature));
        ui.small("No 3D, o recurso acompanha a face clicada. Selecionar permite mover o grupo; botão direito move a câmera.");
        ui.separator();
        ui.label(&self.status);
    }
}
