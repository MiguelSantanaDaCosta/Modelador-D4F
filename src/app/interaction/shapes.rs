//! Formas em grupo e profundidade de cortes cegos.

use super::*;

impl App {
    pub(crate) fn group_shapes(
        &self,
        view: ViewKind,
        index: usize,
    ) -> Vec<(ViewKind, usize, Shape)> {
        let group = self.sk.view(view)[index].group;
        ViewKind::ALL
            .into_iter()
            .flat_map(|v| {
                self.sk
                    .view(v)
                    .iter()
                    .enumerate()
                    .filter(move |(i, s)| {
                        if group == 0 {
                            v == view && *i == index
                        } else {
                            s.group == group
                        }
                    })
                    .map(move |(i, s)| (v, i, s.clone()))
            })
            .collect()
    }

    pub(crate) fn move_shapes(&mut self, shapes: &[(ViewKind, usize, Shape)], delta: Vec3) {
        for (v, index, original) in shapes {
            if let Some(s) = self.sk.view_mut(*v).get_mut(*index) {
                *s = original.clone();
                s.translate(view_point(*v, delta));
                if let Some((a, b)) = &mut s.span {
                    *a += delta[v.depth_axis()];
                    *b += delta[v.depth_axis()];
                }
            }
        }
        self.dirty = true;
    }

    /// Trecho cego a partir de uma face: `depth` é a coordenada da face clicada
    /// (3D); sem ela, usa a face mais afastada do conteúdo da vista (2D).
    pub(crate) fn blind_span(&self, view: ViewKind, depth: Option<f32>, sign: f32) -> (f32, f32) {
        let axis = view.depth_axis();
        let anchor = match depth {
            Some(d) => d,
            None => {
                let (lo, hi) = self
                    .solid
                    .as_ref()
                    .map(|s| s.bounds())
                    .or_else(|| self.content_box())
                    .unwrap_or((Vec3::ZERO, Vec3::ZERO));
                if sign >= 0.0 { hi[axis] } else { lo[axis] }
            }
        };
        if sign >= 0.0 {
            (anchor - self.cut_depth, anchor + 1.0)
        } else {
            (anchor - 1.0, anchor + self.cut_depth)
        }
    }
}
