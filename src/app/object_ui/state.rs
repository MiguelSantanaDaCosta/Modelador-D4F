//! Estado dos objetos 3D importados e da combinação deles com a caixa, com as
//! regras de invalidação dos caches juntas, num lugar só.

use super::ObjDrag;
use crate::combine::Combined;
use crate::objects::Object3D;
use crate::solid::Solid;
use glam::Vec3;
use std::hash::{Hash, Hasher};

/// Importação de FCStd em andamento em segundo plano.
pub(crate) struct FcJob {
    pub(crate) job: crate::jobs::Job<crate::fcstd::FcRead>,
    pub(crate) path: String,
    pub(crate) tol: f32,
}

pub(crate) struct ObjectsState {
    /// Importação de FCStd rodando fora da thread da interface.
    pub(crate) fc_job: Option<FcJob>,
    pub(crate) list: Vec<Object3D>,
    pub(crate) selected: Vec<u32>,
    pub(crate) next_id: u32,
    /// Caminho digitado no campo de importação.
    pub(crate) path: String,
    /// Tolerância (mm) da malha ao importar FCStd: menor = mais fina.
    pub(crate) fc_tol: f32,
    /// Deslocamento digitado para mover o conjunto.
    pub(crate) move_by: Vec3,
    /// Profundidade dos furos feitos em objetos (0 = passante).
    pub(crate) cut_depth: f32,
    pub(crate) plane_axis: usize,
    pub(crate) plane_at: f32,
    pub(crate) plane_flip: bool,
    pub(crate) scale_pct: f32,
    pub(crate) drag: Option<ObjDrag>,
    /// Objeto, ponto e normal (mundo) sob o mouse com o Corte 3D, para a pré-visualização.
    pub(crate) hover_cut: Option<(u32, Vec3, Vec3)>,
    /// Onde a caixa (com seus componentes) está no mundo, em mm.
    pub(crate) box_offset: Vec3,
    /// Arrastar a caixa pelo 3D em vez de selecionar.
    pub(crate) move_box: bool,
    /// Resultado da combinação caixa × objetos.
    pub(crate) combined: Combined,
    /// Código do estado em que `combined` foi calculado (0 = nada a combinar).
    pub(crate) combined_key: u64,
    /// Durante o arrasto a combinação exata é adiada (prévia simplificada).
    pub(crate) combined_stale: bool,
    pub(crate) stale_box: Option<Solid>,
}

impl ObjectsState {
    pub(crate) fn new() -> Self {
        ObjectsState {
            fc_job: None,
            list: vec![],
            selected: vec![],
            next_id: 0,
            path: String::new(),
            fc_tol: 0.1,
            move_by: Vec3::ZERO,
            cut_depth: 0.0,
            plane_axis: 1,
            plane_at: 0.0,
            plane_flip: false,
            scale_pct: 100.0,
            drag: None,
            hover_cut: None,
            box_offset: Vec3::ZERO,
            move_box: false,
            combined: Combined::default(),
            combined_key: 0,
            combined_stale: false,
            stale_box: None,
        }
    }

    fn hash_transform(o: &Object3D, h: &mut impl Hasher) {
        for f in o
            .pos
            .to_array()
            .into_iter()
            .chain(o.rot.to_array())
            .chain(o.scale.to_array())
        {
            f.to_bits().hash(h);
        }
    }

    /// Muda quando algo que aparece no 3D muda (para refazer a imagem).
    pub(crate) fn visual_hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for o in &self.list {
            (o.id, o.visible, self.selected.contains(&o.id), o.ops.len()).hash(&mut h);
            o.mesh
                .as_ref()
                .map(|m| (m.tris.len(), m.verts.len()))
                .hash(&mut h);
            Self::hash_transform(o, &mut h);
            serde_json::to_string(&o.ops)
                .unwrap_or_default()
                .hash(&mut h);
        }
        h.finish()
    }

    /// Código do que alimenta a combinação: sólido da caixa, posição dela e
    /// objetos (posição, modo, operações). Zero quando não há nada a combinar.
    pub(crate) fn combine_hash(&self, solid_version: u64) -> u64 {
        if self.list.is_empty() && self.box_offset == Vec3::ZERO {
            return 0;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        solid_version.hash(&mut h);
        for f in self.box_offset.to_array() {
            f.to_bits().hash(&mut h);
        }
        for o in &self.list {
            (o.id, o.visible, o.box_mode).hash(&mut h);
            Self::hash_transform(o, &mut h);
            serde_json::to_string(&o.ops)
                .unwrap_or_default()
                .hash(&mut h);
        }
        h.finish() | 1
    }

    /// Algo está sendo arrastado (objeto ou a própria caixa)?
    pub(crate) fn dragging(&self, box_drag: bool) -> bool {
        self.drag.is_some() || box_drag
    }

    /// Entra na prévia simplificada: descarta o resultado exato e, se a caixa
    /// está deslocada, guarda uma cópia dela já deslocada para desenhar.
    pub(crate) fn defer(&mut self, box_solid: Option<&Solid>) {
        self.combined.box_shown = None;
        self.combined.cut_objects.clear();
        self.combined.merged.clear();
        let off = self.box_offset;
        self.stale_box = match box_solid {
            Some(s) if off != Vec3::ZERO => Some(Solid {
                verts: s.verts.iter().map(|v| *v + off).collect(),
                tris: s.tris.clone(),
                edges: s.edges.clone(),
            }),
            _ => None,
        };
        self.combined_stale = true;
    }

    /// Sai da prévia e registra o estado que será calculado agora.
    pub(crate) fn settle(&mut self, key: u64) {
        self.combined_stale = false;
        self.stale_box = None;
        self.combined_key = key;
        self.combined = Combined::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::{Object3D, parse_obj, recenter};

    fn objeto() -> Object3D {
        let mut m = parse_obj(
            "v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nv 0 1 0\nv 1 1 0\nv 1 1 1\nv 0 1 1\n\
             f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n",
        )
        .unwrap();
        recenter(&mut m);
        Object3D::new(1, "c", "c.obj", m)
    }

    #[test]
    fn sem_objetos_e_caixa_parada_nao_ha_o_que_combinar() {
        let mut s = ObjectsState::new();
        assert_eq!(s.combine_hash(7), 0);
        s.box_offset = Vec3::X;
        assert_ne!(s.combine_hash(7), 0, "caixa deslocada passa a contar");
    }

    #[test]
    fn combinacao_muda_com_solido_posicao_modo_e_operacoes() {
        let mut s = ObjectsState::new();
        s.list.push(objeto());
        let base = s.combine_hash(1);
        assert_ne!(base, 0);
        assert_eq!(base, s.combine_hash(1), "estável enquanto nada muda");
        assert_ne!(base, s.combine_hash(2), "sólido novo");
        s.list[0].pos.x += 1.0;
        let moved = s.combine_hash(1);
        assert_ne!(base, moved, "objeto movido");
        s.list[0].box_mode = crate::combine::BoxMode::Fuse;
        assert_ne!(moved, s.combine_hash(1), "outro modo");
        // a seleção não altera a combinação, mas altera o desenho
        let comb = s.combine_hash(1);
        let vis = s.visual_hash();
        s.selected.push(1);
        assert_eq!(comb, s.combine_hash(1));
        assert_ne!(vis, s.visual_hash());
    }

    #[test]
    fn adiar_guarda_caixa_deslocada_e_acomodar_limpa() {
        let mut s = ObjectsState::new();
        s.box_offset = Vec3::new(5.0, 0.0, 0.0);
        let caixa = objeto().to_solid().unwrap();
        s.defer(Some(&caixa));
        assert!(s.combined_stale);
        let d = s.stale_box.as_ref().unwrap();
        assert!((d.verts[0].x - caixa.verts[0].x - 5.0).abs() < 1e-5);
        s.settle(42);
        assert!(!s.combined_stale && s.stale_box.is_none());
        assert_eq!(s.combined_key, 42);
        assert!(s.dragging(true) && !s.dragging(false));
    }
}
