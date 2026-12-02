//! Caixa × objetos: combinação, prévia ao arrastar e painel da caixa.

use super::*;

impl App {
    /// Resumo do estado visual dos objetos, para saber quando redesenhar o 3D.
    pub(crate) fn object_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for o in &self.objects {
            (
                o.id,
                o.visible,
                self.sel_objects.contains(&o.id),
                o.ops.len(),
            )
                .hash(&mut h);
            o.mesh
                .as_ref()
                .map(|m| (m.tris.len(), m.verts.len()))
                .hash(&mut h);
            for f in o
                .pos
                .to_array()
                .into_iter()
                .chain(o.rot.to_array())
                .chain(o.scale.to_array())
            {
                f.to_bits().hash(&mut h);
            }
        }
        h.finish()
    }

    /// Sólido da caixa como deve ser desenhado (deslocado e/ou combinado).
    pub(crate) fn view_solid(&self) -> Option<&Solid> {
        self.combined
            .box_shown
            .as_ref()
            .or(self.stale_box.as_ref())
            .or(self.solid.as_ref())
    }

    /// Recalcula sobreposições e combinações quando algo relevante mudou.
    pub(crate) fn update_combined(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.solid_version.hash(&mut h);
        for f in self.box_offset.to_array() {
            f.to_bits().hash(&mut h);
        }
        for o in &self.objects {
            (o.id, o.visible, o.box_mode).hash(&mut h);
            for f in o
                .pos
                .to_array()
                .into_iter()
                .chain(o.rot.to_array())
                .chain(o.scale.to_array())
            {
                f.to_bits().hash(&mut h);
            }
            serde_json::to_string(&o.ops)
                .unwrap_or_default()
                .hash(&mut h);
        }
        let key = if self.objects.is_empty() && self.box_offset == Vec3::ZERO {
            0
        } else {
            h.finish() | 1
        };
        if key == self.combined_key {
            return;
        }
        // arrastando: mostra a caixa simples e os objetos crus; a combinação
        // exata (que pesa com malhas grandes) sai quando o botão é solto
        let arrastando = self.drag_obj.is_some() || matches!(self.drag3d, Some(Drag3D::Box { .. }));
        if arrastando {
            self.combined.box_shown = None;
            self.combined.cut_objects.clear();
            self.combined.merged.clear();
            self.stale_box = match (&self.solid, self.box_offset) {
                (Some(s), off) if off != Vec3::ZERO => Some(Solid {
                    verts: s.verts.iter().map(|v| *v + off).collect(),
                    tris: s.tris.clone(),
                    edges: s.edges.clone(),
                }),
                _ => None,
            };
            self.combined_stale = true;
            return;
        }
        self.combined_stale = false;
        self.stale_box = None;
        self.combined_key = key;
        self.combined = Default::default();
        let Some(s) = &self.solid else { return };
        if key == 0 {
            return;
        }
        let (lo, hi) = s.bounds();
        let (lo, hi) = (lo + self.box_offset, hi + self.box_offset);
        // só entram os objetos que podem tocar a caixa (ou que serão fundidos)
        let list: Vec<(u32, crate::combine::BoxMode, Solid)> = self
            .objects
            .iter()
            .filter(|o| o.visible)
            .filter(|o| {
                o.box_mode == crate::combine::BoxMode::Fuse
                    || o.bounds()
                        .is_some_and(|(a, b)| a.cmple(hi).all() && b.cmpge(lo).all())
            })
            .filter_map(|o| Some((o.id, o.box_mode, o.to_solid()?)))
            .collect();
        self.combined = crate::combine::combine(s, self.box_offset, &list);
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
            let o = &mut self.box_offset;
            ui.add(egui::DragValue::new(&mut o.x).speed(0.5).prefix("X "));
            ui.add(egui::DragValue::new(&mut o.y).speed(0.5).prefix("Y "));
            ui.add(egui::DragValue::new(&mut o.z).speed(0.5).prefix("Z "));
            if ui.small_button("Zerar").clicked() {
                *o = Vec3::ZERO;
            }
        });
        ui.checkbox(&mut self.move_box, "Arrastar a caixa no 3D")
            .on_hover_text("Com isto ligado, arrastar a caixa pelo 3D a leva sobre os objetos");
        for k in 0..self.objects.len() {
            let id = self.objects[k].id;
            ui.horizontal(|ui| {
                ui.label(&self.objects[k].name);
                let mut mode = self.objects[k].box_mode;
                egui::ComboBox::from_id_salt(("modo_caixa", id))
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for m in crate::combine::BoxMode::ALL {
                            ui.selectable_value(&mut mode, m, m.label());
                        }
                    });
                self.objects[k].box_mode = mode;
            });
            match self.combined.overlaps.get(&id) {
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
