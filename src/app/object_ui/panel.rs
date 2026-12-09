//! Aba Objetos 3D e a árvore de objetos.

use super::*;

impl App {
    /// Linha da árvore de recursos com os objetos importados.
    pub(crate) fn tree_objects(&mut self, ui: &mut egui::Ui) {
        if self.obj.list.is_empty() {
            return;
        }
        let ctrl = ui.input(|i| i.modifiers.command);
        let title = format!("Objetos 3D ({})", self.obj.list.len());
        egui::CollapsingHeader::new(egui::RichText::new(title).strong())
            .id_salt("tree_objects")
            .default_open(true)
            .show(ui, |ui| {
                let mut pick = None;
                for o in self.obj.list.iter_mut() {
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut o.visible, "")
                            .on_hover_text("Mostrar ou ocultar");
                        if ui
                            .selectable_label(self.obj.selected.contains(&o.id), &o.name)
                            .on_hover_text("Clique para selecionar; Ctrl+clique soma à seleção")
                            .clicked()
                        {
                            pick = Some(o.id);
                        }
                    });
                }
                if let Some(id) = pick {
                    self.select_object(id, ctrl);
                    self.tab = Tab::Objects;
                }
            });
    }

    /// Aba de objetos 3D, em seções que abrem e fecham: importar, seleção e
    /// ações rápidas, posição e tamanho, operações e caixa × objetos.
    pub(crate) fn tab_objects(&mut self, ui: &mut egui::Ui) {
        let vazio = self.obj.list.is_empty();
        egui::CollapsingHeader::new(egui::RichText::new("Importar modelo 3D").strong())
            .id_salt("obj_sec_importar")
            .default_open(vazio)
            .show(ui, |ui| {
                if ui
                    .add_enabled(
                        self.dialog.is_none(),
                        egui::Button::new("Escolher arquivo…"),
                    )
                    .on_hover_text("Abre o gerenciador de arquivos")
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.browse(&ctx, DialogTarget::Model3D);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.text_edit_singleline(&mut self.obj.path);
                    if ui
                        .button("Importar")
                        .on_hover_text("Importar o caminho digitado")
                        .clicked()
                    {
                        let p = self.obj.path.clone();
                        self.import_model(&p);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.obj.fc_tol)
                            .speed(0.005)
                            .range(0.005..=5.0)
                            .prefix("Tolerância ")
                            .suffix(" mm"),
                    )
                    .on_hover_text(
                        "Só para arquivos FreeCAD (.FCStd): quanto a malha pode se afastar da superfície. Menor = mais fina e mais triângulos.",
                    );
                });
                ui.small(
                    "STL, OBJ ou FreeCAD (.FCStd, só os objetos visíveis). Também dá para arrastar o arquivo para a janela.",
                );
            });
        if self.obj.list.is_empty() {
            ui.weak("Nenhum objeto importado ainda.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} de {} selecionado(s)",
                self.obj.selected.len(),
                self.obj.list.len()
            ));
            if ui.small_button("Todos").clicked() {
                self.select_all_objects();
            }
            if ui.small_button("Nenhum").clicked() {
                self.obj.selected.clear();
            }
        });
        if self.obj.selected.is_empty() {
            ui.small("Clique no 3D ou na árvore; Ctrl+clique soma ou remove da seleção.");
        } else {
            // ações rápidas logo abaixo da seleção, sem rolar até o fim
            self.object_actions(ui);
        }
        match self.obj.selected.len() {
            0 => {}
            1 => {
                egui::CollapsingHeader::new(egui::RichText::new("Posição e tamanho").strong())
                    .id_salt("obj_sec_posicao")
                    .default_open(true)
                    .show(ui, |ui| self.object_props(ui));
                let n = self
                    .obj
                    .selected
                    .first()
                    .and_then(|id| self.object_index(*id))
                    .map_or(0, |i| self.obj.list[i].ops.len());
                egui::CollapsingHeader::new(
                    egui::RichText::new(format!("Operações ({n})")).strong(),
                )
                .id_salt("obj_sec_operacoes")
                .default_open(n > 0)
                .show(ui, |ui| {
                    if let Some(i) = self
                        .obj
                        .selected
                        .first()
                        .and_then(|id| self.object_index(*id))
                    {
                        self.ops_list(ui, i);
                    }
                });
            }
            _ => {
                egui::CollapsingHeader::new(egui::RichText::new("Conjunto").strong())
                    .id_salt("obj_sec_conjunto")
                    .default_open(true)
                    .show(ui, |ui| self.group_props(ui));
            }
        }
        let sobrepoem = self.obj.combined.overlaps.len();
        let titulo = if sobrepoem == 0 {
            "Caixa e objetos".to_string()
        } else {
            format!("Caixa e objetos ({sobrepoem} sobrepõe)")
        };
        egui::CollapsingHeader::new(egui::RichText::new(titulo).strong())
            .id_salt("obj_sec_caixa")
            .default_open(true)
            .show(ui, |ui| self.box_panel(ui));
    }

    pub(super) fn object_props(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self
            .obj
            .selected
            .first()
            .and_then(|id| self.object_index(*id))
        else {
            return;
        };
        ui.separator();
        ui.text_edit_singleline(&mut self.obj.list[i].name);
        let (lo, hi) = self.obj.list[i]
            .bounds()
            .unwrap_or((Vec3::ZERO, Vec3::ZERO));
        let d = hi - lo;
        ui.small(format!(
            "{:.1} × {:.1} × {:.1} mm (L × P × A)",
            d.x, d.z, d.y
        ));
        let dv = |ui: &mut egui::Ui, v: &mut f32, p: &str, speed: f32| {
            ui.add(egui::DragValue::new(v).speed(speed).prefix(p));
        };
        ui.label("Posição (mm)");
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.obj.list[i];
            dv(ui, &mut o.pos.x, "X ", 0.2);
            dv(ui, &mut o.pos.y, "Y ", 0.2);
            dv(ui, &mut o.pos.z, "Z ", 0.2);
        });
        ui.label("Rotação (graus)");
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.obj.list[i];
            dv(ui, &mut o.rot.x, "X ", 1.0);
            dv(ui, &mut o.rot.y, "Y ", 1.0);
            dv(ui, &mut o.rot.z, "Z ", 1.0);
        });
        ui.label("Escala");
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.obj.list[i];
            let mut u = o.scale.x;
            if ui
                .add(
                    egui::DragValue::new(&mut u)
                        .speed(0.01)
                        .range(0.01..=100.0)
                        .prefix("× "),
                )
                .on_hover_text("Escala uniforme")
                .changed()
            {
                o.scale = Vec3::splat(u);
            }
        });
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.obj.list[i];
            dv(ui, &mut o.scale.x, "X ", 0.01);
            dv(ui, &mut o.scale.y, "Y ", 0.01);
            dv(ui, &mut o.scale.z, "Z ", 0.01);
            o.scale = o.scale.max(Vec3::splat(0.01));
        });
    }

    pub(super) fn group_props(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if let Some(c) = self.selection_center() {
            ui.small(format!(
                "Centro do conjunto: {:.1}, {:.1}, {:.1} mm",
                c.x, c.y, c.z
            ));
        }
        ui.label("Mover o conjunto (mm)");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.obj.move_by.x)
                    .speed(0.5)
                    .prefix("X "),
            );
            ui.add(
                egui::DragValue::new(&mut self.obj.move_by.y)
                    .speed(0.5)
                    .prefix("Y "),
            );
            ui.add(
                egui::DragValue::new(&mut self.obj.move_by.z)
                    .speed(0.5)
                    .prefix("Z "),
            );
        });
        if ui.button("Mover").clicked() {
            self.push_undo_named("Mover objetos");
            let d = self.obj.move_by;
            self.move_objects(d);
        }
        ui.label("Escalar o conjunto");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.obj.scale_pct)
                    .range(1.0..=1000.0)
                    .suffix(" %"),
            );
            if ui.button("Aplicar").clicked() {
                self.scale_objects(self.obj.scale_pct / 100.0);
            }
        });
    }

    pub(super) fn object_actions(&mut self, ui: &mut egui::Ui) {
        use super::super::icons::{Acao, icon_label_button};
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
            for (name, axis) in [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z)] {
                if icon_label_button(
                    ui,
                    Acao::Girar.icone(),
                    name,
                    &format!("Girar 90° em torno do eixo {name}"),
                )
                .clicked()
                {
                    self.rotate_objects(axis, 90.0);
                }
            }
            if icon_label_button(
                ui,
                Acao::Assentar.icone(),
                "Assentar",
                "Apoiar a seleção no plano Y = 0",
            )
            .clicked()
            {
                self.drop_objects_to_floor();
            }
            if icon_label_button(
                ui,
                Acao::EnquadrarSelecao.icone(),
                "Enquadrar",
                "Ajustar as vistas só à seleção",
            )
            .clicked()
            {
                self.focus_selection();
            }
            if icon_label_button(
                ui,
                Acao::Duplicar.icone(),
                "Duplicar",
                "Duplicar a seleção (Ctrl+D)",
            )
            .clicked()
            {
                self.duplicate_objects();
            }
            if icon_label_button(
                ui,
                Acao::Excluir.icone(),
                "Excluir",
                "Excluir a seleção (Del)",
            )
            .clicked()
            {
                self.delete_objects();
            }
        });
        ui.add_space(2.0);
    }
}
