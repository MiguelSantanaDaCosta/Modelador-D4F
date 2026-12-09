//! Snap de objeto, como no AutoCAD: ponto final, médio, centro, quadrante,
//! interseção, perpendicular e "mais próximo". O ponto escolhido vem com o
//! tipo, para a vista desenhar o marcador certo.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SnapKind {
    End,
    Mid,
    Center,
    Quad,
    Inter,
    Perp,
    Near,
}

impl SnapKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            SnapKind::End => "Ponto final",
            SnapKind::Mid => "Ponto médio",
            SnapKind::Center => "Centro",
            SnapKind::Quad => "Quadrante",
            SnapKind::Inter => "Interseção",
            SnapKind::Perp => "Perpendicular",
            SnapKind::Near => "Mais próximo",
        }
    }
}

/// Ponto sob o mouse depois do snap; `kind` é `None` quando caiu na grade.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SnapHit {
    pub(crate) p: Vec2,
    pub(crate) kind: Option<SnapKind>,
}

/// Raio de captura do snap, em pixels.
const RAIO: f32 = 10.0;

/// Interseção própria de dois segmentos (fora das pontas, que já são snap).
pub(crate) fn intersecao(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> Option<Vec2> {
    let (r, s) = (a.1 - a.0, b.1 - b.0);
    let den = r.perp_dot(s);
    if den.abs() < 1e-9 {
        return None;
    }
    let q = b.0 - a.0;
    let t = q.perp_dot(s) / den;
    let u = q.perp_dot(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a.0 + r * t)
}

fn contorno(pts: &[Vec2], out: &mut Vec<(Vec2, Vec2)>) {
    for i in 0..pts.len() {
        out.push((pts[i], pts[(i + 1) % pts.len()]));
    }
}

impl App {
    /// Ponto de partida do que está sendo desenhado nesta vista (para a perpendicular).
    fn ponto_base(&self, kind: ViewKind) -> Option<Vec2> {
        if let Some((k, p)) = self.draft
            && k == kind
        {
            return Some(p);
        }
        match &self.poly {
            Some((k, pts)) if *k == kind => pts.last().copied(),
            _ => None,
        }
    }

    pub(crate) fn snap_hit(&self, kind: ViewKind, rect: Rect, vw: View2D, screen: Pos2) -> SnapHit {
        let w = to_world(rect, vw, screen);
        let grade = |s: &App| SnapHit {
            p: s.snap_pt(w),
            kind: None,
        };
        if !self.obj_snap {
            return grade(self);
        }
        // (distância em pixels + viés de prioridade, ponto, tipo)
        let mut best: Option<(f32, Vec2, SnapKind)> = None;
        let mut consider = |p: Vec2, k: SnapKind, bias: f32| {
            let d = to_screen(rect, vw, p).distance(screen) + bias;
            if d < RAIO && best.is_none_or(|b| d < b.0) {
                best = Some((d, p, k));
            }
        };
        // A forma cuja alça está sendo arrastada não serve de alvo do próprio
        // snap: senão o canto "gruda" na posição antiga e a forma fica atrás do mouse.
        let editing = self
            .drag_handle
            .filter(|(k, _, _)| *k == kind)
            .map(|(_, i, _)| i);
        let mut segs: Vec<(Vec2, Vec2)> = vec![];
        for (si, s) in self.sk.view(kind).iter().enumerate() {
            if editing == Some(si) || !self.sk.is_visible(s) {
                continue;
            }
            match &s.geom {
                Geometry::Rect { min, max, .. } => {
                    let c = [*min, Vec2::new(max.x, min.y), *max, Vec2::new(min.x, max.y)];
                    for p in c {
                        consider(p, SnapKind::End, 0.0);
                    }
                    consider((*min + *max) / 2.0, SnapKind::Center, 0.0);
                    contorno(&c, &mut segs);
                    for (a, b) in segs.iter().rev().take(4) {
                        consider((*a + *b) / 2.0, SnapKind::Mid, 1.0);
                    }
                }
                Geometry::Circle { center, radius } => {
                    consider(*center, SnapKind::Center, 0.0);
                    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                        consider(*center + d * *radius, SnapKind::Quad, 0.5);
                    }
                }
                Geometry::Slot {
                    center,
                    length,
                    width,
                    angle,
                } => {
                    consider(*center, SnapKind::Center, 0.0);
                    let dir = Vec2::new(angle.cos(), angle.sin());
                    let half = (length.abs() - width.abs()).max(0.0) / 2.0;
                    let tip = length.abs() / 2.0;
                    for d in [-dir, dir] {
                        consider(*center + d * half, SnapKind::Center, 0.0);
                        consider(*center + d * tip, SnapKind::End, 0.0);
                    }
                }
                Geometry::Poly { pts, .. } => {
                    pts.iter().for_each(|p| consider(*p, SnapKind::End, 0.0));
                    let n0 = segs.len();
                    contorno(pts, &mut segs);
                    for (a, b) in &segs[n0..] {
                        consider((*a + *b) / 2.0, SnapKind::Mid, 1.0);
                    }
                }
            }
        }
        for m in self.molds.iter().filter(|m| m.visible) {
            let (lo, hi) = m.body_box();
            let (a, b) = view_rect(kind, lo, hi);
            let c = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
            for p in c {
                consider(p, SnapKind::End, 0.0);
            }
            contorno(&c, &mut segs);
            for conn in &m.comp.connectors {
                let (clo, chi) = m.world_box(conn.min, conn.max);
                let (a, b) = view_rect(kind, clo, chi);
                for p in [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)] {
                    consider(p, SnapKind::End, 0.0);
                }
                consider((a + b) / 2.0, SnapKind::Center, 0.0);
            }
            if kind == ViewKind::Top {
                for h in &m.comp.holes {
                    consider(
                        view_point(kind, m.to_world(Vec3::new(h.x, 0.0, h.z))),
                        SnapKind::Center,
                        0.0,
                    );
                }
            }
        }
        // Linhas-guia avulsas: pontas, meio e qualquer ponto do segmento.
        for (a, b) in self.guides.view(kind) {
            consider(*a, SnapKind::End, 0.0);
            consider(*b, SnapKind::End, 0.0);
            consider((*a + *b) / 2.0, SnapKind::Mid, 1.0);
            consider(
                projections::nearest_on_segment(*a, *b, w),
                SnapKind::Near,
                2.0,
            );
            segs.push((*a, *b));
        }
        // Linhas-guia das outras vistas: qualquer ponto da borda serve de snap.
        for (_, _, (a, b)) in self.projections(kind) {
            consider(
                projections::nearest_edge_point(a, b, w),
                SnapKind::Near,
                2.0,
            );
            contorno(&[a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)], &mut segs);
        }
        // Só os segmentos perto do mouse entram nas contas de interseção e perpendicular.
        let perto = |s: &(Vec2, Vec2)| {
            projections::nearest_on_segment(s.0, s.1, w).distance(w) * vw.zoom < 3.0 * RAIO
        };
        let perto_segs: Vec<(Vec2, Vec2)> = segs.iter().copied().filter(perto).take(40).collect();
        for (i, a) in perto_segs.iter().enumerate() {
            for b in &perto_segs[i + 1..] {
                if let Some(p) = intersecao(*a, *b) {
                    consider(p, SnapKind::Inter, 0.0);
                }
            }
        }
        if let Some(base) = self.ponto_base(kind) {
            for (a, b) in &perto_segs {
                let ab = *b - *a;
                let t = (base - *a).dot(ab) / ab.length_squared().max(1e-12);
                if (0.0..=1.0).contains(&t) {
                    consider(*a + ab * t, SnapKind::Perp, 2.0);
                }
            }
        }
        match best {
            Some((_, p, k)) => SnapHit { p, kind: Some(k) },
            None => grade(self),
        }
    }
}

/// Desenha o marcador do tipo de snap (símbolos do AutoCAD) com o nome ao lado.
pub(crate) fn desenhar_marcador(painter: &egui::Painter, c: Pos2, kind: Option<SnapKind>) {
    let cor = Color32::from_rgb(255, 235, 60);
    let st = Stroke::new(1.6, cor);
    let r = 5.5;
    match kind {
        None => {
            painter.rect_stroke(
                Rect::from_center_size(c, egui::vec2(7.0, 7.0)),
                0.0,
                Stroke::new(1.0, Color32::from_rgb(255, 255, 120)),
                StrokeKind::Middle,
            );
            return;
        }
        Some(SnapKind::End) => {
            painter.rect_stroke(
                Rect::from_center_size(c, egui::vec2(2.0 * r, 2.0 * r)),
                0.0,
                st,
                StrokeKind::Middle,
            );
        }
        Some(SnapKind::Mid) => {
            painter.add(egui::Shape::closed_line(
                vec![
                    c + egui::vec2(0.0, -r),
                    c + egui::vec2(r, r * 0.8),
                    c + egui::vec2(-r, r * 0.8),
                ],
                st,
            ));
        }
        Some(SnapKind::Center) => {
            painter.circle_stroke(c, r, st);
        }
        Some(SnapKind::Quad) => {
            painter.add(egui::Shape::closed_line(
                vec![
                    c + egui::vec2(0.0, -r),
                    c + egui::vec2(r, 0.0),
                    c + egui::vec2(0.0, r),
                    c + egui::vec2(-r, 0.0),
                ],
                st,
            ));
        }
        Some(SnapKind::Inter) => {
            painter.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], st);
            painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], st);
        }
        Some(SnapKind::Perp) => {
            painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, r)], st);
            painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(-r, -r)], st);
            painter.line_segment([c + egui::vec2(-r, 0.0), c + egui::vec2(0.0, 0.0)], st);
            painter.line_segment([c + egui::vec2(0.0, 0.0), c + egui::vec2(0.0, r)], st);
        }
        Some(SnapKind::Near) => {
            painter.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, -r)], st);
            painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, r)], st);
            painter.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], st);
            painter.line_segment([c + egui::vec2(r, -r), c + egui::vec2(-r, r)], st);
        }
    }
    if let Some(k) = kind {
        painter.text(
            c + egui::vec2(10.0, -14.0),
            Align2::LEFT_BOTTOM,
            k.label(),
            FontId::proportional(super::tema::TEXTO_MIN_PX),
            cor,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersecao_so_dentro_dos_segmentos() {
        let a = (Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        let b = (Vec2::new(0.0, 10.0), Vec2::new(10.0, 0.0));
        assert_eq!(intersecao(a, b), Some(Vec2::new(5.0, 5.0)));
        let c = (Vec2::new(0.0, 10.0), Vec2::new(2.0, 8.0));
        assert_eq!(
            intersecao(a, c),
            None,
            "as retas se cruzam fora do segmento"
        );
        let p = (Vec2::new(0.0, 1.0), Vec2::new(10.0, 11.0));
        assert_eq!(intersecao(a, p), None, "paralelas");
    }

    fn rect(a: &mut App, min: Vec2, max: Vec2) {
        a.sk.view_mut(ViewKind::Top).push(Shape::new(
            Geometry::Rect {
                min,
                max,
                corner: Corner::default(),
            },
            Op::Add,
        ));
    }

    fn hit(a: &App, w: Vec2) -> SnapHit {
        let vw = View2D {
            pan: Vec2::ZERO,
            zoom: 10.0,
        };
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        a.snap_hit(ViewKind::Top, r, vw, to_screen(r, vw, w))
    }

    #[test]
    fn tipos_de_snap_em_um_retangulo() {
        let mut a = App::new();
        a.snap = 0.0;
        rect(&mut a, Vec2::new(0.0, 0.0), Vec2::new(20.0, 10.0));
        let h = hit(&a, Vec2::new(0.2, 0.1));
        assert_eq!((h.kind, h.p), (Some(SnapKind::End), Vec2::ZERO));
        let h = hit(&a, Vec2::new(10.1, 0.1));
        assert_eq!(h.kind, Some(SnapKind::Mid));
        assert_eq!(h.p, Vec2::new(10.0, 0.0));
        let h = hit(&a, Vec2::new(10.1, 5.1));
        assert_eq!(h.kind, Some(SnapKind::Center));
        let h = hit(&a, Vec2::new(5.0, 5.0));
        assert_eq!(h.kind, None, "longe de tudo cai na grade");
    }

    #[test]
    fn intersecao_e_perpendicular_entre_formas() {
        let mut a = App::new();
        a.snap = 0.0;
        rect(&mut a, Vec2::new(0.0, 0.0), Vec2::new(20.0, 20.0));
        rect(&mut a, Vec2::new(10.0, 5.0), Vec2::new(40.0, 12.0));
        // as bordas x=20 e y=5/12 se cruzam
        let h = hit(&a, Vec2::new(20.1, 5.1));
        assert_eq!(h.kind, Some(SnapKind::Inter));
        assert_eq!(h.p, Vec2::new(20.0, 5.0));
        // perpendicular: desenhando a partir de (30, 30), o pé na borda y=20 é (30,20)?
        // a borda y=20 só vai até x=20; usa a borda x=40 da 2ª forma: pé em (40, 8)
        a.draft = Some((ViewKind::Top, Vec2::new(60.0, 8.0)));
        let h = hit(&a, Vec2::new(40.1, 8.1));
        assert_eq!(h.kind, Some(SnapKind::Perp));
        assert!((h.p - Vec2::new(40.0, 8.0)).length() < 1e-4);
    }
}
