//! Seleção de objetos: um, vários ou todos, e escolha pelo raio do mouse.

use super::*;

impl App {
    pub(crate) fn object_index(&self, id: u32) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

    pub(crate) fn is_object_selected(&self, id: u32) -> bool {
        self.sel_objects.contains(&id)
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
}
