//! Aberturas nas paredes (portas dos componentes) e encaixes da tampa.

use super::*;

#[derive(PartialEq, Clone, Copy, Debug)]
pub(super) enum Wall {
    /// (eixo 0=x ou 2=z, lado negativo?)
    Side(usize, bool),
    Bottom,
    Top,
}

pub(super) struct Cutout {
    pub(super) wall: Wall,
    pub(super) view: ViewKind,
    pub(super) geom: Geometry,
}

/// Vista em que a face da parede aparece de frente.
pub(super) fn wall_view(wall: Wall) -> ViewKind {
    match wall {
        Wall::Side(0, _) => ViewKind::Right,
        Wall::Side(_, _) => ViewKind::Front,
        Wall::Top | Wall::Bottom => ViewKind::Top,
    }
}

/// Peça embaixo cobrindo a maior parte da pegada (ex.: componente sobre a PCB).
pub(super) fn covered_below(molds: &[PlacedMold], i: usize) -> bool {
    let (alo, ahi) = molds[i].body_box();
    let area = ((ahi.x - alo.x) * (ahi.z - alo.z)).max(1e-3);
    molds.iter().enumerate().any(|(j, m)| {
        if j == i || !m.visible {
            return false;
        }
        let (blo, bhi) = m.body_box();
        if (bhi.y - alo.y).abs() > 0.6 {
            return false;
        }
        let ox = (ahi.x.min(bhi.x) - alo.x.max(blo.x)).max(0.0);
        let oz = (ahi.z.min(bhi.z) - alo.z.max(blo.z)).max(0.0);
        ox * oz > 0.5 * area
    })
}

pub(super) fn cutouts(molds: &[PlacedMold], l: &Layout, p: &EncParams) -> Vec<Cutout> {
    let mg = p.cutout_margin;
    let mut out = vec![];
    for m in molds.iter().filter(|m| m.boxed()) {
        for c in m.comp.connectors.iter().filter(|c| c.mark) {
            let (lo, hi) = m.world_box(c.min, c.max);
            let d = m.world_dir(c.face.dir());
            let wall = if d.x.abs() > 0.5 {
                Wall::Side(0, d.x < 0.0)
            } else if d.z.abs() > 0.5 {
                Wall::Side(2, d.z < 0.0)
            } else if d.y > 0.0 {
                Wall::Top
            } else {
                Wall::Bottom
            };
            let view = wall_view(wall);
            let (a, b) = view_rect(view, lo, hi);
            let center = (a + b) / 2.0;
            let size = (b - a).abs() + Vec2::splat(2.0 * mg);
            let kind = ports::resolve_connector(c.kind, &c.name);
            out.push(Cutout {
                wall,
                view,
                geom: ports::profile(kind, center, size.x, size.y),
            });
        }
        // Peças de parede (USB, jack...) sem conectores: abertura na parede mais próxima.
        // Com um perfil conhecido, usa a medida nominal da saída em vez do corpo inteiro.
        if m.comp.port && m.comp.connectors.is_empty() {
            let (lo, hi) = m.body_box();
            let c = (lo + hi) / 2.0;
            let dists = [
                (c.x - l.cav_min.x, Wall::Side(0, true)),
                (l.cav_max.x - c.x, Wall::Side(0, false)),
                (c.z - l.cav_min.z, Wall::Side(2, true)),
                (l.cav_max.z - c.z, Wall::Side(2, false)),
            ];
            let wall = dists.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            let view = wall_view(wall);
            let (a, b) = view_rect(view, lo, hi);
            let center = (a + b) / 2.0;
            let body = (b - a).abs();
            let kind = ports::resolve_component(m.comp.port_kind, &m.comp.name);
            let (w, h) = if kind == PortKind::Generic {
                (body.x, body.y)
            } else {
                kind.nominal_size()
            };
            out.push(Cutout {
                wall,
                view,
                geom: ports::profile(kind, center, w + 2.0 * mg, h + 2.0 * mg),
            });
        }
    }
    out
}

/// (eixo da parede, lado negativo?, eixo ao longo da parede, centro ao longo)
pub(super) fn snap_positions(l: &Layout, p: &EncParams) -> Vec<(usize, bool, usize, f32)> {
    let (lx, lz) = (l.cav_max.x - l.cav_min.x, l.cav_max.z - l.cav_min.z);
    // paredes paralelas ao lado mais longo
    let (axis, along, len, start) = if lx >= lz {
        (2, 0, lx, l.cav_min.x)
    } else {
        (0, 2, lz, l.cav_min.z)
    };
    let n = p.snap_per_side.max(1);
    let mut out = vec![];
    for neg in [true, false] {
        for i in 0..n {
            let c = start + len * (i as f32 + 1.0) / (n as f32 + 1.0);
            out.push((axis, neg, along, c));
        }
    }
    out
}

pub(super) fn snap_y(l: &Layout, p: &EncParams) -> f32 {
    match p.snap {
        SnapKind::Hook => l.cav_max.y - p.lip_h + 0.9,
        _ => l.cav_max.y - p.lip_h * 0.5,
    }
}

pub(super) fn l_wall_face(l: &Layout, axis: usize, neg: bool) -> f32 {
    if neg {
        l.cav_min[axis]
    } else {
        l.cav_max[axis]
    }
}

/// Caixa junto a uma parede: `base` é a face, `dir_mm` o quanto avança para fora
/// (positivo = para fora da cavidade, negativo = para dentro da parede) e `back` o recuo para o lado oposto.
pub(super) fn snap_box(
    axis: usize,
    neg: bool,
    along: usize,
    c: f32,
    yc: f32,
    w: f32,
    h: f32,
    base: f32,
    dir_mm: f32,
    back: f32,
) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::ZERO, Vec3::ZERO);
    // para fora da cavidade em direção à parede: sinal -1 no lado negativo, +1 no positivo
    let sgn = if neg { -1.0 } else { 1.0 };
    let (a, b) = if dir_mm >= 0.0 {
        // ressalto na borda da tampa: sai da borda para fora
        (base - sgn * back, base + sgn * dir_mm)
    } else {
        // rebaixo na parede: afunda na parede
        (base + sgn * dir_mm.abs(), base - sgn * back)
    };
    lo[axis] = a.min(b);
    hi[axis] = a.max(b);
    lo[along] = c - w / 2.0;
    hi[along] = c + w / 2.0;
    lo.y = yc - h / 2.0;
    hi.y = yc + h / 2.0;
    (lo, hi)
}

// ------------------------------------------------------------------ recursos avulsos
