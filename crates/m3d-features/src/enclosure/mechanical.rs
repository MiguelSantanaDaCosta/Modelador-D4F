//! Cálculos dos recursos mecânicos: postes, parafusos, orelhas, reforços e dobradiça.

use super::*;

/// Posições dos postes de canto (centro, em X e Z).
pub(super) fn corner_post_centers(l: &Layout, post_d: f32) -> [(f32, f32); 4] {
    let r = post_d / 2.0;
    [
        (l.cav_min.x + r, l.cav_min.z + r),
        (l.cav_max.x - r, l.cav_min.z + r),
        (l.cav_min.x + r, l.cav_max.z - r),
        (l.cav_max.x - r, l.cav_max.z - r),
    ]
}

/// Vértices (x, z) do reforço de um canto. O vértice do canto fica 0,3 mm
/// dentro da parede *na curva real* da cavidade (que é arredondada quando o raio
/// dos cantos é grande); assim o reforço nunca sai pela parede externa.
pub fn brace_triangle(p: &EncParams, cx: f32, cz: f32, sx: f32, sz: f32, len: f32) -> [Vec2; 3] {
    let ri = (p.corner_r - p.wall).max(0.0);
    // a curva recua ri·(1 − 1/√2) do canto quadrado, ao longo da diagonal
    let k = ri * (1.0 - std::f32::consts::FRAC_1_SQRT_2) - 0.3;
    [
        Vec2::new(cx + sx * k, cz + sz * k),
        Vec2::new(cx + sx * len, cz - sz * 0.4),
        Vec2::new(cx - sx * 0.4, cz + sz * len),
    ]
}

/// Calcula a dobradiça (None se desligada ou se a caixa for estreita demais).
pub fn hinge_geometry(l: &Layout, p: &EncParams) -> Option<HingeGeo> {
    let h = &p.hinge;
    if !h.on {
        return None;
    }
    const LUG_W: f32 = 6.0;
    let width_out = l.out_max.x - l.out_min.x;
    let w = h
        .width
        .min(width_out * 0.5)
        .min(width_out - 2.0 * p.corner_r - 2.0);
    let min_knuckle = 6.0;
    if w < 2.0 * LUG_W + 2.0 * h.gap + min_knuckle {
        return None;
    }
    let xc = (l.out_min.x + l.out_max.x) / 2.0;
    let (x0, x1) = (xc - w / 2.0, xc + w / 2.0);
    let radius = h.pin_d / 2.0 + 1.6;
    let top = l.cav_max.y;
    let axis = (l.out_max.z + radius + h.gap, top + p.lid / 2.0);
    let lugs = [(x0, x0 + LUG_W), (x1 - LUG_W, x1)];
    let bore = LUG_W - 1.2;
    Some(HingeGeo {
        lugs,
        knuckle: (lugs[0].1 + h.gap, lugs[1].0 - h.gap),
        pin: (lugs[0].1 - bore + 0.6, lugs[1].0 + bore - 0.6),
        bore,
        axis,
        radius,
    })
}

/// Reforços de canto: (canto x, canto z, sinal x, sinal z, cateto, altura). O
/// cateto é reduzido para não tocar nos componentes e a altura para não bater
/// na borda da tampa; cantos tomados por componentes ficam sem reforço.
pub fn brace_corners(
    molds: &[PlacedMold],
    l: &Layout,
    p: &EncParams,
) -> Vec<(f32, f32, f32, f32, f32, f32)> {
    let b = &p.braces;
    if !b.on {
        return vec![];
    }
    let cav_h = l.cav_max.y - l.cav_min.y;
    let height = b.height.min(cav_h - p.lip_h - 0.3);
    if height < 1.0 {
        return vec![];
    }
    let top = l.cav_min.y + height;
    let mut out = vec![];
    for (cx, cz, sx, sz) in [
        (l.cav_min.x, l.cav_min.z, 1.0f32, 1.0f32),
        (l.cav_max.x, l.cav_min.z, -1.0, 1.0),
        (l.cav_min.x, l.cav_max.z, 1.0, -1.0),
        (l.cav_max.x, l.cav_max.z, -1.0, -1.0),
    ] {
        let mut len = b.size;
        for m in molds.iter().filter(|m| m.visible) {
            let (lo, hi) = m.body_box();
            if hi.y < l.cav_min.y || lo.y > top {
                continue; // acima ou abaixo do reforço
            }
            // distância (soma dos recuos) do canto ao retângulo do componente
            let dx = if sx > 0.0 { lo.x - cx } else { cx - hi.x }.max(0.0);
            let dz = if sz > 0.0 { lo.z - cz } else { cz - hi.z }.max(0.0);
            len = len.min(dx + dz - 0.4);
        }
        if len >= 2.0 {
            out.push((cx, cz, sx, sz, len, height));
        }
    }
    out
}

/// Centros (lado -1/+1 em X, z) das orelhas de fixação.
pub fn ear_positions(l: &Layout, p: &EncParams) -> Vec<(f32, f32)> {
    let e = &p.ears;
    let zc = (l.out_min.z + l.out_max.z) / 2.0;
    let depth = l.out_max.z - l.out_min.z;
    let margin = e.width / 2.0 + p.corner_r + 1.0;
    let zs: Vec<f32> = match e.layout {
        EarLayout::None => vec![],
        EarLayout::TwoSides => vec![zc],
        // sem espaço para duas abas por lado, cai para uma no meio
        EarLayout::FourCorners if depth < 2.0 * margin + 2.0 => vec![zc],
        EarLayout::FourCorners => vec![l.out_min.z + margin, l.out_max.z - margin],
    };
    let mut out = vec![];
    for side in [-1.0f32, 1.0] {
        for z in &zs {
            out.push((side, *z));
        }
    }
    out
}

/// Algum componente (exceto `skip`) ocupa o volume `lo`..`hi`? Serve para não
/// pôr suportes e postes dentro de outro componente.
pub(super) fn blocked_by_other(
    molds: &[PlacedMold],
    skip: Option<usize>,
    lo: Vec3,
    hi: Vec3,
) -> bool {
    const E: f32 = 0.05;
    molds.iter().enumerate().any(|(j, m)| {
        if Some(j) == skip || !m.visible {
            return false;
        }
        let (blo, bhi) = m.body_box();
        let em_xz = if let Some(c) = m.outline_top().filter(|_| true) {
            // placa com contorno: só ocupa o que está dentro do contorno
            super::contorno::retangulo_toca_poligono(
                &c,
                Vec2::new(lo.x + E, -hi.z + E),
                Vec2::new(hi.x - E, -lo.z - E),
            )
        } else {
            bhi.x > lo.x + E && blo.x < hi.x - E && bhi.z > lo.z + E && blo.z < hi.z - E
        };
        em_xz && bhi.y > lo.y + E && blo.y < hi.y - E
    })
}

/// Diâmetro externo do poste de parafuso para estes parâmetros.
pub fn post_diameter(p: &EncParams) -> f32 {
    hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall
}

/// Posições de todos os parafusos da tampa: cantos (se ligados) e livres.
/// Os livres ficam dentro da cavidade, com o poste inteiro dentro das paredes.
pub fn screw_points(
    molds: &[PlacedMold],
    l: &Layout,
    p: &EncParams,
    post_d: f32,
) -> Vec<(f32, f32)> {
    screw_points_report(molds, l, p, post_d).0
}

/// Como `screw_points`, e informa quantos pontos foram dispensados por
/// caírem dentro de um componente.
pub fn screw_points_report(
    molds: &[PlacedMold],
    l: &Layout,
    p: &EncParams,
    post_d: f32,
) -> (Vec<(f32, f32)>, usize) {
    let mut out: Vec<(f32, f32)> = vec![];
    if p.corner_posts {
        out.extend(corner_post_centers(l, post_d));
    }
    // Com dobradiça, a borda da tampa gira para a frente e bate em postes
    // muito perto da parede de trás: ficam sem parafuso (medido por rotação).
    let hinge_band = post_d / 2.0 + 1.5 * p.lip_h;
    let behind_hinge = |z: f32| p.hinge.on && l.cav_max.z - z < hinge_band;
    out.retain(|pt| !behind_hinge(pt.1));
    let r = post_d / 2.0;
    for [x, z] in &p.lid_screws {
        let fit = |v: f32, lo: f32, hi: f32| {
            if hi - lo > 2.0 * r {
                v.clamp(lo + r, hi - r)
            } else {
                (lo + hi) / 2.0
            }
        };
        let pt = (
            fit(*x, l.cav_min.x, l.cav_max.x),
            fit(*z, l.cav_min.z, l.cav_max.z),
        );
        if !behind_hinge(pt.1)
            && !out
                .iter()
                .any(|o| (o.0 - pt.0).abs() < 0.5 && (o.1 - pt.1).abs() < 0.5)
        {
            out.push(pt);
        }
    }
    // Com contorno de placa, os postes vão para o canto mais próximo do contorno
    let mut contorno_dono: Option<(usize, Vec<Vec2>)> = None;
    if p.follow_outline
        && let Some(c) = super::contorno::contorno_da_caixa(molds)
        // no meio da faixa entre "encostar na placa" e "encostar na parede"
        && let Some(inset) = crate::solid::offset_polygon_com(&c, folga_lateral(p) / 2.0, true)
    {
        for pt in out.iter_mut() {
            *pt = super::contorno::puxar_para_dentro(&inset, pt.0, pt.1);
        }
        out.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5);
        contorno_dono = super::contorno::indice_do_contorno(molds).map(|i| (i, c));
    }
    // Pontos que cairiam dentro de um componente são dispensados.
    let before = out.len();
    out.retain(|(x, z)| {
        let dono = contorno_dono.as_ref().map(|(i, _)| *i);
        // o poste redondo não pode tocar o contorno da placa
        let livre_do_contorno = contorno_dono.as_ref().is_none_or(|(_, c)| {
            super::contorno::distancia_a_borda(c, Vec2::new(*x, -*z)) >= r - 0.02
                && !super::contorno::esta_dentro(c, Vec2::new(*x, -*z))
        });
        livre_do_contorno
            && !blocked_by_other(
                molds,
                dono,
                Vec3::new(x - r, l.cav_min.y, z - r),
                Vec3::new(x + r, l.cav_max.y, z + r),
            )
    });
    let skipped = before - out.len();
    (out, skipped)
}
