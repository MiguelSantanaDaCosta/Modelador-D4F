//! Caixa × objetos: combinação, prévia ao arrastar e painel da caixa.

use super::*;

impl App {
    /// Sólido da caixa como deve ser desenhado (deslocado e/ou combinado).
    pub(crate) fn view_solid(&self) -> Option<&Solid> {
        self.obj
            .combined
            .box_shown
            .as_ref()
            .or(self.obj.stale_box.as_ref())
            .or(self.solid.as_ref())
    }

    /// Recalcula sobreposições e combinações quando algo relevante mudou.
    pub(crate) fn update_combined(&mut self) {
        let key = self.obj.combine_hash(self.solid_version);
        if key == self.obj.combined_key {
            return;
        }
        // arrastando: mostra a caixa simples e os objetos crus; a combinação
        // exata (que pesa com malhas grandes) sai quando o botão é solto
        let box_drag = matches!(self.drag3d, Some(Drag3D::Box { .. }));
        if self.obj.dragging(box_drag) {
            self.obj.defer(self.solid.as_ref());
            return;
        }
        self.obj.settle(key);
        let Some(s) = &self.solid else { return };
        if key == 0 {
            return;
        }
        let (lo, hi) = s.bounds();
        let (lo, hi) = (lo + self.obj.box_offset, hi + self.obj.box_offset);
        // só entram os objetos que podem tocar a caixa (ou que serão fundidos)
        let list: Vec<(u32, crate::combine::BoxMode, Solid)> = self
            .obj
            .list
            .iter()
            .filter(|o| o.visible)
            .filter(|o| {
                o.box_mode == crate::combine::BoxMode::Fuse
                    || o.bounds()
                        .is_some_and(|(a, b)| a.cmple(hi).all() && b.cmpge(lo).all())
            })
            .filter_map(|o| Some((o.id, o.box_mode, o.to_solid()?)))
            .collect();
        self.obj.combined = crate::combine::combine(s, self.obj.box_offset, &list);
    }

    /// Painel "Caixa × objetos": posição da caixa e escolha por objeto.
    pub(super) fn box_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new("Caixa e objetos").strong());
        if self.solid.is_none() {
            ui.small("Gere a caixa para combiná-la com os objetos.");
            return;
        }
        ui.small("Posição da caixa no mundo (mm)");
        ui.horizontal(|ui| {
            let o = &mut self.obj.box_offset;
            ui.add(egui::DragValue::new(&mut o.x).speed(0.5).prefix("X "));
            ui.add(egui::DragValue::new(&mut o.y).speed(0.5).prefix("Y "));
            ui.add(egui::DragValue::new(&mut o.z).speed(0.5).prefix("Z "));
            if ui.small_button("Zerar").clicked() {
                *o = Vec3::ZERO;
            }
        });
        ui.checkbox(&mut self.obj.move_box, "Arrastar a caixa no 3D")
            .on_hover_text("Com isto ligado, arrastar a caixa pelo 3D a leva sobre os objetos");
        for k in 0..self.obj.list.len() {
            let id = self.obj.list[k].id;
            ui.horizontal(|ui| {
                ui.label(&self.obj.list[k].name);
                let mut mode = self.obj.list[k].box_mode;
                egui::ComboBox::from_id_salt(("modo_caixa", id))
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for m in crate::combine::BoxMode::ALL {
                            ui.selectable_value(&mut mode, m, m.label());
                        }
                    });
                self.obj.list[k].box_mode = mode;
            });
            match self.obj.combined.overlaps.get(&id) {
                Some(ov) => {
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 170, 60),
                        format!(
                            "Sobrepõe a caixa: {:.0} mm³, sombra {:.0} mm² (perímetro {:.0} mm), {:.1} × {:.1} × {:.1} mm",
                            ov.volume, ov.area, ov.perimeter, ov.size.x, ov.size.z, ov.size.y
                        ),
                    );
                }
                None => {
                    ui.weak("Não toca a caixa.");
                }
            }
        }
    }
}
