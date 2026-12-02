//! Montagem caixa + tampa mostrada no 3D.

use super::*;

impl App {
    pub(crate) fn update_assembly(&mut self) {
        if !self.view3d.assembly {
            return;
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.enc_state_key().hash(&mut hash);
        self.solid_version.hash(&mut hash);
        serde_json::to_string(&self.other_sk)
            .unwrap_or_default()
            .hash(&mut hash);
        let key = hash.finish();
        if key == self.view3d.assembly_key {
            return;
        }
        let other = if self.enc_part == enclosure::Part::Base {
            enclosure::Part::Lid
        } else {
            enclosure::Part::Base
        };
        let mut sk = self.other_sk.clone();
        if self.enc_auto || sk.views.iter().all(Vec::is_empty) {
            if let Ok(g) = enclosure::generate(&self.molds, &self.enc, other, self.next_group) {
                for v in &mut sk.views {
                    v.retain(|s| !s.auto);
                }
                for (v, s) in g.shapes {
                    sk.view_mut(v).push(s);
                }
            }
        }
        self.view3d.assembly_solid = solid::build(&sk, BuildOpts::default());
        self.view3d.assembly_key = key;
    }
}
