//! Linhas-guia avulsas, uma lista por vista.
//!
//! Não entram no sólido nem na exportação: servem para alinhar e encaixar
//! desenhos. O snap usa qualquer ponto do segmento.

use crate::sketch::ViewKind;
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Guides {
    #[serde(default)]
    pub views: [Vec<(Vec2, Vec2)>; 3],
}

impl Guides {
    pub fn view(&self, k: ViewKind) -> &[(Vec2, Vec2)] {
        &self.views[k.index()]
    }

    pub fn view_mut(&mut self, k: ViewKind) -> &mut Vec<(Vec2, Vec2)> {
        &mut self.views[k.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guias_ficam_separadas_por_vista_e_sobrevivem_ao_json() {
        let mut g = Guides::default();
        g.view_mut(ViewKind::Front)
            .push((Vec2::ZERO, Vec2::new(20.0, 5.0)));
        assert_eq!(g.view(ViewKind::Front).len(), 1);
        assert!(g.view(ViewKind::Top).is_empty());

        let json = serde_json::to_string(&g).unwrap();
        let back: Guides = serde_json::from_str(&json).unwrap();
        assert_eq!(back.view(ViewKind::Front).len(), 1);
        assert_eq!(back.view(ViewKind::Front)[0].1, Vec2::new(20.0, 5.0));
    }
}
