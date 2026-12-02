//! Peças que entram na exportação e na verificação de impressão: a caixa, a
//! caixa combinada com os objetos, ou só os objetos.

use super::*;
use crate::combine::{self, BoxMode};
use crate::export::ExportScope;

/// Cores dos objetos no 3MF (a caixa usa a cor da aparência).
const PALETTE: [[u8; 3]; 5] = [
    [205, 170, 130],
    [140, 190, 230],
    [230, 150, 150],
    [160, 210, 150],
    [220, 200, 120],
];

pub(crate) struct Piece {
    pub(crate) name: String,
    pub(crate) solid: Solid,
    pub(crate) color: [u8; 3],
}

impl App {
    /// Peças do escopo escolhido, no mundo. Com `oriented`, já giradas para a
    /// face escolhida na mesa (todas juntas, apoiadas no mesmo plano).
    pub(crate) fn export_pieces(
        &self,
        opts: BuildOpts,
        oriented: bool,
    ) -> Result<Vec<Piece>, String> {
        let box_color = self.material.color;
        let no_box = || "Nada para exportar: desenhe uma forma 'Base'.".to_string();
        let objects = |only_selected: bool| -> Vec<(u32, BoxMode, Solid, String)> {
            self.obj
                .list
                .iter()
                .filter(|o| o.visible)
                .filter(|o| !only_selected || self.obj.selected.contains(&o.id))
                .filter_map(|o| Some((o.id, o.box_mode, o.to_solid()?, o.name.clone())))
                .collect()
        };
        let mut pieces: Vec<Piece> = match self.export_scope {
            ExportScope::Box => vec![Piece {
                name: "Caixa".into(),
                solid: solid::build(&self.sk, opts).ok_or_else(no_box)?,
                color: box_color,
            }],
            ExportScope::Combination => {
                // montada como está no mundo: sem virar a peça nem compensar escala
                let plain = BuildOpts {
                    flip: false,
                    scale: 1.0,
                    ..opts
                };
                let base = solid::build(&self.sk, plain).ok_or_else(no_box)?;
                let objs = objects(false);
                let list: Vec<(u32, BoxMode, Solid)> = objs
                    .iter()
                    .map(|(id, m, s, _)| (*id, *m, s.clone_solid()))
                    .collect();
                let c = combine::combine(&base, self.obj.box_offset, &list);
                let mut v = vec![];
                let box_solid = match c.box_shown {
                    Some(s) => s,
                    None => base,
                };
                v.push(Piece {
                    name: "Caixa".into(),
                    solid: box_solid,
                    color: box_color,
                });
                let mut k = 0;
                for (id, _, s, name) in objs {
                    if c.merged.contains(&id) {
                        continue;
                    }
                    let solid = c.cut_objects.get(&id).map(|x| x.clone_solid()).unwrap_or(s);
                    v.push(Piece {
                        name,
                        solid,
                        color: PALETTE[k % PALETTE.len()],
                    });
                    k += 1;
                }
                v
            }
            ExportScope::Objects => {
                let sel = !self.obj.selected.is_empty();
                objects(sel)
                    .into_iter()
                    .enumerate()
                    .map(|(k, (_, _, solid, name))| Piece {
                        name,
                        solid,
                        color: PALETTE[k % PALETTE.len()],
                    })
                    .collect()
            }
        };
        if pieces.is_empty() {
            return Err("Nenhum objeto para exportar: importe ou mostre um objeto 3D.".into());
        }
        if oriented && self.print_face != printcheck::PrintFace::Auto {
            let refs: Vec<&Solid> = pieces.iter().map(|p| &p.solid).collect();
            let turned = printcheck::reorient_many(&refs, self.print_face.down(false));
            for (p, s) in pieces.iter_mut().zip(turned) {
                p.solid = s;
            }
        }
        Ok(pieces)
    }

    /// Código que muda quando o resultado a verificar muda (a verificação
    /// guarda o dela para saber se ficou velha).
    pub(crate) fn check_stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        if self.export_scope == ExportScope::Box {
            return self.solid_version;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            self.solid_version,
            self.obj.combined_key,
            self.export_scope as u8,
        )
            .hash(&mut h);
        if self.export_scope == ExportScope::Objects {
            self.obj.selected.hash(&mut h);
        }
        h.finish() | 1
    }
}
