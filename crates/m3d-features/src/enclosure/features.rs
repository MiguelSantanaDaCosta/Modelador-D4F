//! Recursos colocados pelo usuário clicando numa face (postes, pilotos, etc.).

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feature {
    /// Poste (une) com furo piloto: vista superior
    ScrewPost,
    /// Furo passante para parafuso: qualquer vista
    ScrewHole,
    /// Furo passante com rebaixo para a cabeça
    ScrewHoleCounterbore,
    Support,
    Hook,
    FitPin,
    FitSocket,
}

impl Feature {
    pub const ALL: [Feature; 7] = [
        Feature::ScrewPost,
        Feature::ScrewHole,
        Feature::ScrewHoleCounterbore,
        Feature::Support,
        Feature::Hook,
        Feature::FitPin,
        Feature::FitSocket,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Feature::ScrewPost => "Poste de parafuso",
            Feature::ScrewHole => "Furo de parafuso",
            Feature::ScrewHoleCounterbore => "Furo com rebaixo (cabeça)",
            Feature::Support => "Suporte / nervura",
            Feature::Hook => "Gancho em L",
            Feature::FitPin => "Pino de encaixe",
            Feature::FitSocket => "Alojamento de encaixe",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FeatureParams {
    pub screw_d: f32,
    pub mode: ScrewMode,
    pub post_wall: f32,
    pub post_h: f32,
    pub pilot_depth: f32,
    /// Y da base do poste
    pub base_y: f32,
    /// Face próxima na profundidade da vista (rebaixo parte dela)
    pub near: f32,
}

/// Cria as formas do recurso no ponto (u, v) da vista.
pub fn place_feature(
    _view: ViewKind,
    at: Vec2,
    f: Feature,
    fp: &FeatureParams,
    group: u32,
) -> Result<Vec<Shape>, String> {
    let mk = |geom, op, span| {
        let mut s = Shape::new(geom, op);
        s.span = span;
        s.group = group;
        s
    };
    let circle = |d: f32| Geometry::Circle {
        center: at,
        radius: d / 2.0,
    };
    match f {
        Feature::Support | Feature::Hook => {
            let w = fp.screw_d + fp.post_wall * 2.0;
            let t = fp.post_wall;
            let rect = |a, b| Geometry::Rect {
                min: at + a,
                max: at + b,
                corner: Corner::default(),
            };
            let span = Some((fp.base_y - 0.05, fp.base_y + fp.post_h));
            let mut parts = vec![mk(
                rect(Vec2::new(-w / 2.0, -t / 2.0), Vec2::new(w / 2.0, t / 2.0)),
                Op::Join,
                span,
            )];
            if f == Feature::Hook {
                parts.push(mk(
                    rect(Vec2::new(-w / 2.0, -t / 2.0), Vec2::new(w / 2.0, w / 2.0)),
                    Op::Join,
                    Some((fp.base_y + fp.post_h - t, fp.base_y + fp.post_h)),
                ));
            }
            Ok(parts)
        }
        Feature::FitPin => Ok(vec![mk(
            circle(fp.screw_d),
            Op::Join,
            Some((fp.base_y - 0.05, fp.base_y + fp.post_h)),
        )]),
        Feature::FitSocket => {
            let mut s = mk(
                circle(fp.screw_d + 0.4),
                Op::Cut,
                Some((fp.near - fp.post_h, fp.near + 0.05)),
            );
            s.fit = false;
            Ok(vec![s])
        }
        Feature::ScrewPost => {
            let pil = hole_diameter(fp.mode, fp.screw_d);
            let d = pil.max(fp.screw_d) + 2.0 * fp.post_wall;
            let top = fp.base_y + fp.post_h;
            Ok(vec![
                mk(circle(d), Op::Join, Some((fp.base_y - 0.05, top))),
                mk(
                    circle(pil),
                    Op::Cut,
                    Some((top - fp.pilot_depth.min(fp.post_h), top + 0.5)),
                ),
            ])
        }
        Feature::ScrewHole => Ok(vec![mk(
            circle(hole_diameter(ScrewMode::Clearance, fp.screw_d)),
            Op::Cut,
            None,
        )]),
        Feature::ScrewHoleCounterbore => {
            let head_h = fp.screw_d * 0.6;
            let sign = 1.0; // face próxima é o máximo da profundidade
            Ok(vec![
                mk(
                    circle(hole_diameter(ScrewMode::Clearance, fp.screw_d)),
                    Op::Cut,
                    None,
                ),
                mk(
                    circle(fp.screw_d * 1.9),
                    Op::Cut,
                    Some((fp.near - sign * head_h, fp.near + 1.0)),
                ),
            ])
        }
    }
}
