//! Mover, girar, escalar, assentar, duplicar e excluir a seleção.

use super::*;

impl App {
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

    pub(super) fn selected_objects_mut(&mut self) -> Vec<&mut Object3D> {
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
}
