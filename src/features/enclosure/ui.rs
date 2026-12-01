use super::*;
use crate::app::*;
use crate::egui;
use crate::sketch::ViewKind;
use eframe::egui::{Color32, Sense};
use glam::Vec2;

impl App {
    pub(crate) fn generate_enclosure(&mut self, part: Part, record_undo: bool) {
        match generate(&self.molds, &self.enc, part, self.next_group) {
            Err(e) => self.status = e,
            Ok(g) => {
                if record_undo {
                    self.push_undo();
                }
                if part != self.enc_part {
                    std::mem::swap(&mut self.sk, &mut self.other_sk);
                }
                for v in &mut self.sk.views {
                    v.retain(|s| !s.auto);
                }
                self.next_group = g.next_group;
                for (v, s) in g.shapes {
                    self.sk.view_mut(v).push(s);
                }
                self.selected = None;
                self.enc_part = part;
                self.flip_print = part == Part::Lid;
                self.enc_key = self.enc_state_key();
                self.dirty = true;
                self.assembly_key = 0;
                if let Ok(l) = layout(&self.molds, &self.enc) {
                    let d = l.out_max - l.out_min;
                    let h = if part == Part::Lid {
                        self.enc.lid + self.enc.lip_h
                    } else {
                        d.y
                    };
                    self.status = format!(
                        "{} gerada: {:.1} × {:.1} × {:.1} mm{}",
                        if part == Part::Base {
                            "Caixa"
                        } else {
                            "Tampa"
                        },
                        d.x,
                        d.z,
                        h,
                        if part == Part::Lid {
                            " (vira 180° ao exportar)"
                        } else {
                            ""
                        }
                    );
                }
            }
        }
    }

    pub(crate) fn clear_generated(&mut self) {
        self.push_undo();
        for v in &mut self.sk.views {
            v.retain(|s| !s.auto);
        }
        self.enc_key = 0;
        self.selected = None;
        self.dirty = true;
        self.assembly = false;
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
                self.push_undo();
                for s in shapes {
                    self.sk.view_mut(kind).push(s);
                }
                self.selected = Some((kind, self.sk.view(kind).len() - 1));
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
            if ui.button("Remover gerado").clicked() {
                self.clear_generated();
            }
        });
        ui.checkbox(
            &mut self.enc_auto,
            "Atualizar sozinha ao mover componentes ou mudar medidas",
        );
        ui.checkbox(&mut self.assembly, "Ver caixa e tampa montadas");
        if self.assembly {
            ui.add(
                egui::Slider::new(&mut self.explosion, 0.0..=80.0).text("Separação da tampa (mm)"),
            );
        }
        ui.small("Caixa e tampa têm desenhos separados. Exportação: peça ativa. Regenerar substitui as formas automáticas.");
        ui.separator();

        egui::CollapsingHeader::new("Paredes e folgas")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.wall, "Parede ", 0.8, 10.0);
                    dv(ui, &mut self.enc.floor, "Piso ", 0.8, 10.0);
                });
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.lid, "Tampa ", 0.8, 10.0);
                    dv(ui, &mut self.enc.corner_r, "Raio canto ", 0.0, 30.0);
                });
                ui.horizontal(|ui| {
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
            ui.horizontal(|ui| {
                dv(ui, &mut self.enc.lip_h, "Altura ", 0.5, 20.0);
                dv(ui, &mut self.enc.lip_w, "Espessura ", 0.4, 5.0);
            });
            dv(ui, &mut self.enc.fit, "Folga de encaixe ", 0.0, 1.0);
        });
        egui::CollapsingHeader::new("Parafusos")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
                    dv(ui, &mut self.enc.post_wall, "Parede do poste ", 0.8, 6.0);
                    dv(ui, &mut self.enc.pilot_depth, "Profund. ", 2.0, 40.0);
                });
                ui.checkbox(
                    &mut self.enc.corner_posts,
                    "Postes de parafuso nos 4 cantos (tampa parafusada)",
                );
                ui.checkbox(
                    &mut self.enc.standoffs,
                    "Suportes sob a placa (nos furos de fixação, ou nervuras)",
                );
            });
        egui::CollapsingHeader::new("Recortes de conectores").show(ui, |ui| {
            ui.checkbox(
                &mut self.enc.cutouts,
                "Abrir paredes para conectores e portas (USB, jack...)",
            );
            dv(ui, &mut self.enc.cutout_margin, "Margem ", 0.0, 3.0);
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
            ui.horizontal(|ui| {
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
            ui.horizontal(|ui| {
                dv(ui, &mut self.feat_post_h, "Altura ", 1.0, 100.0);
                dv(ui, &mut self.feat_base_y, "Base Y ", -50.0, 500.0);
            });
            if ui.small_button("Base = piso da caixa").clicked() {
                if let Ok(l) = layout(&self.molds, &self.enc) {
                    self.feat_base_y = l.cav_min.y;
                }
            }
        }
        if ui
            .selectable_label(
                self.tool == Tool::Feature,
                "Colocar com o mouse (usa o parafuso acima)",
            )
            .clicked()
        {
            self.set_tool(Tool::Feature);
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
