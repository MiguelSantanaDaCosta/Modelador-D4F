//! Geração das peças (base e tampa) como formas nas três vistas.

use super::*;

pub struct Gen {
    pub shapes: Vec<(ViewKind, Shape)>,
    pub next_group: u32,
    /// Avisos para o usuário (ex.: suportes dispensados por invadirem componentes).
    pub notes: Vec<String>,
}

impl Gen {
    fn group(&mut self) -> u32 {
        self.next_group += 1;
        self.next_group
    }

    fn push(
        &mut self,
        view: ViewKind,
        geom: Geometry,
        op: Op,
        span: Option<(f32, f32)>,
        group: u32,
    ) {
        let mut s = Shape::new(geom, op);
        s.span = span;
        s.group = group;
        s.auto = true;
        // Folgas de montagem já estão expressas nos parâmetros do gerador.
        s.fit = false;
        self.shapes.push((view, s));
    }

    /// Caixa 3D alinhada aos eixos. Escolhe a vista em que a menor dimensão vira a profundidade.
    fn box3(&mut self, op: Op, lo: Vec3, hi: Vec3, group: u32) {
        let d = hi - lo;
        let axis = if d.x <= d.y && d.x <= d.z {
            0
        } else if d.y <= d.z {
            1
        } else {
            2
        };
        let view = match axis {
            0 => ViewKind::Right,
            1 => ViewKind::Top,
            _ => ViewKind::Front,
        };
        let (a, b) = view_rect(view, lo, hi);
        self.push(
            view,
            Geometry::Rect {
                min: a,
                max: b,
                corner: Corner::default(),
            },
            op,
            Some((lo[axis], hi[axis])),
            group,
        );
    }

    /// Cilindro vertical (eixo Y) desenhado na vista superior.
    /// Cilindro com eixo em X (vista lateral), centrado em (z, y).
    fn cyl_x(&mut self, op: Op, z: f32, y: f32, d: f32, x0: f32, x1: f32, group: u32) {
        self.push(
            ViewKind::Right,
            Geometry::Circle {
                center: Vec2::new(-z, y),
                radius: d / 2.0,
            },
            op,
            Some((x0, x1)),
            group,
        );
    }

    /// Prisma com perfil poligonal em (z, y) extrudado em X.
    fn prism_x(&mut self, op: Op, profile: &[(f32, f32)], x0: f32, x1: f32, group: u32) {
        let mut pts: Vec<Vec2> = profile.iter().map(|(z, y)| Vec2::new(-z, *y)).collect();
        let area: f32 = (0..pts.len())
            .map(|i| pts[i].perp_dot(pts[(i + 1) % pts.len()]))
            .sum();
        if area < 0.0 {
            pts.reverse();
        }
        self.push(
            ViewKind::Right,
            Geometry::Poly {
                corners: vec![Corner::default(); pts.len()],
                pts,
            },
            op,
            Some((x0, x1)),
            group,
        );
    }

    fn cyl_y(&mut self, op: Op, x: f32, z: f32, d: f32, y0: f32, y1: f32, group: u32) {
        self.push(
            ViewKind::Top,
            Geometry::Circle {
                center: Vec2::new(x, -z),
                radius: d / 2.0,
            },
            op,
            Some((y0, y1)),
            group,
        );
    }
}

/// Menor espessura de parede que o arredondamento deve preservar no canto.
pub(super) const MIN_EDGE_WALL: f32 = 1.2;

/// Maior raio de arredondamento do fundo da caixa sem que a curva externa
/// atravesse o canto interno da cavidade: o canto interno fica a (parede, piso)
/// do canto externo e precisa sobrar `MIN_EDGE_WALL` de material na diagonal.
pub fn bottom_edge_limit(wall: f32, floor: f32) -> f32 {
    let (a, b, t) = (wall, floor, MIN_EDGE_WALL.min(wall.min(floor)));
    let s = a + b - t;
    let disc = s * s - (a * a + b * b - t * t);
    let root = if disc >= 0.0 { s + disc.sqrt() } else { s };
    root.max(a.min(b))
}

/// Raios efetivos (fundo da caixa, topo da tampa) para estes parâmetros.
pub fn edge_radii(p: &EncParams, l: &Layout) -> (f32, f32) {
    if p.edge_r < 0.2 {
        return (0.0, 0.0);
    }
    let size = l.out_max - l.out_min;
    // nunca mais que ~45% da menor dimensão externa
    let cap = 0.45 * size.x.min(size.z).min(size.y);
    let bottom = p.edge_r.min(bottom_edge_limit(p.wall, p.floor)).min(cap);
    // o topo da tampa mantém ao menos 0,8 mm de borda na parede da tampa
    let top = p.edge_r.min((p.lid - 0.8).max(0.0)).min(cap);
    (
        if bottom < 0.2 { 0.0 } else { bottom },
        if top < 0.2 { 0.0 } else { top },
    )
}

/// Perfil retangular (no plano da vista) com cantos inferiores de raio `rb` e
/// superiores de raio `rt` (arco ou chanfro), em ordem anti-horária.
pub(super) fn rounded_profile(min: Vec2, max: Vec2, rb: f32, rt: f32, chamfer: bool) -> Geometry {
    use std::f32::consts::{FRAC_PI_2, PI};
    const SEG: usize = 10;
    let mut pts: Vec<Vec2> = vec![];
    // cada canto: centro, raio, ângulo inicial (varre +90°)
    let corners = [
        (Vec2::new(min.x + rb, min.y + rb), rb, PI),
        (Vec2::new(max.x - rb, min.y + rb), rb, PI + FRAC_PI_2),
        (Vec2::new(max.x - rt, max.y - rt), rt, 0.0),
        (Vec2::new(min.x + rt, max.y - rt), rt, FRAC_PI_2),
    ];
    let sharp = [
        Vec2::new(min.x, min.y),
        Vec2::new(max.x, min.y),
        Vec2::new(max.x, max.y),
        Vec2::new(min.x, max.y),
    ];
    for (i, (c, r, a0)) in corners.into_iter().enumerate() {
        if r < 0.05 {
            pts.push(sharp[i]);
        } else if chamfer {
            // dois pontos nas extremidades do arco
            for a in [a0, a0 + FRAC_PI_2] {
                pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
            }
        } else {
            for k in 0..=SEG {
                let a = a0 + FRAC_PI_2 * k as f32 / SEG as f32;
                pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
            }
        }
    }
    Geometry::Poly {
        corners: vec![Corner::default(); pts.len()],
        pts,
    }
}

/// Perfil externo em vista frontal ou lateral com o arredondamento pedido.
pub(super) fn push_profile(
    g: &mut Gen,
    view: ViewKind,
    lo: Vec3,
    hi: Vec3,
    rb: f32,
    rt: f32,
    chamfer: bool,
) {
    let (a, b) = view_rect(view, lo, hi);
    g.push(
        view,
        rounded_profile(a.min(b), a.max(b), rb, rt, chamfer),
        Op::Add,
        None,
        0,
    );
}

pub(super) fn rect_top(lo: Vec3, hi: Vec3, r: f32, chamfer: bool) -> Geometry {
    let (a, b) = view_rect(ViewKind::Top, lo, hi);
    Geometry::Rect {
        min: a,
        max: b,
        corner: Corner {
            size: r.max(0.0),
            chamfer,
        },
    }
}

pub fn generate(
    molds: &[PlacedMold],
    p: &EncParams,
    part: Part,
    next_group: u32,
) -> Result<Gen, String> {
    let l = layout(molds, p)?;
    let mut g = Gen {
        shapes: vec![],
        next_group,
        notes: vec![],
    };
    let inner_r = (p.corner_r - p.wall).max(0.0);
    // contorno real da placa (se houver): a caixa e a tampa o acompanham
    let contorno = if p.follow_outline {
        super::contorno::contorno_da_caixa(molds)
    } else {
        None
    };
    let gx = folga_lateral(p);
    let pilot = hole_diameter(p.screw_mode, p.screw_d);
    let clear = hole_diameter(ScrewMode::Clearance, p.screw_d);
    let post_d = pilot.max(p.screw_d) + 2.0 * p.post_wall;
    let (cav_bot, cav_top) = (l.cav_min.y, l.cav_max.y);

    match part {
        Part::Base => {
            // Casca externa e cavidade (aberta em cima). Fundo arredondado; a
            // borda de cima fica reta para a emenda com a tampa ser limpa.
            let (rb, _) = edge_radii(p, &l);
            push_profile(
                &mut g,
                ViewKind::Front,
                l.out_min,
                l.out_max,
                rb,
                0.0,
                p.edge_chamfer,
            );
            if rb > 0.0 {
                push_profile(
                    &mut g,
                    ViewKind::Right,
                    l.out_min,
                    l.out_max,
                    rb,
                    0.0,
                    p.edge_chamfer,
                );
            }
            g.push(
                ViewKind::Top,
                super::contorno::forma_superior(
                    &contorno,
                    gx + p.wall,
                    l.out_min,
                    l.out_max,
                    p.corner_r,
                    p.edge_chamfer,
                ),
                Op::Add,
                None,
                0,
            );
            g.push(
                ViewKind::Top,
                super::contorno::forma_superior(
                    &contorno,
                    gx,
                    l.cav_min,
                    l.cav_max,
                    inner_r,
                    p.edge_chamfer,
                ),
                Op::Cut,
                Some((cav_bot, cav_top + 1.0)),
                0,
            );
            g.shapes.last_mut().unwrap().1.pre = true; // a cavidade é cavada antes de entrarem postes e suportes

            // Postes de parafuso (cantos e posições livres)
            let (pts, skipped_screws) = screw_points_report(molds, &l, p, post_d);
            if skipped_screws > 0 {
                g.notes.push(format!(
                    "{skipped_screws} parafuso(s) da tampa ignorado(s): ficariam dentro de um componente."
                ));
            }
            for (x, z) in pts {
                let gr = g.group();
                g.cyl_y(Op::Join, x, z, post_d, cav_bot - 0.01, cav_top, gr);
                g.cyl_y(
                    Op::Cut,
                    x,
                    z,
                    pilot,
                    (cav_top - p.pilot_depth).max(cav_bot),
                    cav_top + 1.0,
                    gr,
                );
            }

            // Dobradiça: apoios na parede de trás, com furo cego para o pino
            if let Some(hg) = hinge_geometry(&l, p) {
                let (za, ya) = hg.axis;
                let top = l.cav_max.y;
                let gap = p.hinge.gap;
                let far = za + hg.radius;
                for (i, (x0, x1)) in hg.lugs.iter().enumerate() {
                    let gr = g.group();
                    // pé preso à parede, haste até o eixo e mancal cilíndrico
                    // (redondo para a tampa poder girar sem bater nos cantos)
                    g.prism_x(
                        Op::Join,
                        &[
                            (l.out_max.z - 0.5, top - 8.0),
                            (far, top - 8.0),
                            (far, ya),
                            (za - hg.radius, ya),
                            (za - hg.radius, top),
                            (l.out_max.z - 0.5, top),
                        ],
                        *x0,
                        *x1,
                        gr,
                    );
                    g.cyl_x(Op::Join, za, ya, 2.0 * hg.radius, *x0, *x1, gr);
                    // furo cego a partir da face interna do apoio
                    let (b0, b1) = if i == 0 {
                        (x1 - hg.bore, x1 + 0.01)
                    } else {
                        (x0 - 0.01, x0 + hg.bore)
                    };
                    g.cyl_x(Op::Cut, za, ya, p.hinge.pin_d + 2.0 * gap, b0, b1, gr);
                }
            }

            // Reforços triangulares nos cantos internos
            for (cx, cz, sx, sz, len, height) in brace_corners(molds, &l, p) {
                // Triângulo em (x, z) do mundo -> vista Superior (x, -z).
                let tri = brace_triangle(p, cx, cz, sx, sz, len);
                let mut pts: Vec<Vec2> = tri.iter().map(|q| Vec2::new(q.x, -q.y)).collect();
                let area = (pts[1] - pts[0]).perp_dot(pts[2] - pts[0]);
                if area < 0.0 {
                    pts.reverse();
                }
                let gr = g.group();
                g.push(
                    ViewKind::Top,
                    Geometry::Poly {
                        corners: vec![Corner::default(); pts.len()],
                        pts,
                    },
                    Op::Join,
                    Some((cav_bot - 0.01, cav_bot + height)),
                    gr,
                );
            }

            // Orelhas de fixação na base da caixa
            for (side, z) in ear_positions(&l, p) {
                let e = &p.ears;
                let (x0, x1) = if side < 0.0 {
                    (l.out_min.x - e.len, l.out_min.x + 0.6)
                } else {
                    (l.out_max.x - 0.6, l.out_max.x + e.len)
                };
                let y0 = l.out_min.y;
                let gr = g.group();
                g.push(
                    ViewKind::Top,
                    rect_top(
                        Vec3::new(x0, y0, z - e.width / 2.0),
                        Vec3::new(x1, y0, z + e.width / 2.0),
                        2.0_f32.min(e.width / 3.0),
                        p.edge_chamfer,
                    ),
                    Op::Join,
                    Some((y0 - 0.01, y0 + e.thick)),
                    gr,
                );
                // Raiz da aba: preenche o canto arredondado do fundo, só na altura
                // do piso, para a aba não ficar presa por uma lasca fina.
                let (rb, _) = edge_radii(p, &l);
                let root = rb.max(0.6) + 0.6;
                let (rx0, rx1) = if side < 0.0 {
                    (l.out_min.x - 0.01, l.out_min.x + root)
                } else {
                    (l.out_max.x - root, l.out_max.x + 0.01)
                };
                g.push(
                    ViewKind::Top,
                    rect_top(
                        Vec3::new(rx0, y0, z - e.width / 2.0),
                        Vec3::new(rx1, y0, z + e.width / 2.0),
                        0.0,
                        false,
                    ),
                    Op::Join,
                    Some((y0 - 0.01, y0 + e.thick.min(p.floor))),
                    gr,
                );
                let hx = if side < 0.0 {
                    l.out_min.x - e.len / 2.0 - 0.3
                } else {
                    l.out_max.x + e.len / 2.0 + 0.3
                };
                g.cyl_y(Op::Cut, hx, z, e.hole, y0 - 1.0, y0 + e.thick + 1.0, gr);
            }

            // Suportes sob a placa (furos de fixação) ou bordas de apoio
            let mut skipped_supports = 0usize;
            if p.standoffs {
                for (mi, m) in molds.iter().enumerate().filter(|(_, m)| m.boxed()) {
                    let (blo, bhi) = m.body_box();
                    if blo.y - cav_bot < 0.6 {
                        // Encostado no fundo não precisa de suporte, mas cada
                        // furo marcado ganha um furo piloto cego no piso.
                        let depth = (l.cav_min.y - l.out_min.y - 0.6).min(p.pilot_depth);
                        if depth > 0.4 {
                            for h in m.comp.holes.iter().filter(|h| h.mark) {
                                let w = m.to_world(Vec3::new(h.x, 0.0, h.z));
                                let nominal = (h.diameter - 0.2).max(1.5);
                                let gr = g.group();
                                g.cyl_y(
                                    Op::Cut,
                                    w.x,
                                    w.z,
                                    hole_diameter(p.screw_mode, nominal),
                                    cav_bot - depth,
                                    cav_bot + 0.5,
                                    gr,
                                );
                            }
                        }
                        continue;
                    }
                    if m.comp.holes.iter().any(|h| h.mark) {
                        for h in m.comp.holes.iter().filter(|h| h.mark) {
                            let w = m.to_world(Vec3::new(h.x, 0.0, h.z));
                            let nominal = (h.diameter - 0.2).max(1.5);
                            let pil = hole_diameter(p.screw_mode, nominal);
                            let d = (pil + 2.0 * p.post_wall).max(5.0);
                            // não atravessa outro componente que esteja embaixo
                            if blocked_by_other(
                                molds,
                                Some(mi),
                                Vec3::new(w.x - d / 2.0, cav_bot, w.z - d / 2.0),
                                Vec3::new(w.x + d / 2.0, blo.y, w.z + d / 2.0),
                            ) {
                                skipped_supports += 1;
                                continue;
                            }
                            let gr = g.group();
                            g.cyl_y(Op::Join, w.x, w.z, d, cav_bot - 0.01, blo.y, gr);
                            g.cyl_y(
                                Op::Cut,
                                w.x,
                                w.z,
                                pil,
                                blo.y - p.pilot_depth.min(blo.y - cav_bot),
                                blo.y + 0.5,
                                gr,
                            );
                        }
                    } else if !covered_below(molds, mi) {
                        // Duas nervuras de apoio nas bordas mais longas
                        let (w, dpt) = (bhi.x - blo.x, bhi.z - blo.z);
                        let t = 2.0;
                        let ribs = if w >= dpt {
                            [
                                (
                                    Vec3::new(blo.x, cav_bot - 0.01, blo.z),
                                    Vec3::new(bhi.x, blo.y, blo.z + t),
                                ),
                                (
                                    Vec3::new(blo.x, cav_bot - 0.01, bhi.z - t),
                                    Vec3::new(bhi.x, blo.y, bhi.z),
                                ),
                            ]
                        } else {
                            [
                                (
                                    Vec3::new(blo.x, cav_bot - 0.01, blo.z),
                                    Vec3::new(blo.x + t, blo.y, bhi.z),
                                ),
                                (
                                    Vec3::new(bhi.x - t, cav_bot - 0.01, blo.z),
                                    Vec3::new(bhi.x, blo.y, bhi.z),
                                ),
                            ]
                        };
                        let gr = g.group();
                        for (lo, hi) in ribs {
                            // nervura que cairia dentro de outro componente é dispensada
                            if blocked_by_other(molds, Some(mi), lo, hi) {
                                skipped_supports += 1;
                                continue;
                            }
                            g.box3(Op::Join, lo, hi, gr);
                        }
                    }
                }
            }

            if skipped_supports > 0 {
                g.notes.push(format!(
                    "{skipped_supports} suporte(s) dispensado(s): ficariam dentro de outro componente."
                ));
            }

            // Recortes de conectores nas paredes laterais e no fundo
            if p.cutouts {
                for c in cutouts(molds, &l, p) {
                    match c.wall {
                        Wall::Side(axis, neg) => {
                            let span = if neg {
                                (l.out_min[axis] - 1.0, l.cav_min[axis] + 0.5)
                            } else {
                                (l.cav_max[axis] - 0.5, l.out_max[axis] + 1.0)
                            };
                            let gr = g.group();
                            g.push(c.view, c.geom, Op::Cut, Some(span), gr);
                        }
                        Wall::Bottom => {
                            let span = (l.out_min.y - 1.0, l.cav_min.y + 0.5);
                            let gr = g.group();
                            g.push(c.view, c.geom, Op::Cut, Some(span), gr);
                        }
                        Wall::Top => {}
                    }
                }
            }

            // Rebaixos para os ressaltos/ganchos da tampa
            if p.snap != SnapKind::None {
                let depth = p.snap_prot + 0.4;
                for (axis, neg, along, c) in snap_positions(&l, p) {
                    let yc = snap_y(&l, p);
                    let (lo, hi) = snap_box(
                        axis,
                        neg,
                        along,
                        c,
                        yc,
                        p.snap_w + 0.6,
                        1.4 + 0.8,
                        l_wall_face(&l, axis, neg),
                        -depth,
                        0.2,
                    );
                    let gr = g.group();
                    g.box3(Op::Cut, lo, hi, gr);
                }
            }
        }
        Part::Lid => {
            let top = cav_top;
            // Placa da tampa: topo arredondado, base reta (emenda com a caixa)
            let (_, rt) = edge_radii(p, &l);
            let (plo, phi) = (
                Vec3::new(l.out_min.x, top, l.out_min.z),
                Vec3::new(l.out_max.x, top + p.lid, l.out_max.z),
            );
            push_profile(&mut g, ViewKind::Front, plo, phi, 0.0, rt, p.edge_chamfer);
            if rt > 0.0 {
                push_profile(&mut g, ViewKind::Right, plo, phi, 0.0, rt, p.edge_chamfer);
            }
            g.push(
                ViewKind::Top,
                super::contorno::forma_superior(
                    &contorno,
                    gx + p.wall,
                    l.out_min,
                    l.out_max,
                    p.corner_r,
                    p.edge_chamfer,
                ),
                Op::Add,
                None,
                0,
            );

            // Dobradiça: ponte, nó e pino na parede de trás da tampa
            if let Some(hg) = hinge_geometry(&l, p) {
                let (za, ya) = hg.axis;
                let gr = g.group();
                g.box3(
                    Op::Join,
                    Vec3::new(hg.knuckle.0, top, l.out_max.z - 0.5),
                    Vec3::new(hg.knuckle.1, top + p.lid, za),
                    gr,
                );
                g.cyl_x(
                    Op::Join,
                    za,
                    ya,
                    2.0 * hg.radius,
                    hg.knuckle.0,
                    hg.knuckle.1,
                    gr,
                );
                g.cyl_x(Op::Join, za, ya, p.hinge.pin_d, hg.pin.0, hg.pin.1, gr);
            }

            // Borda (lip): anel que entra na cavidade
            let lip_lo = Vec3::new(l.cav_min.x + p.fit, top, l.cav_min.z + p.fit);
            let lip_hi = Vec3::new(l.cav_max.x - p.fit, top, l.cav_max.z - p.fit);
            let lip_r = (inner_r - p.fit).max(0.0);
            g.push(
                ViewKind::Top,
                super::contorno::forma_superior(
                    &contorno,
                    gx - p.fit,
                    lip_lo,
                    lip_hi,
                    lip_r,
                    p.edge_chamfer,
                ),
                Op::Join,
                Some((top - p.lip_h, top + 0.01)),
                0,
            );
            let in_lo = lip_lo + Vec3::new(p.lip_w, 0.0, p.lip_w);
            let in_hi = lip_hi - Vec3::new(p.lip_w, 0.0, p.lip_w);
            g.push(
                ViewKind::Top,
                super::contorno::forma_superior(
                    &contorno,
                    gx - p.fit - p.lip_w,
                    in_lo,
                    in_hi,
                    (lip_r - p.lip_w).max(0.0),
                    p.edge_chamfer,
                ),
                Op::Cut,
                Some((top - p.lip_h - 1.0, top)),
                0,
            );

            // Furos dos parafusos e folga da borda nos postes
            for (x, z) in screw_points(molds, &l, p, post_d) {
                let gr = g.group();
                g.cyl_y(Op::Cut, x, z, post_d + 0.8, top - p.lip_h - 1.0, top, gr);
                g.cyl_y(Op::Cut, x, z, clear, top - 0.5, top + p.lid + 1.0, gr);
                let head_d = p.screw_d * 1.9;
                let head_h = p.screw_d * 0.6;
                if p.lid >= head_h + 0.8 {
                    g.cyl_y(
                        Op::Cut,
                        x,
                        z,
                        head_d,
                        top + p.lid - head_h,
                        top + p.lid + 1.0,
                        gr,
                    );
                }
            }

            // Recortes na tampa (conectores voltados para cima, ex.: janela do display)
            if p.cutouts {
                for c in cutouts(molds, &l, p) {
                    if c.wall == Wall::Top {
                        let span = (top - 0.5, top + p.lid + 1.0);
                        let gr = g.group();
                        g.push(c.view, c.geom, Op::Cut, Some(span), gr);
                    }
                }
            }

            // Ressaltos / ganchos
            if p.snap != SnapKind::None {
                for (axis, neg, along, c) in snap_positions(&l, p) {
                    let yc = snap_y(&l, p);
                    let outer = if neg { lip_lo[axis] } else { lip_hi[axis] };
                    let barb_h = 1.4;
                    let gr = g.group();
                    let (lo, hi) = snap_box(
                        axis,
                        neg,
                        along,
                        c,
                        yc,
                        p.snap_w,
                        barb_h,
                        outer,
                        p.snap_prot,
                        0.3,
                    );
                    g.box3(Op::Join, lo, hi, gr);
                    if p.snap == SnapKind::Hook {
                        // fendas dos dois lados do ressalto soltam uma língua flexível
                        let sw = 0.8;
                        for side in [-1.0f32, 1.0] {
                            let off = p.snap_w / 2.0 + 0.5 + sw / 2.0;
                            let (a0, a1) = (c + side * off - sw / 2.0, c + side * off + sw / 2.0);
                            // a borda ocupa [outer, outer+lip_w] no lado negativo e [outer-lip_w, outer] no positivo
                            let (w0, w1) = if neg {
                                (outer - 0.3, outer + p.lip_w + 0.3)
                            } else {
                                (outer - p.lip_w - 0.3, outer + 0.3)
                            };
                            let (mut slo, mut shi) = (Vec3::ZERO, Vec3::ZERO);
                            slo[axis] = w0;
                            shi[axis] = w1;
                            slo[along] = a0;
                            shi[along] = a1;
                            slo.y = top - p.lip_h - 1.0;
                            shi.y = top - 1.2;
                            let gr = g.group();
                            g.box3(Op::Cut, slo, shi, gr);
                        }
                    }
                }
            }
        }
    }
    Ok(g)
}
