//! Avaliação das curvas e superfícies lidas do BREP: ponto em função do(s)
//! parâmetro(s). As superfícies também dão a normal (pelo produto das
//! derivadas, como o OpenCASCADE: com eixos indiretos ela inverte).

use super::brep::{Axes, Axes2, Curve2, Curve3, Nurbs, NurbsSurface, Surface};
use glam::{DVec2, DVec3};

// ------------------------------------------------------------ B-splines

/// Índice `i` do trecho de nós com `knots[i] <= t < knots[i+1]`, limitado ao
/// domínio válido `deg..n_poles`.
fn find_span(knots: &[f64], deg: usize, n_poles: usize, t: f64) -> usize {
    let hi = n_poles; // último nó do domínio
    if t >= knots[hi] {
        return n_poles - 1;
    }
    if t <= knots[deg] {
        return deg;
    }
    let (mut lo, mut up) = (deg, hi);
    while up - lo > 1 {
        let mid = (lo + up) / 2;
        if t < knots[mid] {
            up = mid;
        } else {
            lo = mid;
        }
    }
    lo
}

/// Funções de base não nulas `N[i-deg..=i]` em `t`.
fn basis(knots: &[f64], i: usize, deg: usize, t: f64) -> Vec<f64> {
    let mut n = vec![0.0; deg + 1];
    let mut left = vec![0.0; deg + 1];
    let mut right = vec![0.0; deg + 1];
    n[0] = 1.0;
    for j in 1..=deg {
        left[j] = t - knots[i + 1 - j];
        right[j] = knots[i + j] - t;
        let mut saved = 0.0;
        for r in 0..j {
            let den = right[r + 1] + left[j - r];
            let temp = if den.abs() < 1e-300 { 0.0 } else { n[r] / den };
            n[r] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        n[j] = saved;
    }
    n
}

impl Nurbs {
    fn valid(&self) -> bool {
        !self.periodic
            && self.degree >= 1
            && self.poles.len() > self.degree
            && self.knots.len() == self.poles.len() + self.degree + 1
            && self.weights.len() == self.poles.len()
    }

    /// Intervalo de parâmetro válido.
    pub fn domain(&self) -> (f64, f64) {
        if self.knots.len() < self.degree + 2 {
            return (0.0, 1.0);
        }
        (
            self.knots[self.degree],
            self.knots[self.knots.len() - self.degree - 1],
        )
    }

    /// Ponto em `t`. `None` para curvas periódicas (ainda não suportadas) ou
    /// malformadas.
    pub fn eval(&self, t: f64) -> Option<DVec3> {
        if !self.valid() {
            return None;
        }
        let (a, b) = self.domain();
        let t = t.clamp(a, b);
        let span = find_span(&self.knots, self.degree, self.poles.len(), t);
        let n = basis(&self.knots, span, self.degree, t);
        let (mut p, mut w) = (DVec3::ZERO, 0.0);
        for (k, nk) in n.iter().enumerate() {
            let idx = span - self.degree + k;
            let nw = nk * self.weights[idx];
            p += self.poles[idx] * nw;
            w += nw;
        }
        (w.abs() > 1e-300).then(|| p / w)
    }
}

impl NurbsSurface {
    fn valid(&self) -> bool {
        !self.uperiodic
            && !self.vperiodic
            && self.udeg >= 1
            && self.vdeg >= 1
            && self.nu > self.udeg
            && self.nv > self.vdeg
            && self.uknots.len() == self.nu + self.udeg + 1
            && self.vknots.len() == self.nv + self.vdeg + 1
            && self.poles.len() == self.nu * self.nv
            && self.weights.len() == self.poles.len()
    }

    pub fn domain(&self) -> ((f64, f64), (f64, f64)) {
        let d = |k: &[f64], deg: usize| {
            if k.len() < deg + 2 {
                (0.0, 1.0)
            } else {
                (k[deg], k[k.len() - deg - 1])
            }
        };
        (d(&self.uknots, self.udeg), d(&self.vknots, self.vdeg))
    }

    pub fn eval(&self, u: f64, v: f64) -> Option<DVec3> {
        if !self.valid() {
            return None;
        }
        let ((u0, u1), (v0, v1)) = self.domain();
        let (u, v) = (u.clamp(u0, u1), v.clamp(v0, v1));
        let su = find_span(&self.uknots, self.udeg, self.nu, u);
        let sv = find_span(&self.vknots, self.vdeg, self.nv, v);
        let nu = basis(&self.uknots, su, self.udeg, u);
        let nv = basis(&self.vknots, sv, self.vdeg, v);
        let (mut p, mut w) = (DVec3::ZERO, 0.0);
        for (a, na) in nu.iter().enumerate() {
            for (b, nb) in nv.iter().enumerate() {
                let idx = (su - self.udeg + a) * self.nv + (sv - self.vdeg + b);
                let nw = na * nb * self.weights[idx];
                p += self.poles[idx] * nw;
                w += nw;
            }
        }
        (w.abs() > 1e-300).then(|| p / w)
    }
}

// ------------------------------------------------------------- curvas

fn on_axes2(ax: &Axes2, a: f64, b: f64) -> DVec2 {
    ax.o + ax.x * a + ax.y * b
}

fn on_axes(ax: &Axes, a: f64, b: f64) -> DVec3 {
    ax.o + ax.x * a + ax.y * b
}

impl Curve2 {
    pub fn point(&self, t: f64) -> Option<DVec2> {
        Some(match self {
            Curve2::Line { o, d } => *o + *d * t,
            Curve2::Circle { ax, r } => on_axes2(ax, r * t.cos(), r * t.sin()),
            Curve2::Ellipse { ax, major, minor } => on_axes2(ax, major * t.cos(), minor * t.sin()),
            Curve2::Parabola { ax, focal } => on_axes2(ax, t * t / (4.0 * focal), t),
            Curve2::Hyperbola { ax, major, minor } => {
                on_axes2(ax, major * t.cosh(), minor * t.sinh())
            }
            Curve2::Spline(n) => {
                let p = n.eval(t)?;
                DVec2::new(p.x, p.y)
            }
            Curve2::Trimmed { basis, .. } => basis.point(t)?,
            Curve2::Offset { dist, basis } => {
                // desloca ao longo da normal (tangente girada 90°)
                let h = 1e-6;
                let tan = (basis.point(t + h)? - basis.point(t - h)?).normalize_or_zero();
                basis.point(t)? + DVec2::new(tan.y, -tan.x) * *dist
            }
        })
    }
}

impl Curve3 {
    pub fn point(&self, t: f64) -> Option<DVec3> {
        Some(match self {
            Curve3::Line { o, d } => *o + *d * t,
            Curve3::Circle { ax, r } => on_axes(ax, r * t.cos(), r * t.sin()),
            Curve3::Ellipse { ax, major, minor } => on_axes(ax, major * t.cos(), minor * t.sin()),
            Curve3::Parabola { ax, focal } => on_axes(ax, t * t / (4.0 * focal), t),
            Curve3::Hyperbola { ax, major, minor } => {
                on_axes(ax, major * t.cosh(), minor * t.sinh())
            }
            Curve3::Spline(n) => n.eval(t)?,
            Curve3::Trimmed { basis, .. } => basis.point(t)?,
            Curve3::Offset { dist, dir, basis } => {
                let h = 1e-6;
                let tan = (basis.point(t + h)? - basis.point(t - h)?).normalize_or_zero();
                basis.point(t)? + tan.cross(*dir).normalize_or_zero() * *dist
            }
        })
    }
}

// --------------------------------------------------------- superfícies

impl Surface {
    pub fn point(&self, u: f64, v: f64) -> Option<DVec3> {
        Some(match self {
            Surface::Plane(ax) => on_axes(ax, u, v),
            Surface::Cylinder { ax, r } => on_axes(ax, r * u.cos(), r * u.sin()) + ax.z * v,
            Surface::Cone { ax, semi_angle, r } => {
                let rad = r + v * semi_angle.sin();
                on_axes(ax, rad * u.cos(), rad * u.sin()) + ax.z * (v * semi_angle.cos())
            }
            Surface::Sphere { ax, r } => {
                let rad = r * v.cos();
                on_axes(ax, rad * u.cos(), rad * u.sin()) + ax.z * (r * v.sin())
            }
            Surface::Torus { ax, major, minor } => {
                let rad = major + minor * v.cos();
                on_axes(ax, rad * u.cos(), rad * u.sin()) + ax.z * (minor * v.sin())
            }
            Surface::LinearExtrusion { dir, basis } => basis.point(u)? + *dir * v,
            Surface::Revolution { o, dir, basis } => {
                // u é o ângulo em torno do eixo; v, o parâmetro da curva
                let p = basis.point(v)? - *o;
                let k = dir.normalize_or_zero();
                let (s, c) = u.sin_cos();
                *o + p * c + k.cross(p) * s + k * (k.dot(p) * (1.0 - c))
            }
            Surface::Spline(n) => n.eval(u, v)?,
            Surface::Trimmed { basis, .. } => basis.point(u, v)?,
            Surface::Offset { dist, basis } => basis.point(u, v)? + basis.normal(u, v)? * *dist,
        })
    }

    /// Normal unitária pelo produto das derivadas (diferenças centrais).
    pub fn normal(&self, u: f64, v: f64) -> Option<DVec3> {
        let h = 1e-5;
        let du = self.point(u + h, v)? - self.point(u - h, v)?;
        let dv = self.point(u, v + h)? - self.point(u, v - h)?;
        let n = du.cross(dv);
        (n.length() > 1e-300).then(|| n.normalize())
    }

    /// Período em u e em v, quando a superfície fecha sobre si mesma.
    #[allow(dead_code)]
    pub fn periods(&self) -> (Option<f64>, Option<f64>) {
        let tau = std::f64::consts::TAU;
        match self {
            Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } => {
                (Some(tau), None)
            }
            Surface::Torus { .. } => (Some(tau), Some(tau)),
            Surface::Revolution { .. } => (Some(tau), None),
            Surface::Trimmed { basis, .. } | Surface::Offset { basis, .. } => basis.periods(),
            _ => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::brep::{self, EdgeRep, TShape};
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn axes() -> Axes {
        Axes {
            o: DVec3::new(1.0, 2.0, 3.0),
            z: DVec3::Z,
            x: DVec3::X,
            y: DVec3::Y,
        }
    }

    fn perto(a: DVec3, b: DVec3) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn curvas_elementares() {
        let ax = axes();
        let c = Curve3::Circle { ax, r: 5.0 };
        assert!(perto(c.point(0.0).unwrap(), DVec3::new(6.0, 2.0, 3.0)));
        assert!(perto(
            c.point(FRAC_PI_2).unwrap(),
            DVec3::new(1.0, 7.0, 3.0)
        ));
        let l = Curve3::Line {
            o: DVec3::ZERO,
            d: DVec3::new(0.0, 0.0, 2.0),
        };
        assert!(perto(l.point(3.0).unwrap(), DVec3::new(0.0, 0.0, 6.0)));
        let e = Curve3::Ellipse {
            ax,
            major: 4.0,
            minor: 2.0,
        };
        assert!(perto(
            e.point(FRAC_PI_2).unwrap(),
            DVec3::new(1.0, 4.0, 3.0)
        ));
        let h = Curve3::Hyperbola {
            ax,
            major: 3.0,
            minor: 2.0,
        };
        assert!(perto(h.point(0.0).unwrap(), DVec3::new(4.0, 2.0, 3.0)));
        let p = Curve3::Parabola { ax, focal: 1.0 };
        assert!(perto(p.point(2.0).unwrap(), DVec3::new(2.0, 4.0, 3.0)));
        let t = Curve3::Trimmed {
            u1: 0.0,
            u2: 1.0,
            basis: Box::new(c),
        };
        assert!(perto(t.point(PI).unwrap(), DVec3::new(-4.0, 2.0, 3.0)));
        let c2 = Curve2::Circle {
            ax: Axes2 {
                o: DVec2::new(1.0, 1.0),
                x: DVec2::X,
                y: DVec2::Y,
            },
            r: 2.0,
        };
        assert!((c2.point(PI).unwrap() - DVec2::new(-1.0, 1.0)).length() < 1e-9);
    }

    #[test]
    fn bspline_cubica_igual_a_bezier_e_circulo_racional() {
        // Bézier cúbica: B(0,5) = (P0 + 3P1 + 3P2 + P3) / 8
        let poles = vec![
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 2.0, 0.0),
            DVec3::new(3.0, 2.0, 0.0),
            DVec3::new(4.0, 0.0, 0.0),
        ];
        let n = Nurbs {
            degree: 3,
            periodic: false,
            weights: vec![1.0; 4],
            poles: poles.clone(),
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        };
        let esperado = (poles[0] + poles[1] * 3.0 + poles[2] * 3.0 + poles[3]) / 8.0;
        assert!(perto(n.eval(0.5).unwrap(), esperado));
        assert!(perto(n.eval(0.0).unwrap(), poles[0]) && perto(n.eval(1.0).unwrap(), poles[3]));
        // fora do domínio, prende nas pontas
        assert!(perto(n.eval(9.0).unwrap(), poles[3]));
        // quarto de círculo racional: pesos 1, √2/2, 1
        let q = Nurbs {
            degree: 2,
            periodic: false,
            weights: vec![1.0, 2f64.sqrt() / 2.0, 1.0],
            poles: vec![
                DVec3::new(1.0, 0.0, 0.0),
                DVec3::new(1.0, 1.0, 0.0),
                DVec3::new(0.0, 1.0, 0.0),
            ],
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        };
        for t in [0.1, 0.37, 0.5, 0.9] {
            assert!((q.eval(t).unwrap().length() - 1.0).abs() < 1e-12, "t = {t}");
        }
        // periódica ou malformada: sem avaliação
        let mut p = q.clone();
        p.periodic = true;
        assert!(p.eval(0.5).is_none());
        let mut m = q;
        m.knots.pop();
        assert!(m.eval(0.5).is_none());
    }

    #[test]
    fn superficie_bspline_bilinear() {
        // plano inclinado 2×2 polos: z = x + y
        let s = NurbsSurface {
            udeg: 1,
            vdeg: 1,
            uperiodic: false,
            vperiodic: false,
            nu: 2,
            nv: 2,
            poles: vec![
                DVec3::new(0.0, 0.0, 0.0),
                DVec3::new(0.0, 1.0, 1.0),
                DVec3::new(1.0, 0.0, 1.0),
                DVec3::new(1.0, 1.0, 2.0),
            ],
            weights: vec![1.0; 4],
            uknots: vec![0.0, 0.0, 1.0, 1.0],
            vknots: vec![0.0, 0.0, 1.0, 1.0],
        };
        assert!(perto(
            s.eval(0.25, 0.5).unwrap(),
            DVec3::new(0.25, 0.5, 0.75)
        ));
        let surf = Surface::Spline(s);
        let n = surf.normal(0.5, 0.5).unwrap();
        assert!(
            perto(n, DVec3::new(-1.0, -1.0, 1.0).normalize())
                || perto(n, DVec3::new(1.0, 1.0, -1.0).normalize())
        );
    }

    #[test]
    fn superficies_elementares() {
        let ax = Axes {
            o: DVec3::ZERO,
            z: DVec3::Z,
            x: DVec3::X,
            y: DVec3::Y,
        };
        let cil = Surface::Cylinder { ax, r: 2.0 };
        assert!(perto(
            cil.point(FRAC_PI_2, 5.0).unwrap(),
            DVec3::new(0.0, 2.0, 5.0)
        ));
        let cone = Surface::Cone {
            ax,
            semi_angle: std::f64::consts::FRAC_PI_4,
            r: 1.0,
        };
        let p = cone.point(0.0, 2.0).unwrap();
        assert!((p.x - (1.0 + 2.0 * (PI / 4.0).sin())).abs() < 1e-12);
        assert!((p.z - 2.0 * (PI / 4.0).cos()).abs() < 1e-12);
        let esf = Surface::Sphere { ax, r: 3.0 };
        assert!(perto(
            esf.point(0.0, FRAC_PI_2).unwrap(),
            DVec3::new(0.0, 0.0, 3.0)
        ));
        assert!(perto(
            esf.point(0.0, 0.0).unwrap(),
            DVec3::new(3.0, 0.0, 0.0)
        ));
        let toro = Surface::Torus {
            ax,
            major: 5.0,
            minor: 1.0,
        };
        assert!(perto(
            toro.point(0.0, 0.0).unwrap(),
            DVec3::new(6.0, 0.0, 0.0)
        ));
        assert!(perto(
            toro.point(0.0, PI).unwrap(),
            DVec3::new(4.0, 0.0, 0.0)
        ));
        // extrusão de uma reta em X ao longo de Z: um plano
        let ext = Surface::LinearExtrusion {
            dir: DVec3::Z,
            basis: Curve3::Line {
                o: DVec3::ZERO,
                d: DVec3::X,
            },
        };
        assert!(perto(
            ext.point(2.0, 3.0).unwrap(),
            DVec3::new(2.0, 0.0, 3.0)
        ));
        // revolução de uma reta paralela ao eixo: um cilindro de raio 4
        let rev = Surface::Revolution {
            o: DVec3::ZERO,
            dir: DVec3::Z,
            basis: Curve3::Line {
                o: DVec3::new(4.0, 0.0, 0.0),
                d: DVec3::Z,
            },
        };
        assert!(perto(
            rev.point(FRAC_PI_2, 7.0).unwrap(),
            DVec3::new(0.0, 4.0, 7.0)
        ));
        assert_eq!(cil.periods(), (Some(std::f64::consts::TAU), None));
        assert_eq!(toro.periods().1, Some(std::f64::consts::TAU));
    }

    #[test]
    fn normal_acompanha_os_eixos_inclusive_indiretos() {
        let normal = |ax: Axes| Surface::Plane(ax).normal(0.0, 0.0).unwrap();
        let direto = Axes {
            o: DVec3::ZERO,
            z: DVec3::Z,
            x: DVec3::X,
            y: DVec3::Y,
        };
        assert!(perto(normal(direto), DVec3::Z));
        // eixo Z invertido com X e Y iguais: a normal vem de X × Y, como no OpenCASCADE
        let indireto = Axes {
            z: -DVec3::Z,
            ..direto
        };
        assert!(perto(normal(indireto), DVec3::Z));
        let cil = Surface::Cylinder { ax: direto, r: 1.0 };
        assert!(
            perto(cil.normal(0.0, 0.0).unwrap(), DVec3::X),
            "normal do cilindro aponta para fora"
        );
    }

    /// Em cada aresta com curva 3D e curva 2D sobre superfície, o ponto da
    /// curva 3D deve coincidir com o da curva 2D levada à superfície (cada um
    /// no quadro de referência da aresta, com a sua localização).
    #[test]
    fn curva_3d_e_curva_2d_na_superficie_coincidem_no_cilindro() {
        let b = brep::parse(brep::tests::CILINDRO).unwrap();
        let mut checadas = 0;
        for sh in &b.shapes {
            let TShape::Edge {
                reps,
                degenerated: false,
                ..
            } = sh
            else {
                continue;
            };
            let c3 = reps.iter().find_map(|r| match r {
                EdgeRep::Curve3D {
                    curve,
                    loc,
                    first,
                    last,
                } => Some((*curve, *loc, *first, *last)),
                _ => None,
            });
            let Some((c, l3, f, l)) = c3 else { continue };
            for r in reps {
                let (pc, s, ls) = match r {
                    EdgeRep::OnSurface {
                        pcurve,
                        surface,
                        loc,
                        ..
                    } => (*pcurve, *surface, *loc),
                    EdgeRep::OnClosedSurface {
                        pcurve1,
                        surface,
                        loc,
                        ..
                    } => (*pcurve1, *surface, *loc),
                    _ => continue,
                };
                for k in 0..=8 {
                    let t = f + (l - f) * k as f64 / 8.0;
                    let a = b
                        .location(l3)
                        .transform_point3(b.curve3(c).unwrap().point(t).unwrap());
                    let uv = b.curve2(pc).unwrap().point(t).unwrap();
                    let q = b
                        .location(ls)
                        .transform_point3(b.surface(s).unwrap().point(uv.x, uv.y).unwrap());
                    assert!((a - q).length() < 1e-6, "t={t}: {a:?} vs {q:?}");
                }
                checadas += 1;
            }
        }
        assert!(checadas >= 4, "só {checadas} pares checados");
    }
}
