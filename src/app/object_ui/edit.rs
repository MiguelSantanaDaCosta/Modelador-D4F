//! Edição não destrutiva: furos pela face, corte por plano e lista de operações.

use super::*;

impl App {
    /// Acrescenta uma operação ao objeto e refaz a malha; se falhar, desfaz.
    pub(super) fn push_object_op(&mut self, id: u32, op: crate::objedit::ObjOp) -> bool {
        let Some(i) = self.object_index(id) else {
            return false;
        };
        self.push_undo_named("Operação no objeto");
        self.obj.list[i].ops.push(op);
        match self.obj.list[i].rebuild() {
            Ok(()) => true,
            Err(e) => {
                self.obj.list[i].ops.pop();
                self.history.undo.pop(); // a operação falhou: descarta o instantâneo
                self.status = format!("Não foi possível editar: {e}");
                false
            }
        }
    }

    /// Faz o recorte da ferramenta Corte 3D na face atingida de um objeto.
    pub(crate) fn cut_object_face(&mut self, id: u32, p: Vec3, n: Vec3) {
        let Some(i) = self.object_index(id) else {
            return;
        };
        let m = self.obj.list[i].matrix();
        let inv = m.inverse();
        let origin = inv.transform_point3(p);
        let normal = m.transpose().transform_vector3(n).normalize_or_zero();
        let s = self.obj.list[i].scale;
        let k = 3.0 / (s.x.abs() + s.y.abs() + s.z.abs()).max(1e-3);
        let kind = self.cut_spec.kind;
        let op = crate::objedit::ObjOp::Hole {
            name: kind.label().to_string(),
            geom: self.cut_spec.geometry(Vec2::ZERO),
            origin,
            normal,
            k,
            depth: self.obj.cut_depth,
            shift: Vec2::ZERO,
        };
        if self.push_object_op(id, op) {
            self.status = format!("{} no objeto. Ajuste na lista de operações.", kind.label());
        }
    }

    /// Contorno (no mundo) do furo que o Corte 3D faria no ponto `p` da face de
    /// normal `n` de um objeto, e o eixo do furo (da face para dentro). Usa a
    /// mesma base local do corte real, então vale também com o objeto girado.
    pub(crate) fn object_cut_preview(
        &self,
        id: u32,
        p: Vec3,
        n: Vec3,
    ) -> Option<(Vec<Vec3>, [Vec3; 2])> {
        let i = self.object_index(id)?;
        let m = self.obj.list[i].matrix();
        let n = n.normalize_or_zero();
        let local_n = m.transpose().transform_vector3(n).normalize_or_zero();
        let (ul, vl, _) = crate::objedit::frame(local_n);
        let u = m.transform_vector3(ul).normalize_or_zero();
        let v = m.transform_vector3(vl).normalize_or_zero();
        let lift = n * 0.05;
        let ring = Shape::new(self.cut_spec.geometry(Vec2::ZERO), Op::Cut)
            .outline()
            .iter()
            .map(|q| p + u * q.x + v * q.y + lift)
            .collect();
        let depth = if self.obj.cut_depth <= 0.0 {
            10.0
        } else {
            self.obj.cut_depth
        };
        Some((ring, [p, p - n * depth]))
    }

    /// Corta o objeto por um plano do mundo (eixo 0=X, 1=Y, 2=Z).
    pub(crate) fn plane_cut_object(
        &mut self,
        id: u32,
        axis: usize,
        at: f32,
        remove_positive: bool,
    ) {
        let Some(i) = self.object_index(id) else {
            return;
        };
        let mut nw = Vec3::ZERO;
        nw[axis] = if remove_positive { 1.0 } else { -1.0 };
        let mut pw = Vec3::ZERO;
        pw[axis] = at;
        let m = self.obj.list[i].matrix();
        let inv = m.inverse();
        let op = crate::objedit::ObjOp::Plane {
            name: format!(
                "Corte em {}: {} de {at:.1}",
                ["X", "Y", "Z"][axis],
                if remove_positive {
                    "remove acima"
                } else {
                    "remove abaixo"
                }
            ),
            origin: inv.transform_point3(pw),
            normal: m.transpose().transform_vector3(nw).normalize_or_zero(),
        };
        if self.push_object_op(id, op) {
            self.status = "Objeto cortado pelo plano. Ctrl+Z desfaz.".into();
        }
    }

    /// Lista de operações do objeto: ajustar, reordenar e remover.
    pub(super) fn ops_list(&mut self, ui: &mut egui::Ui, i: usize) {
        use crate::objedit::ObjOp;
        if self.obj.list[i].ops.is_empty() {
            ui.small("Use a ferramenta Corte 3D na face do objeto ou corte por plano abaixo.");
        }
        let mut changed = false;
        let (mut swap, mut remove) = (None, None);
        let n = self.obj.list[i].ops.len();
        for (k, op) in self.obj.list[i].ops.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}. {}", k + 1, op.name()));
                if ui
                    .small_button("Cima")
                    .on_hover_text("Executar antes")
                    .clicked()
                    && k > 0
                {
                    swap = Some((k - 1, k));
                }
                if ui
                    .small_button("Baixo")
                    .on_hover_text("Executar depois")
                    .clicked()
                    && k + 1 < n
                {
                    swap = Some((k, k + 1));
                }
                if ui
                    .small_button("Excluir")
                    .on_hover_text("Remover esta operação")
                    .clicked()
                {
                    remove = Some(k);
                }
            });
            if let ObjOp::Hole { depth, shift, .. } = op {
                ui.horizontal_wrapped(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(depth)
                                .speed(0.1)
                                .range(0.0..=5000.0)
                                .prefix("prof. ")
                                .suffix(" mm"),
                        )
                        .on_hover_text("0 = passante")
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut shift.x)
                                .speed(0.1)
                                .prefix("desl. X "),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut shift.y)
                                .speed(0.1)
                                .prefix("desl. Y "),
                        )
                        .changed();
                });
            }
        }
        if let Some((a, b)) = swap {
            self.obj.list[i].ops.swap(a, b);
            changed = true;
        }
        if let Some(k) = remove {
            self.obj.list[i].ops.remove(k);
            changed = true;
        }
        if changed && let Err(e) = self.obj.list[i].rebuild() {
            self.status = format!("Operação inválida: {e}");
        }
        ui.separator();
        ui.label("Cortar por plano");
        let (lo, hi) = self.obj.list[i]
            .bounds()
            .unwrap_or((Vec3::ZERO, Vec3::ZERO));
        ui.horizontal_wrapped(|ui| {
            for (a, nome) in ["X", "Y", "Z"].iter().enumerate() {
                ui.selectable_value(&mut self.obj.plane_axis, a, *nome);
            }
            ui.add(
                egui::DragValue::new(&mut self.obj.plane_at)
                    .speed(0.2)
                    .suffix(" mm"),
            );
            ui.checkbox(&mut self.obj.plane_flip, "manter o lado menor");
        });
        ui.small(format!(
            "Objeto vai de {:.1} a {:.1} mm neste eixo.",
            lo[self.obj.plane_axis], hi[self.obj.plane_axis]
        ));
        if ui.button("Cortar").clicked() {
            let id = self.obj.list[i].id;
            // "manter o lado menor" remove o lado maior (acima do plano)
            self.plane_cut_object(
                id,
                self.obj.plane_axis,
                self.obj.plane_at,
                self.obj.plane_flip,
            );
        }
    }
}
