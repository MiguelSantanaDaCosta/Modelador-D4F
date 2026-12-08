//! Medidas da caixa calculadas a partir dos componentes.

use super::*;

/// Medidas derivadas da caixa (úteis para mostrar na interface e nos testes).
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub cav_min: Vec3,
    pub cav_max: Vec3,
    pub out_min: Vec3,
    pub out_max: Vec3,
}

/// Folga lateral entre os componentes e a parede em X (e ao redor do contorno):
/// com postes de canto, cabe o poste.
pub fn folga_lateral(p: &EncParams) -> f32 {
    let post_d = hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall;
    if p.corner_posts {
        p.gap.max(post_d + p.fit)
    } else {
        p.gap
    }
}

pub fn layout(molds: &[PlacedMold], p: &EncParams) -> Result<Layout, String> {
    if [p.wall, p.floor, p.lid, p.lip_w, p.lip_h, p.screw_d]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
        || [p.gap, p.gap_top, p.standoff_h, p.fit]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
    {
        return Err("Dimensões inválidas para a caixa.".into());
    }
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut any = false;
    for m in molds.iter().filter(|m| m.boxed()) {
        let (a, b) = m.body_box();
        lo = lo.min(a);
        hi = hi.max(b);
        any = true;
    }
    if !any {
        return Err(if molds.iter().any(|m| m.visible) {
            "Marque ao menos um componente como \"Na caixa\" (árvore de recursos) para gerar a caixa."
                .into()
        } else {
            "Adicione componentes (aba Moldes ou Fritzing) antes de gerar a caixa".into()
        });
    }
    // Reservar espaço para os postes fora da projeção dos componentes.
    let post_d = hole_diameter(p.screw_mode, p.screw_d).max(p.screw_d) + 2.0 * p.post_wall;
    let gap_x = if p.corner_posts {
        p.gap.max(post_d + p.fit)
    } else {
        p.gap
    };
    let cav_min = Vec3::new(lo.x - gap_x, lo.y - p.standoff_h, lo.z - p.gap);
    let cav_max = Vec3::new(hi.x + gap_x, hi.y + p.gap_top, hi.z + p.gap);
    let out_min = Vec3::new(cav_min.x - p.wall, cav_min.y - p.floor, cav_min.z - p.wall);
    let out_max = Vec3::new(cav_max.x + p.wall, cav_max.y, cav_max.z + p.wall);
    if (cav_max.x - cav_min.x).min(cav_max.z - cav_min.z) <= 2.0 * (p.fit + p.lip_w) {
        return Err("A borda da tampa é grande demais para a cavidade.".into());
    }
    Ok(Layout {
        cav_min,
        cav_max,
        out_min,
        out_max,
    })
}
