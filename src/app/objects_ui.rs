//! Objetos 3D importados: importação, seleção (um, vários ou todos),
//! transformação em grupo, árvore e painel.

use super::interaction::Drag3D;
use super::*;
use crate::objects::{self, Object3D};
use crate::solid::Solid;
use glam::Vec3;

/// Arrasto de objetos no 3D: deslocamento no plano horizontal.
pub(crate) struct ObjDrag {
    pub(crate) start: Vec3,
    pub(crate) originals: Vec<(u32, Vec3)>,
}

impl App {
    pub(crate) fn object_index(&self, id: u32) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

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
    fn box_panel(&mut self, ui: &mut egui::Ui) {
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

    pub(crate) fn is_object_selected(&self, id: u32) -> bool {
        self.sel_objects.contains(&id)
    }

    /// Importa um STL ou OBJ como objeto 3D novo e o seleciona.
    pub(crate) fn import_model(&mut self, path: &str) {
        let path = expand_path(path).to_string_lossy().to_string();
        match objects::load_model(&path) {
            Ok(mesh) => {
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Objeto")
                    .to_string();
                self.push_undo();
                self.next_object_id += 1;
                let mut o = Object3D::new(self.next_object_id, &name, &path, mesh);
                // novos objetos entram ao lado dos existentes (sem se sobrepor)
                if let Some(hi) = self
                    .objects
                    .iter()
                    .filter_map(|o| o.bounds())
                    .map(|b| b.1.x)
                    .reduce(f32::max)
                {
                    let (lo, _) = o.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
                    o.pos.x = hi + 10.0 - lo.x;
                }
                let (lo, hi) = o.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
                let size = hi - lo;
                let tris = o.mesh.as_ref().map_or(0, |m| m.tris.len());
                let id = o.id;
                self.objects.push(o);
                self.sel_objects = vec![id];
                self.selected = None;
                self.sel_mold = None;
                self.sel_guide = None;
                self.tab = Tab::Objects;
                self.status = format!(
                    "Objeto importado: {name} ({:.1} × {:.1} × {:.1} mm, {tris} triângulos).",
                    size.x, size.z, size.y
                );
            }
            Err(e) => self.status = format!("Não foi possível importar: {e}"),
        }
    }

    /// Reanexa as malhas depois de abrir/restaurar um projeto: reaproveita as
    /// que já estavam na memória (mesmo id e origem) e relê as outras do disco.
    pub(crate) fn attach_meshes(&mut self, old: &[Object3D]) {
        let mut falhas = vec![];
        for o in &mut self.objects {
            if o.mesh.is_some() {
                continue;
            }
            let antigo = old.iter().find(|x| x.id == o.id && x.source == o.source);
            if let Some(orig) = antigo.and_then(|x| x.original.clone()) {
                o.original = Some(orig);
                let mesmas = antigo.is_some_and(|x| {
                    serde_json::to_string(&x.ops).ok() == serde_json::to_string(&o.ops).ok()
                });
                if let (true, Some(m)) = (mesmas, antigo.and_then(|x| x.mesh.clone())) {
                    o.mesh = Some(m);
                } else if let Err(e) = o.rebuild() {
                    falhas.push(format!("{}: {e}", o.name));
                }
            } else {
                match objects::load_model(&o.source) {
                    Ok(m) => {
                        let m = std::rc::Rc::new(m);
                        o.original = Some(m.clone());
                        o.mesh = Some(m);
                        if let Err(e) = o.rebuild() {
                            falhas.push(format!("{}: {e}", o.name));
                        }
                    }
                    Err(e) => falhas.push(format!("{}: {e}", o.name)),
                }
            }
        }
        if !falhas.is_empty() {
            self.status = format!("Objeto(s) com problema: {}", falhas.join("; "));
        }
        let ids: Vec<u32> = self.objects.iter().map(|o| o.id).collect();
        self.sel_objects.retain(|i| ids.contains(i));
        self.next_object_id = self
            .next_object_id
            .max(ids.iter().copied().max().unwrap_or(0));
    }

    /// Seleciona (ou, com `toggle`, alterna) um objeto.
    pub(crate) fn select_object(&mut self, id: u32, toggle: bool) {
        if toggle {
            if let Some(i) = self.sel_objects.iter().position(|x| *x == id) {
                self.sel_objects.remove(i);
            } else {
                self.sel_objects.push(id);
            }
        } else {
            self.sel_objects = vec![id];
        }
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
    }

    pub(crate) fn select_all_objects(&mut self) {
        self.sel_objects = self
            .objects
            .iter()
            .filter(|o| o.visible)
            .map(|o| o.id)
            .collect();
        self.selected = None;
        self.sel_mold = None;
        self.sel_guide = None;
    }

    /// Centro do conjunto selecionado (pivô das operações em grupo).
    pub(crate) fn selection_center(&self) -> Option<Vec3> {
        let sel: Vec<&Object3D> = self
            .objects
            .iter()
            .filter(|o| self.sel_objects.contains(&o.id))
            .collect();
        objects::group_center(&sel)
    }

    /// Objeto mais próximo atingido pelo raio e a distância até ele.
    pub(crate) fn pick_object(&self, ray: &picking::Ray) -> Option<(u32, f32)> {
        self.objects
            .iter()
            .filter(|o| o.visible)
            .filter_map(|o| {
                let (lo, hi) = o.bounds()?;
                ray.bounds(lo, hi)?; // descarta rápido pela caixa
                let (p, _) = ray.solid(&o.to_solid()?)?;
                Some((o.id, (p - ray.origin).length()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Objeto mais próximo atingido pelo raio: id, ponto e normal no mundo.
    pub(crate) fn pick_object_hit(&self, ray: &picking::Ray) -> Option<(u32, Vec3, Vec3)> {
        self.objects
            .iter()
            .filter(|o| o.visible)
            .filter_map(|o| {
                let (lo, hi) = o.bounds()?;
                ray.bounds(lo, hi)?;
                let (p, n) = ray.solid(&o.to_solid()?)?;
                Some((o.id, p, n))
            })
            .min_by(|a, b| {
                (a.1 - ray.origin)
                    .length()
                    .total_cmp(&(b.1 - ray.origin).length())
            })
    }

    /// Acrescenta uma operação ao objeto e refaz a malha; se falhar, desfaz.
    fn push_object_op(&mut self, id: u32, op: crate::objedit::ObjOp) -> bool {
        let Some(i) = self.object_index(id) else {
            return false;
        };
        self.push_undo();
        self.objects[i].ops.push(op);
        match self.objects[i].rebuild() {
            Ok(()) => true,
            Err(e) => {
                self.objects[i].ops.pop();
                self.undo.pop();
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
        let m = self.objects[i].matrix();
        let inv = m.inverse();
        let origin = inv.transform_point3(p);
        let normal = m.transpose().transform_vector3(n).normalize_or_zero();
        let s = self.objects[i].scale;
        let k = 3.0 / (s.x.abs() + s.y.abs() + s.z.abs()).max(1e-3);
        let kind = self.cut_spec.kind;
        let op = crate::objedit::ObjOp::Hole {
            name: kind.label().to_string(),
            geom: self.cut_spec.geometry(Vec2::ZERO),
            origin,
            normal,
            k,
            depth: self.obj_cut_depth,
            shift: Vec2::ZERO,
        };
        if self.push_object_op(id, op) {
            self.status = format!("{} no objeto. Ajuste na lista de operações.", kind.label());
        }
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
        let m = self.objects[i].matrix();
        let inv = m.inverse();
        let op = crate::objedit::ObjOp::Plane {
            name: format!(
                "Corte {} {} {at:.1}",
                ["X", "Y", "Z"][axis],
                if remove_positive { "≤" } else { "≥" }
            ),
            origin: inv.transform_point3(pw),
            normal: m.transpose().transform_vector3(nw).normalize_or_zero(),
        };
        if self.push_object_op(id, op) {
            self.status = "Objeto cortado pelo plano. Ctrl+Z desfaz.".into();
        }
    }

    /// Lista de operações do objeto: ajustar, reordenar e remover.
    fn ops_list(&mut self, ui: &mut egui::Ui, i: usize) {
        use crate::objedit::ObjOp;
        ui.separator();
        ui.label(
            egui::RichText::new(format!("Operações ({})", self.objects[i].ops.len())).strong(),
        );
        if self.objects[i].ops.is_empty() {
            ui.small("Use a ferramenta Corte 3D na face do objeto ou corte por plano abaixo.");
        }
        let mut changed = false;
        let (mut swap, mut remove) = (None, None);
        let n = self.objects[i].ops.len();
        for (k, op) in self.objects[i].ops.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}. {}", k + 1, op.name()));
                if ui.small_button("▲").on_hover_text("Subir").clicked() && k > 0 {
                    swap = Some((k - 1, k));
                }
                if ui.small_button("▼").on_hover_text("Descer").clicked() && k + 1 < n {
                    swap = Some((k, k + 1));
                }
                if ui.small_button("✕").on_hover_text("Remover").clicked() {
                    remove = Some(k);
                }
            });
            if let ObjOp::Hole { depth, shift, .. } = op {
                ui.horizontal(|ui| {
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
                        .add(egui::DragValue::new(&mut shift.x).speed(0.1).prefix("→ "))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(&mut shift.y).speed(0.1).prefix("↑ "))
                        .changed();
                });
            }
        }
        if let Some((a, b)) = swap {
            self.objects[i].ops.swap(a, b);
            changed = true;
        }
        if let Some(k) = remove {
            self.objects[i].ops.remove(k);
            changed = true;
        }
        if changed {
            if let Err(e) = self.objects[i].rebuild() {
                self.status = format!("Operação inválida: {e}");
            }
        }
        ui.separator();
        ui.label("Cortar por plano");
        let (lo, hi) = self.objects[i].bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
        ui.horizontal(|ui| {
            for (a, nome) in ["X", "Y", "Z"].iter().enumerate() {
                ui.selectable_value(&mut self.obj_plane_axis, a, *nome);
            }
            ui.add(
                egui::DragValue::new(&mut self.obj_plane_at)
                    .speed(0.2)
                    .suffix(" mm"),
            );
            ui.checkbox(&mut self.obj_plane_flip, "manter o lado menor");
        });
        ui.small(format!(
            "Objeto vai de {:.1} a {:.1} mm neste eixo.",
            lo[self.obj_plane_axis], hi[self.obj_plane_axis]
        ));
        if ui.button("Cortar").clicked() {
            let id = self.objects[i].id;
            // "manter o lado menor" remove o lado maior (acima do plano)
            self.plane_cut_object(
                id,
                self.obj_plane_axis,
                self.obj_plane_at,
                self.obj_plane_flip,
            );
        }
    }

    /// Começa a arrastar a seleção no plano horizontal a partir de `start`.
    pub(crate) fn begin_object_drag(&mut self, start: Vec3) {
        self.push_undo();
        self.drag_obj = Some(ObjDrag {
            start,
            originals: self
                .objects
                .iter()
                .filter(|o| self.sel_objects.contains(&o.id))
                .map(|o| (o.id, o.pos))
                .collect(),
        });
    }

    /// Aplica o arrasto: `delta` em X e Z do mundo.
    pub(crate) fn drag_objects_to(&mut self, delta: Vec2) {
        let Some(d) = &self.drag_obj else { return };
        let originals = d.originals.clone();
        for (id, pos) in originals {
            if let Some(i) = self.object_index(id) {
                self.objects[i].pos = pos + Vec3::new(delta.x, 0.0, delta.y);
            }
        }
    }

    fn selected_objects_mut(&mut self) -> Vec<&mut Object3D> {
        let sel = self.sel_objects.clone();
        self.objects
            .iter_mut()
            .filter(|o| sel.contains(&o.id))
            .collect()
    }

    /// Gira a seleção 90° (ou `deg`) em torno do centro do conjunto.
    pub(crate) fn rotate_objects(&mut self, axis: Vec3, deg: f32) {
        let Some(pivot) = self.selection_center() else {
            self.status = "Selecione um objeto para girar.".into();
            return;
        };
        self.push_undo();
        for o in self.selected_objects_mut() {
            objects::rotate_about(o, pivot, axis, deg);
        }
        self.status = format!("Seleção girada {deg:.0}°.");
    }

    /// Escala a seleção por `f` em torno do centro do conjunto.
    pub(crate) fn scale_objects(&mut self, f: f32) {
        let Some(pivot) = self.selection_center() else {
            self.status = "Selecione um objeto para escalar.".into();
            return;
        };
        if !(0.01..=100.0).contains(&f) {
            return;
        }
        self.push_undo();
        for o in self.selected_objects_mut() {
            objects::scale_about(o, pivot, f);
        }
        self.status = format!("Seleção escalada a {:.0}%.", f * 100.0);
    }

    /// Apoia a seleção no plano Y = 0.
    pub(crate) fn drop_objects_to_floor(&mut self) {
        if self.sel_objects.is_empty() {
            return;
        }
        self.push_undo();
        let mut sel = self.selected_objects_mut();
        objects::drop_to_floor(&mut sel);
        self.status = "Seleção apoiada no plano.".into();
    }

    /// Move a seleção (usado pelas setas e pelo painel).
    pub(crate) fn move_objects(&mut self, delta: Vec3) {
        for o in self.selected_objects_mut() {
            o.pos += delta;
        }
    }

    /// Exclui os objetos selecionados.
    pub(crate) fn delete_objects(&mut self) -> bool {
        if self.sel_objects.is_empty() {
            return false;
        }
        self.push_undo();
        let sel = std::mem::take(&mut self.sel_objects);
        let n = sel.len();
        self.objects.retain(|o| !sel.contains(&o.id));
        self.status = format!("{n} objeto(s) excluído(s). Ctrl+Z desfaz.");
        true
    }

    /// Duplica os objetos selecionados ao lado e seleciona as cópias.
    pub(crate) fn duplicate_objects(&mut self) -> bool {
        if self.sel_objects.is_empty() {
            return false;
        }
        self.push_undo();
        let sel = self.sel_objects.clone();
        let mut novos = vec![];
        let copias: Vec<Object3D> = self
            .objects
            .iter()
            .filter(|o| sel.contains(&o.id))
            .cloned()
            .collect();
        for mut c in copias {
            self.next_object_id += 1;
            c.id = self.next_object_id;
            c.name = format!("{} (cópia)", c.name);
            c.pos += Vec3::new(10.0, 0.0, 10.0);
            novos.push(c.id);
            self.objects.push(c);
        }
        self.sel_objects = novos;
        self.status = "Objeto(s) duplicado(s). Ctrl+Z desfaz.".into();
        true
    }

    /// Linha da árvore de recursos com os objetos importados.
    pub(crate) fn tree_objects(&mut self, ui: &mut egui::Ui) {
        if self.objects.is_empty() {
            return;
        }
        let ctrl = ui.input(|i| i.modifiers.command);
        let title = format!("Objetos 3D ({})", self.objects.len());
        egui::CollapsingHeader::new(egui::RichText::new(title).strong())
            .id_salt("tree_objects")
            .default_open(true)
            .show(ui, |ui| {
                let mut pick = None;
                for o in self.objects.iter_mut() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut o.visible, "")
                            .on_hover_text("Mostrar ou ocultar");
                        if ui
                            .selectable_label(self.sel_objects.contains(&o.id), &o.name)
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
            ui.text_edit_singleline(&mut self.obj_path);
            if ui.button("Importar").clicked() {
                let p = self.obj_path.clone();
                self.import_model(&p);
            }
        });
        ui.small("Ou arraste um arquivo .stl/.obj para a janela. Cada arquivo vira um objeto.");
        ui.separator();
        if self.objects.is_empty() {
            ui.label("Nenhum objeto importado ainda.");
            return;
        }
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} de {} selecionado(s)",
                self.sel_objects.len(),
                self.objects.len()
            ));
            if ui.small_button("Todos").clicked() {
                self.select_all_objects();
            }
            if ui.small_button("Nenhum").clicked() {
                self.sel_objects.clear();
            }
        });
        ui.small("Clique no 3D ou na árvore; Ctrl+clique soma ou remove da seleção.");
        match self.sel_objects.len() {
            0 => {}
            1 => self.object_props(ui),
            _ => self.group_props(ui),
        }
        self.box_panel(ui);
    }

    fn object_props(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self
            .sel_objects
            .first()
            .and_then(|id| self.object_index(*id))
        else {
            return;
        };
        ui.separator();
        ui.text_edit_singleline(&mut self.objects[i].name);
        let (lo, hi) = self.objects[i].bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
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
            let o = &mut self.objects[i];
            dv(ui, &mut o.pos.x, "X ", 0.2);
            dv(ui, &mut o.pos.y, "Y ", 0.2);
            dv(ui, &mut o.pos.z, "Z ", 0.2);
        });
        ui.label("Rotação (graus)");
        ui.horizontal(|ui| {
            let o = &mut self.objects[i];
            dv(ui, &mut o.rot.x, "X ", 1.0);
            dv(ui, &mut o.rot.y, "Y ", 1.0);
            dv(ui, &mut o.rot.z, "Z ", 1.0);
        });
        ui.label("Escala");
        ui.horizontal(|ui| {
            let o = &mut self.objects[i];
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
            let o = &mut self.objects[i];
            dv(ui, &mut o.scale.x, "X ", 0.01);
            dv(ui, &mut o.scale.y, "Y ", 0.01);
            dv(ui, &mut o.scale.z, "Z ", 0.01);
            o.scale = o.scale.max(Vec3::splat(0.01));
        });
        self.ops_list(ui, i);
        self.object_actions(ui);
    }

    fn group_props(&mut self, ui: &mut egui::Ui) {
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
                egui::DragValue::new(&mut self.obj_move.x)
                    .speed(0.5)
                    .prefix("X "),
            );
            ui.add(
                egui::DragValue::new(&mut self.obj_move.y)
                    .speed(0.5)
                    .prefix("Y "),
            );
            ui.add(
                egui::DragValue::new(&mut self.obj_move.z)
                    .speed(0.5)
                    .prefix("Z "),
            );
        });
        if ui.button("Mover").clicked() {
            self.push_undo();
            let d = self.obj_move;
            self.move_objects(d);
        }
        ui.label("Escalar o conjunto");
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.obj_scale_pct)
                    .range(1.0..=1000.0)
                    .suffix(" %"),
            );
            if ui.button("Aplicar").clicked() {
                self.scale_objects(self.obj_scale_pct / 100.0);
            }
        });
        self.object_actions(ui);
    }

    fn object_actions(&mut self, ui: &mut egui::Ui) {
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
