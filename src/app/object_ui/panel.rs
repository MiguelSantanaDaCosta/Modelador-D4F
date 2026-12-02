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
                    ui.horizontal(|ui| {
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

    /// Aba de objetos 3D: importar, selecionar e transformar.
    pub(crate) fn tab_objects(&mut self, ui: &mut egui::Ui) {
        ui.label("Importar modelo 3D (STL ou OBJ)");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.obj.path);
            if ui.button("Importar").clicked() {
                let p = self.obj.path.clone();
                self.import_model(&p);
            }
        });
        ui.small("Ou arraste um arquivo .stl/.obj para a janela. Cada arquivo vira um objeto.");
        ui.separator();
        if self.obj.list.is_empty() {
            ui.label("Nenhum objeto importado ainda.");
            return;
        }
        ui.horizontal(|ui| {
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
        ui.small("Clique no 3D ou na árvore; Ctrl+clique soma ou remove da seleção.");
        match self.obj.selected.len() {
            0 => {}
            1 => self.object_props(ui),
            _ => self.group_props(ui),
        }
        self.box_panel(ui);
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
        ui.horizontal(|ui| {
            let o = &mut self.obj.list[i];
            dv(ui, &mut o.pos.x, "X ", 0.2);
            dv(ui, &mut o.pos.y, "Y ", 0.2);
            dv(ui, &mut o.pos.z, "Z ", 0.2);
        });
        ui.label("Rotação (graus)");
        ui.horizontal(|ui| {
            let o = &mut self.obj.list[i];
            dv(ui, &mut o.rot.x, "X ", 1.0);
            dv(ui, &mut o.rot.y, "Y ", 1.0);
            dv(ui, &mut o.rot.z, "Z ", 1.0);
        });
        ui.label("Escala");
        ui.horizontal(|ui| {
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
        ui.horizontal(|ui| {
            let o = &mut self.obj.list[i];
            dv(ui, &mut o.scale.x, "X ", 0.01);
            dv(ui, &mut o.scale.y, "Y ", 0.01);
            dv(ui, &mut o.scale.z, "Z ", 0.01);
            o.scale = o.scale.max(Vec3::splat(0.01));
        });
        self.ops_list(ui, i);
        self.object_actions(ui);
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
        ui.horizontal(|ui| {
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
            self.push_undo();
            let d = self.obj.move_by;
            self.move_objects(d);
        }
        ui.label("Escalar o conjunto");
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.obj.scale_pct)
                    .range(1.0..=1000.0)
                    .suffix(" %"),
            );
            if ui.button("Aplicar").clicked() {
                self.scale_objects(self.obj.scale_pct / 100.0);
            }
        });
        self.object_actions(ui);
    }

    pub(super) fn object_actions(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (name, axis) in [
                ("Girar X 90°", Vec3::X),
                ("Girar Y 90°", Vec3::Y),
                ("Girar Z 90°", Vec3::Z),
            ] {
                if ui.button(name).clicked() {
                    self.rotate_objects(axis, 90.0);
                }
            }
            if ui.button("Assentar no plano").clicked() {
                self.drop_objects_to_floor();
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Duplicar (Ctrl+D)").clicked() {
                self.duplicate_objects();
            }
            if ui.button("Excluir (Del)").clicked() {
                self.delete_objects();
            }
        });
    }
}
