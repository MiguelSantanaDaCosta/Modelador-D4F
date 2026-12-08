//! Leitor do formato BREP de texto do OpenCASCADE (`*.brp`), o que o FreeCAD
//! grava para cada forma. Só lê: devolve as tabelas de localizações, curvas,
//! superfícies e a árvore de formas topológicas, sem avaliar geometria.
//!
//! Formato (versão 1; as versões 2 e 3 só acrescentam malhas embutidas):
//! `Locations`, `Curve2ds`, `Curves`, `Polygon3D`, `PolygonOnTriangulations`,
//! `Surfaces`, `Triangulations` e `TShapes`. Cada forma referencia as filhas
//! por `±índice localização`, e o índice conta de trás para frente (a última
//! forma escrita, a raiz, é a de índice 1).

use glam::{DAffine3, DMat3, DVec2, DVec3};

/// Uma curva ou superfície B-spline (racional ou não), com nós já expandidos
/// pelas multiplicidades.
#[derive(Clone, Debug)]
pub struct Nurbs {
    pub degree: usize,
    pub periodic: bool,
    pub poles: Vec<DVec3>,
    /// Um peso por polo (1.0 quando não racional).
    pub weights: Vec<f64>,
    pub knots: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct NurbsSurface {
    pub udeg: usize,
    pub vdeg: usize,
    pub uperiodic: bool,
    pub vperiodic: bool,
    pub nu: usize,
    pub nv: usize,
    /// Polos em ordem u-maior: `poles[i * nv + j]`.
    pub poles: Vec<DVec3>,
    pub weights: Vec<f64>,
    pub uknots: Vec<f64>,
    pub vknots: Vec<f64>,
}

/// Sistema de eixos de uma curva ou superfície elementar (origem e três
/// direções, como estão no arquivo: pode ser indireto, então as três contam).
#[derive(Clone, Copy, Debug)]
pub struct Axes {
    pub o: DVec3,
    pub z: DVec3,
    pub x: DVec3,
    pub y: DVec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Axes2 {
    pub o: DVec2,
    pub x: DVec2,
    pub y: DVec2,
}

/// Campos como vêm do arquivo (tolerâncias e limites de recorte): guardados
/// mesmo quando a malha ainda não os usa.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Curve2 {
    Line {
        o: DVec2,
        d: DVec2,
    },
    Circle {
        ax: Axes2,
        r: f64,
    },
    Ellipse {
        ax: Axes2,
        major: f64,
        minor: f64,
    },
    Parabola {
        ax: Axes2,
        focal: f64,
    },
    Hyperbola {
        ax: Axes2,
        major: f64,
        minor: f64,
    },
    /// Bézier ou B-spline (a Bézier vira B-spline de um só trecho).
    Spline(Nurbs),
    Trimmed {
        u1: f64,
        u2: f64,
        basis: Box<Curve2>,
    },
    Offset {
        dist: f64,
        basis: Box<Curve2>,
    },
}

/// Campos como vêm do arquivo (tolerâncias e limites de recorte): guardados
/// mesmo quando a malha ainda não os usa.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Curve3 {
    Line {
        o: DVec3,
        d: DVec3,
    },
    Circle {
        ax: Axes,
        r: f64,
    },
    Ellipse {
        ax: Axes,
        major: f64,
        minor: f64,
    },
    Parabola {
        ax: Axes,
        focal: f64,
    },
    Hyperbola {
        ax: Axes,
        major: f64,
        minor: f64,
    },
    Spline(Nurbs),
    Trimmed {
        u1: f64,
        u2: f64,
        basis: Box<Curve3>,
    },
    Offset {
        dist: f64,
        dir: DVec3,
        basis: Box<Curve3>,
    },
}

/// Campos como vêm do arquivo (tolerâncias e limites de recorte): guardados
/// mesmo quando a malha ainda não os usa.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Surface {
    Plane(Axes),
    Cylinder {
        ax: Axes,
        r: f64,
    },
    Cone {
        ax: Axes,
        semi_angle: f64,
        r: f64,
    },
    Sphere {
        ax: Axes,
        r: f64,
    },
    Torus {
        ax: Axes,
        major: f64,
        minor: f64,
    },
    LinearExtrusion {
        dir: DVec3,
        basis: Curve3,
    },
    Revolution {
        o: DVec3,
        dir: DVec3,
        basis: Curve3,
    },
    Spline(NurbsSurface),
    Trimmed {
        u1: f64,
        u2: f64,
        v1: f64,
        v2: f64,
        basis: Box<Surface>,
    },
    Offset {
        dist: f64,
        basis: Box<Surface>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orient {
    Forward,
    Reversed,
    Internal,
    External,
}

impl Orient {
    /// Orientação resultante de aplicar `other` por dentro desta.
    pub fn compose(self, other: Orient) -> Orient {
        match (self, other) {
            (Orient::Internal, _) | (_, Orient::Internal) => Orient::Internal,
            (Orient::External, _) | (_, Orient::External) => Orient::External,
            (Orient::Forward, o) => o,
            (Orient::Reversed, Orient::Forward) => Orient::Reversed,
            (Orient::Reversed, Orient::Reversed) => Orient::Forward,
        }
    }
}

/// Referência a uma forma filha: índice (de 0, na ordem do arquivo), orientação
/// e localização relativa (índice 1-based em `Brep::locations`; 0 = nenhuma).
#[derive(Clone, Copy, Debug)]
pub struct ShapeRef {
    pub index: usize,
    pub orient: Orient,
    pub loc: usize,
}

/// Como uma aresta está representada.
#[derive(Clone, Debug)]
pub enum EdgeRep {
    /// Curva 3D: índice em `curves3` (1-based), localização, intervalo.
    Curve3D {
        curve: usize,
        loc: usize,
        first: f64,
        last: f64,
    },
    /// Curva 2D sobre uma superfície.
    OnSurface {
        pcurve: usize,
        surface: usize,
        loc: usize,
        first: f64,
        last: f64,
    },
    /// Curvas 2D de uma aresta de costura (a segunda serve à aresta invertida).
    OnClosedSurface {
        pcurve1: usize,
        pcurve2: usize,
        surface: usize,
        loc: usize,
        first: f64,
        last: f64,
    },
}

/// Campos como vêm do arquivo (tolerâncias e limites de recorte): guardados
/// mesmo quando a malha ainda não os usa.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum TShape {
    Vertex {
        tol: f64,
        point: DVec3,
    },
    Edge {
        tol: f64,
        degenerated: bool,
        reps: Vec<EdgeRep>,
        children: Vec<ShapeRef>,
    },
    Wire(Vec<ShapeRef>),
    Face {
        /// A face é limitada só pelo seu domínio natural.
        natural: bool,
        tol: f64,
        /// Superfície (1-based) e localização da superfície.
        surface: usize,
        loc: usize,
        children: Vec<ShapeRef>,
    },
    Shell(Vec<ShapeRef>),
    Solid(Vec<ShapeRef>),
    CompSolid(Vec<ShapeRef>),
    Compound(Vec<ShapeRef>),
}

#[derive(Debug)]
pub struct Brep {
    /// Versão do formato (1 a 3), guardada para diagnóstico.
    #[allow(dead_code)]
    pub version: u32,
    pub locations: Vec<DAffine3>,
    pub curves2: Vec<Curve2>,
    pub curves3: Vec<Curve3>,
    pub surfaces: Vec<Surface>,
    pub shapes: Vec<TShape>,
    pub root: ShapeRef,
}

impl Brep {
    /// Localização `i` (1-based); 0 é a identidade.
    pub fn location(&self, i: usize) -> DAffine3 {
        if i == 0 {
            DAffine3::IDENTITY
        } else {
            self.locations
                .get(i - 1)
                .copied()
                .unwrap_or(DAffine3::IDENTITY)
        }
    }

    pub fn curve2(&self, i: usize) -> Option<&Curve2> {
        self.curves2.get(i.checked_sub(1)?)
    }

    pub fn curve3(&self, i: usize) -> Option<&Curve3> {
        self.curves3.get(i.checked_sub(1)?)
    }

    pub fn surface(&self, i: usize) -> Option<&Surface> {
        self.surfaces.get(i.checked_sub(1)?)
    }
}

// ---------------------------------------------------------------- leitor

struct Scan<'a> {
    s: &'a str,
    i: usize,
}

type R<T> = Result<T, String>;

/// Maior grau aceito para B-splines (o OpenCASCADE limita a 25).
const MAX_GRAU: usize = 1024;
/// Máximo de nós (contando as multiplicidades) por curva ou direção.
const MAX_NOS: usize = 1 << 22;
/// Maior potência numa localização composta (na prática é 1 ou -1).
const MAX_POTENCIA: u64 = 1024;

impl<'a> Scan<'a> {
    fn new(s: &'a str) -> Self {
        Scan { s, i: 0 }
    }

    fn skip_ws(&mut self) {
        let b = self.s.as_bytes();
        while self.i < b.len() && b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek_word(&mut self) -> Option<&'a str> {
        self.skip_ws();
        let b = self.s.as_bytes();
        if self.i >= b.len() {
            return None;
        }
        let mut j = self.i;
        while j < b.len() && !b[j].is_ascii_whitespace() {
            j += 1;
        }
        Some(&self.s[self.i..j])
    }

    fn word(&mut self) -> R<&'a str> {
        let w = self.peek_word().ok_or("fim inesperado do BREP")?;
        self.i += w.len();
        Ok(w)
    }

    fn int(&mut self) -> R<i64> {
        let w = self.word()?;
        w.parse()
            .map_err(|_| format!("inteiro inválido no BREP: '{w}'"))
    }

    fn uint(&mut self) -> R<usize> {
        let v = self.int()?;
        usize::try_from(v).map_err(|_| format!("índice negativo no BREP: {v}"))
    }

    /// Quantidade de itens que o arquivo promete. Cada item ocupa ao menos um
    /// byte, então uma contagem maior que o texto restante é mentira: recusar
    /// evita alocar gigabytes por causa de um número forjado.
    fn count(&mut self) -> R<usize> {
        let n = self.uint()?;
        let restante = self.s.len().saturating_sub(self.i);
        if n > restante {
            return Err(format!(
                "contagem {n} maior que o arquivo inteiro (BREP corrompido ou forjado)"
            ));
        }
        Ok(n)
    }

    /// Grau de curva/superfície, limitado ao que existe na prática.
    fn degree(&mut self) -> R<usize> {
        let n = self.uint()?;
        if n > MAX_GRAU {
            return Err(format!("grau {n} fora do limite ({MAX_GRAU})"));
        }
        Ok(n)
    }

    fn real(&mut self) -> R<f64> {
        let w = self.word()?;
        w.parse()
            .map_err(|_| format!("número inválido no BREP: '{w}'"))
    }

    fn v2(&mut self) -> R<DVec2> {
        Ok(DVec2::new(self.real()?, self.real()?))
    }

    fn v3(&mut self) -> R<DVec3> {
        Ok(DVec3::new(self.real()?, self.real()?, self.real()?))
    }

    fn axes(&mut self) -> R<Axes> {
        // origem, direção principal (Z), direção X e direção Y
        let o = self.v3()?;
        let z = self.v3()?;
        let x = self.v3()?;
        let y = self.v3()?;
        Ok(Axes { o, z, x, y })
    }

    fn axes2(&mut self) -> R<Axes2> {
        let o = self.v2()?;
        let x = self.v2()?;
        let y = self.v2()?;
        Ok(Axes2 { o, x, y })
    }

    /// Lê um inteiro e devolve o que sobrou da palavra (ex.: "2CN" → 2, "CN").
    fn int_then_letters(&mut self) -> R<(i64, &'a str)> {
        let w = self.word()?;
        let n = w
            .bytes()
            .take_while(|c| c.is_ascii_digit() || *c == b'-')
            .count();
        let v = w[..n]
            .parse()
            .map_err(|_| format!("inteiro inválido no BREP: '{w}'"))?;
        Ok((v, &w[n..]))
    }
}

fn parse_location_table(sc: &mut Scan, n: usize) -> R<Vec<DAffine3>> {
    let mut out: Vec<DAffine3> = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = sc.int()?;
        if kind == 1 {
            // matriz 3×4 em linhas
            let mut m = [0.0f64; 12];
            for v in &mut m {
                *v = sc.real()?;
            }
            out.push(DAffine3 {
                matrix3: DMat3::from_cols(
                    DVec3::new(m[0], m[4], m[8]),
                    DVec3::new(m[1], m[5], m[9]),
                    DVec3::new(m[2], m[6], m[10]),
                ),
                translation: DVec3::new(m[3], m[7], m[11]),
            });
        } else if kind == 2 {
            // composição: pares (índice, potência) até 0
            let mut acc = DAffine3::IDENTITY;
            loop {
                let idx = sc.int()?;
                if idx == 0 {
                    break;
                }
                let pow = sc.int()?;
                let base = *out
                    .get(idx as usize - 1)
                    .ok_or("localização composta aponta para uma ainda não lida")?;
                let unit = if pow < 0 { base.inverse() } else { base };
                if pow.unsigned_abs() > MAX_POTENCIA {
                    return Err(format!("potência {pow} fora do limite na localização"));
                }
                for _ in 0..pow.unsigned_abs() {
                    // os itens seguintes entram pela esquerda (decidido contra
                    // arquivos reais: é a ordem em que a geometria fecha)
                    acc = unit * acc;
                }
            }
            out.push(acc);
        } else {
            return Err(format!("tipo de localização desconhecido: {kind}"));
        }
    }
    Ok(out)
}

fn knots_from_pairs(sc: &mut Scan, n: usize) -> R<Vec<f64>> {
    let mut knots = vec![];
    for _ in 0..n {
        let v = sc.real()?;
        let m = sc.uint()?;
        if knots.len().saturating_add(m) > MAX_NOS {
            return Err(format!("multiplicidade de nós {m} fora do limite"));
        }
        knots.extend(std::iter::repeat_n(v, m));
    }
    Ok(knots)
}

fn read_poles(sc: &mut Scan, n: usize, rational: bool, dim: usize) -> R<(Vec<DVec3>, Vec<f64>)> {
    let mut poles = Vec::with_capacity(n);
    let mut w = Vec::with_capacity(n);
    for _ in 0..n {
        let x = sc.real()?;
        let y = sc.real()?;
        let z = if dim == 3 { sc.real()? } else { 0.0 };
        poles.push(DVec3::new(x, y, z));
        w.push(if rational { sc.real()? } else { 1.0 });
    }
    Ok((poles, w))
}

fn read_bspline(sc: &mut Scan, dim: usize) -> R<Nurbs> {
    let rational = sc.int()? != 0;
    let periodic = sc.int()? != 0;
    let degree = sc.degree()?;
    let np = sc.count()?;
    let nk = sc.count()?;
    let (poles, weights) = read_poles(sc, np, rational, dim)?;
    let knots = knots_from_pairs(sc, nk)?;
    Ok(Nurbs {
        degree,
        periodic,
        poles,
        weights,
        knots,
    })
}

fn read_bezier(sc: &mut Scan, dim: usize) -> R<Nurbs> {
    let rational = sc.int()? != 0;
    let degree = sc.degree()?;
    let (poles, weights) = read_poles(sc, degree + 1, rational, dim)?;
    let mut knots = vec![0.0; degree + 1];
    knots.extend(vec![1.0; degree + 1]);
    Ok(Nurbs {
        degree,
        periodic: false,
        poles,
        weights,
        knots,
    })
}

fn read_curve2(sc: &mut Scan) -> R<Curve2> {
    let t = sc.int()?;
    Ok(match t {
        1 => Curve2::Line {
            o: sc.v2()?,
            d: sc.v2()?,
        },
        2 => Curve2::Circle {
            ax: sc.axes2()?,
            r: sc.real()?,
        },
        3 => Curve2::Ellipse {
            ax: sc.axes2()?,
            major: sc.real()?,
            minor: sc.real()?,
        },
        4 => Curve2::Parabola {
            ax: sc.axes2()?,
            focal: sc.real()?,
        },
        5 => Curve2::Hyperbola {
            ax: sc.axes2()?,
            major: sc.real()?,
            minor: sc.real()?,
        },
        6 => Curve2::Spline(read_bezier(sc, 2)?),
        7 => Curve2::Spline(read_bspline(sc, 2)?),
        8 => {
            let (u1, u2) = (sc.real()?, sc.real()?);
            Curve2::Trimmed {
                u1,
                u2,
                basis: Box::new(read_curve2(sc)?),
            }
        }
        9 => {
            let dist = sc.real()?;
            Curve2::Offset {
                dist,
                basis: Box::new(read_curve2(sc)?),
            }
        }
        _ => return Err(format!("tipo de curva 2D desconhecido: {t}")),
    })
}

fn read_curve3(sc: &mut Scan) -> R<Curve3> {
    let t = sc.int()?;
    Ok(match t {
        1 => Curve3::Line {
            o: sc.v3()?,
            d: sc.v3()?,
        },
        2 => Curve3::Circle {
            ax: sc.axes()?,
            r: sc.real()?,
        },
        3 => Curve3::Ellipse {
            ax: sc.axes()?,
            major: sc.real()?,
            minor: sc.real()?,
        },
        4 => Curve3::Parabola {
            ax: sc.axes()?,
            focal: sc.real()?,
        },
        5 => Curve3::Hyperbola {
            ax: sc.axes()?,
            major: sc.real()?,
            minor: sc.real()?,
        },
        6 => Curve3::Spline(read_bezier(sc, 3)?),
        7 => Curve3::Spline(read_bspline(sc, 3)?),
        8 => {
            let (u1, u2) = (sc.real()?, sc.real()?);
            Curve3::Trimmed {
                u1,
                u2,
                basis: Box::new(read_curve3(sc)?),
            }
        }
        9 => {
            let dist = sc.real()?;
            let dir = sc.v3()?;
            Curve3::Offset {
                dist,
                dir,
                basis: Box::new(read_curve3(sc)?),
            }
        }
        _ => return Err(format!("tipo de curva 3D desconhecido: {t}")),
    })
}

fn read_surface_spline(sc: &mut Scan, bezier: bool) -> R<NurbsSurface> {
    let urat = sc.int()? != 0;
    let vrat = sc.int()? != 0;
    let (uper, vper, udeg, vdeg, nu, nv, nuk, nvk);
    if bezier {
        (uper, vper) = (false, false);
        udeg = sc.degree()?;
        vdeg = sc.degree()?;
        (nu, nv) = (udeg + 1, vdeg + 1);
        (nuk, nvk) = (2, 2);
    } else {
        uper = sc.int()? != 0;
        vper = sc.int()? != 0;
        udeg = sc.degree()?;
        vdeg = sc.degree()?;
        nu = sc.count()?;
        nv = sc.count()?;
        nuk = sc.count()?;
        nvk = sc.count()?;
    }
    let rational = urat || vrat;
    let total = nu
        .checked_mul(nv)
        .filter(|t| *t <= sc.s.len().saturating_sub(sc.i))
        .ok_or("grade de polos maior que o arquivo (BREP forjado)")?;
    let (poles, weights) = read_poles(sc, total, rational, 3)?;
    let (uknots, vknots) = if bezier {
        let mut u = vec![0.0; udeg + 1];
        u.extend(vec![1.0; udeg + 1]);
        let mut v = vec![0.0; vdeg + 1];
        v.extend(vec![1.0; vdeg + 1]);
        (u, v)
    } else {
        (knots_from_pairs(sc, nuk)?, knots_from_pairs(sc, nvk)?)
    };
    Ok(NurbsSurface {
        udeg,
        vdeg,
        uperiodic: uper,
        vperiodic: vper,
        nu,
        nv,
        poles,
        weights,
        uknots,
        vknots,
    })
}

fn read_surface(sc: &mut Scan) -> R<Surface> {
    let t = sc.int()?;
    Ok(match t {
        1 => Surface::Plane(sc.axes()?),
        2 => Surface::Cylinder {
            ax: sc.axes()?,
            r: sc.real()?,
        },
        3 => {
            // no arquivo vem o raio primeiro e o semi-ângulo depois
            let ax = sc.axes()?;
            let r = sc.real()?;
            Surface::Cone {
                ax,
                semi_angle: sc.real()?,
                r,
            }
        }
        4 => Surface::Sphere {
            ax: sc.axes()?,
            r: sc.real()?,
        },
        5 => Surface::Torus {
            ax: sc.axes()?,
            major: sc.real()?,
            minor: sc.real()?,
        },
        6 => {
            let dir = sc.v3()?;
            Surface::LinearExtrusion {
                dir,
                basis: read_curve3(sc)?,
            }
        }
        7 => {
            let o = sc.v3()?;
            let dir = sc.v3()?;
            Surface::Revolution {
                o,
                dir,
                basis: read_curve3(sc)?,
            }
        }
        8 => Surface::Spline(read_surface_spline(sc, true)?),
        9 => Surface::Spline(read_surface_spline(sc, false)?),
        10 => {
            let (u1, u2, v1, v2) = (sc.real()?, sc.real()?, sc.real()?, sc.real()?);
            Surface::Trimmed {
                u1,
                u2,
                v1,
                v2,
                basis: Box::new(read_surface(sc)?),
            }
        }
        11 => {
            let dist = sc.real()?;
            Surface::Offset {
                dist,
                basis: Box::new(read_surface(sc)?),
            }
        }
        _ => return Err(format!("tipo de superfície desconhecido: {t}")),
    })
}

/// Lê "orientação + índice" (ex.: "+9", "-3", "i4") e a localização que vem depois.
fn read_ref(sc: &mut Scan, n_shapes: usize) -> R<Option<ShapeRef>> {
    let w = sc.word()?;
    if w == "*" {
        return Ok(None);
    }
    let mut ch = w.chars();
    let orient = match ch.next() {
        Some('+') => Orient::Forward,
        Some('-') => Orient::Reversed,
        Some('i') => Orient::Internal,
        Some('e') => Orient::External,
        _ => return Err(format!("referência de forma inválida: '{w}'")),
    };
    let idx: usize = ch
        .as_str()
        .parse()
        .map_err(|_| format!("índice de forma inválido: '{w}'"))?;
    let loc = sc.uint()?;
    if idx == 0 || idx > n_shapes {
        return Err(format!("forma {idx} fora de 1..={n_shapes}"));
    }
    // o índice conta de trás para frente
    Ok(Some(ShapeRef {
        index: n_shapes - idx,
        orient,
        loc,
    }))
}

fn read_children(sc: &mut Scan, n: usize) -> R<Vec<ShapeRef>> {
    let mut v = vec![];
    while let Some(r) = read_ref(sc, n)? {
        v.push(r);
    }
    Ok(v)
}

fn read_edge_reps(sc: &mut Scan) -> R<Vec<EdgeRep>> {
    let mut reps = vec![];
    loop {
        let t = sc.int()?;
        match t {
            0 => break,
            1 => reps.push(EdgeRep::Curve3D {
                curve: sc.uint()?,
                loc: sc.uint()?,
                first: sc.real()?,
                last: sc.real()?,
            }),
            2 => reps.push(EdgeRep::OnSurface {
                pcurve: sc.uint()?,
                surface: sc.uint()?,
                loc: sc.uint()?,
                first: sc.real()?,
                last: sc.real()?,
            }),
            3 => {
                let pcurve1 = sc.uint()?;
                // o segundo índice vem colado à continuidade: "2CN"
                let (p2, _cont) = sc.int_then_letters()?;
                reps.push(EdgeRep::OnClosedSurface {
                    pcurve1,
                    pcurve2: p2 as usize,
                    surface: sc.uint()?,
                    loc: sc.uint()?,
                    first: sc.real()?,
                    last: sc.real()?,
                });
            }
            4 => {
                // regularidade: continuidade, superfície, loc, superfície, loc
                let _ = sc.word()?;
                for _ in 0..4 {
                    sc.int()?;
                }
            }
            5 => {
                sc.int()?;
                sc.int()?;
            }
            6 => {
                for _ in 0..3 {
                    sc.int()?;
                }
            }
            7 => {
                for _ in 0..4 {
                    sc.int()?;
                }
            }
            _ => return Err(format!("representação de aresta desconhecida: {t}")),
        }
    }
    Ok(reps)
}

/// Pula uma seção de malha embutida (`Triangulations N`), que não usamos: a
/// malha é refeita a partir das superfícies.
fn skip_triangulations(sc: &mut Scan, n: usize) -> R<()> {
    for _ in 0..n {
        let nodes = sc.count()?;
        let tris = sc.count()?;
        let has_uv = sc.int()? != 0;
        let _deflection = sc.real()?;
        for _ in 0..nodes * 3 {
            sc.real()?;
        }
        if has_uv {
            for _ in 0..nodes * 2 {
                sc.real()?;
            }
        }
        for _ in 0..tris * 3 {
            sc.int()?;
        }
    }
    Ok(())
}

pub fn parse(text: &str) -> R<Brep> {
    let hdr = text
        .find("CASCADE Topology V")
        .ok_or("não é um BREP do OpenCASCADE (falta o cabeçalho)")?;
    let after = &text[hdr + "CASCADE Topology V".len()..];
    let version: u32 = after
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .map_err(|_| "versão do BREP ilegível")?;
    if version > 3 {
        return Err(format!("versão {version} do BREP não suportada"));
    }
    let eol = after.find('\n').map_or(after.len(), |i| i + 1);
    let mut sc = Scan::new(&after[eol..]);

    let mut brep = Brep {
        version,
        locations: vec![],
        curves2: vec![],
        curves3: vec![],
        surfaces: vec![],
        shapes: vec![],
        root: ShapeRef {
            index: 0,
            orient: Orient::Forward,
            loc: 0,
        },
    };
    loop {
        let sec = sc.word()?;
        let n = sc.count()?;
        match sec {
            "Locations" => brep.locations = parse_location_table(&mut sc, n)?,
            "Curve2ds" => {
                for _ in 0..n {
                    brep.curves2.push(read_curve2(&mut sc)?);
                }
            }
            "Curves" => {
                for _ in 0..n {
                    brep.curves3.push(read_curve3(&mut sc)?);
                }
            }
            "Polygon3D" | "PolygonOnTriangulations" => {
                if n > 0 {
                    return Err(format!(
                        "seção '{sec}' com {n} itens não é suportada (malha embutida no BREP)"
                    ));
                }
            }
            "Surfaces" => {
                for _ in 0..n {
                    brep.surfaces.push(read_surface(&mut sc)?);
                }
            }
            "Triangulations" => skip_triangulations(&mut sc, n)?,
            "TShapes" => {
                brep.shapes = read_shapes(&mut sc, n)?;
                break;
            }
            other => return Err(format!("seção desconhecida no BREP: '{other}'")),
        }
    }
    // depois das formas vem a raiz: "±índice localização"
    let n = brep.shapes.len();
    brep.root = read_ref(&mut sc, n)?.ok_or("falta a forma raiz no BREP")?;
    Ok(brep)
}

/// Linha de bandeiras (ex.: "0101000"): sete 0/1 colados.
fn read_flags(sc: &mut Scan) -> R<()> {
    let w = sc.word()?;
    if w.len() == 7 && w.bytes().all(|c| c == b'0' || c == b'1') {
        Ok(())
    } else {
        Err(format!("bandeiras da forma inválidas: '{w}'"))
    }
}

fn read_shapes(sc: &mut Scan, n: usize) -> R<Vec<TShape>> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = sc.word()?;
        let shape = match kind {
            "Ve" => {
                let tol = sc.real()?;
                let point = sc.v3()?;
                // representações do ponto em curvas e superfícies: "parâmetro tipo ..."
                // até o "0 0" final
                loop {
                    let _param = sc.real()?;
                    match sc.int()? {
                        0 => break,
                        1 => {
                            // ponto numa curva 3D: curva, localização
                            sc.int()?;
                            sc.int()?;
                        }
                        2 => {
                            // ponto numa curva 2D de uma superfície: curva, superfície, loc
                            for _ in 0..3 {
                                sc.int()?;
                            }
                        }
                        3 => {
                            // ponto numa superfície: segundo parâmetro, superfície, loc
                            sc.real()?;
                            sc.int()?;
                            sc.int()?;
                        }
                        t => return Err(format!("vértice com representação {t} não suportado")),
                    }
                }
                read_flags(sc)?;
                read_children(sc, n)?;
                TShape::Vertex { tol, point }
            }
            "Ed" => {
                let tol = sc.real()?;
                let _same_parameter = sc.int()?;
                let _same_range = sc.int()?;
                let degenerated = sc.int()? != 0;
                let reps = read_edge_reps(sc)?;
                read_flags(sc)?;
                let children = read_children(sc, n)?;
                TShape::Edge {
                    tol,
                    degenerated,
                    reps,
                    children,
                }
            }
            "Wi" => {
                read_flags(sc)?;
                TShape::Wire(read_children(sc, n)?)
            }
            "Fa" => {
                let natural = sc.int()? != 0;
                let tol = sc.real()?;
                let surface = sc.uint()?;
                let loc = sc.uint()?;
                // versões 2 e 3 podem trazer o índice da malha embutida aqui;
                // as bandeiras têm exatamente sete 0/1, então um inteiro
                // curto antes delas é esse índice
                if let Some(w) = sc.peek_word() {
                    if !(w.len() == 7 && w.bytes().all(|c| c == b'0' || c == b'1')) {
                        sc.word()?;
                    }
                }
                read_flags(sc)?;
                let children = read_children(sc, n)?;
                TShape::Face {
                    natural,
                    tol,
                    surface,
                    loc,
                    children,
                }
            }
            "Sh" | "So" | "CS" | "Co" => {
                read_flags(sc)?;
                let c = read_children(sc, n)?;
                match kind {
                    "Sh" => TShape::Shell(c),
                    "So" => TShape::Solid(c),
                    "CS" => TShape::CompSolid(c),
                    _ => TShape::Compound(c),
                }
            }
            other => return Err(format!("tipo de forma desconhecido no BREP: '{other}'")),
        };
        out.push(shape);
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Cilindro (raio 25, altura 70) como o FreeCAD o grava: costura, duas
    /// tampas (a de cima é a mesma face de baixo deslocada) e eixo invertido.
    pub(crate) const CILINDRO: &str = "
CASCADE Topology V1, (c) Matra-Datavision
Locations 3
1
1.000000000000000 0.000000000000000 0.000000000000000 0.000000000000000 
0.000000000000000 1.000000000000000 0.000000000000000 0.000000000000000 
0.000000000000000 0.000000000000000 1.000000000000000 0.000000000000000 
1
1.000000000000000 0.000000000000000 0.000000000000000 0.000000000000000 
0.000000000000000 1.000000000000000 0.000000000000000 0.000000000000000 
0.000000000000000 0.000000000000000 1.000000000000000 70.000000000000000 
2  2 -1 0
Curve2ds 5
1 0.00000000000000000 0.00000000000000000 0.00000000000000000 -1.00000000000000000 
1 6.28318530717958623 0.00000000000000000 0.00000000000000000 -1.00000000000000000 
2 0.00000000000000000 0.00000000000000000 1.00000000000000000 0.00000000000000000 -0.00000000000000000 1.00000000000000000 25.00000000000000000
1 0.00000000000000000 0.00000000000000000 1.00000000000000000 0.00000000000000000 
1 0.00000000000000000 -70.00000000000000000 1.00000000000000000 0.00000000000000000 
Curves 2
1 25.00000000000000000 -0.00000000000000612 0.00000000000000000 0.00000000000000000 0.00000000000000000 1.00000000000000000 
2 0.00000000000000000 0.00000000000000000 0.00000000000000000 0.00000000000000000 0.00000000000000000 1.00000000000000000 1.00000000000000000 0.00000000000000000 -0.00000000000000000 -0.00000000000000000 1.00000000000000000 0.00000000000000000 25.00000000000000000
Polygon3D 0
PolygonOnTriangulations 0
Surfaces 2
2 0.00000000000000000 0.00000000000000000 0.00000000000000000 -0.00000000000000000 -0.00000000000000000 -1.00000000000000000 1.00000000000000000 0.00000000000000000 -0.00000000000000000 -0.00000000000000000 1.00000000000000000 -0.00000000000000000 25.00000000000000000
1 0.00000000000000000 0.00000000000000000 0.00000000000000000 0.00000000000000000 0.00000000000000000 1.00000000000000000 1.00000000000000000 0.00000000000000000 -0.00000000000000000 -0.00000000000000000 1.00000000000000000 0.00000000000000000 
Triangulations 0

TShapes 9
Ve
0.000000100000000
25.000000000000000 -0.000000000000006 0.000000000000000
0 0

0101101
*
Ed
 0.000000100000000 1 1 0
1  1 0 0.000000000000000 70.000000000000000
3  1 2CN 1 0 0.000000000000000 70.000000000000000
0

0101000
+9 0 -9 2 *
Ed
 0.000000100000000 1 1 0
1  2 0 0.000000000000000 6.283185307179586
2  3 2 0 0.000000000000000 6.283185307179586
2  4 1 0 0.000000000000000 6.283185307179586
2  5 1 3 0.000000000000000 6.283185307179586
0

0101000
+9 0 -9 0 *
Wi

0101100
+8 0 -8 0 -7 0 +7 2 *
Fa
0  0.000000100000000 1 0

0111000
+6 0 *
Wi

0101100
-7 0 *
Fa
0  0.000000100000000 2 0

0111000
-4 0 *
Sh

0101100
+5 0 +3 0 -3 2 *
So

1100000
-2 0 *

+1 1 
";

    #[test]
    fn localizacao_composta_aplica_o_primeiro_item_primeiro() {
        // L1 gira 90° em Z; L2 desloca 1 em X; "2 1 1 2 1 0" = L2 depois de L1
        let txt = "1\n0 -1 0 0\n1 0 0 0\n0 0 1 0\n1\n1 0 0 1\n0 1 0 0\n0 0 1 0\n2  1 1 2 1 0\n2  2 1 1 -1 0";
        let mut sc = Scan::new(txt);
        let t = parse_location_table(&mut sc, 4).unwrap();
        // (1,0,0) gira para (0,1,0) e depois desloca para (1,1,0)
        let p = t[2].transform_point3(DVec3::X);
        assert!((p - DVec3::new(1.0, 1.0, 0.0)).length() < 1e-12, "{p:?}");
        // a outra ordem (L1^-1 depois de L2) é diferente da identidade
        let q = t[3].transform_point3(DVec3::ZERO);
        assert!((q - DVec3::new(0.0, -1.0, 0.0)).length() < 1e-12, "{q:?}");
    }

    #[test]
    fn cone_grava_o_raio_antes_do_semi_angulo() {
        let t = "3 0 0 0 0 0 1 1 0 0 0 1 0 25.0\n-0.8";
        match read_surface(&mut Scan::new(t)).unwrap() {
            Surface::Cone { r, semi_angle, .. } => {
                assert_eq!(r, 25.0);
                assert_eq!(semi_angle, -0.8);
            }
            s => panic!("{s:?}"),
        }
    }

    #[test]
    fn le_as_tabelas_do_cilindro() {
        let b = parse(CILINDRO).unwrap();
        assert_eq!(b.version, 1);
        assert_eq!(b.locations.len(), 3);
        assert_eq!(b.curves2.len(), 5);
        assert_eq!(b.curves3.len(), 2);
        assert_eq!(b.surfaces.len(), 2);
        assert_eq!(b.shapes.len(), 9);
        // localização 2 desloca 70 em Z; a 3 é a inversa dela
        assert!((b.location(2).translation - DVec3::new(0.0, 0.0, 70.0)).length() < 1e-12);
        assert!((b.location(3).translation - DVec3::new(0.0, 0.0, -70.0)).length() < 1e-12);
        assert_eq!(b.location(0), DAffine3::IDENTITY);
    }

    #[test]
    fn reconhece_superficies_e_curvas() {
        let b = parse(CILINDRO).unwrap();
        match b.surface(1).unwrap() {
            Surface::Cylinder { ax, r } => {
                assert_eq!(*r, 25.0);
                // eixo invertido: Z aponta para baixo, X e Y como no arquivo
                assert_eq!(ax.z, DVec3::new(0.0, 0.0, -1.0));
                assert_eq!(ax.x, DVec3::X);
                assert_eq!(ax.y, DVec3::Y);
            }
            s => panic!("{s:?}"),
        }
        assert!(matches!(b.surface(2), Some(Surface::Plane(_))));
        assert!(matches!(b.curve3(1), Some(Curve3::Line { .. })));
        match b.curve3(2).unwrap() {
            Curve3::Circle { r, .. } => assert_eq!(*r, 25.0),
            c => panic!("{c:?}"),
        }
        assert!(matches!(b.curve2(3), Some(Curve2::Circle { r, .. }) if *r == 25.0));
    }

    #[test]
    fn arvore_topologica_com_indices_de_tras_para_frente() {
        let b = parse(CILINDRO).unwrap();
        // a raiz é o sólido (a última forma escrita)
        assert_eq!(b.root.index, 8);
        assert!(matches!(b.shapes[b.root.index], TShape::Solid(_)));
        assert_eq!(b.root.loc, 1);
        let TShape::Solid(sh) = &b.shapes[b.root.index] else {
            unreachable!()
        };
        assert_eq!(sh[0].orient, Orient::Reversed, "casca invertida no sólido");
        let TShape::Shell(faces) = &b.shapes[sh[0].index] else {
            panic!()
        };
        assert_eq!(faces.len(), 3);
        // a tampa de cima é a mesma face de baixo, invertida e deslocada
        assert_eq!(faces[1].index, faces[2].index);
        assert_eq!(faces[2].orient, Orient::Reversed);
        assert_eq!(faces[2].loc, 2);
        assert!(matches!(
            b.shapes[faces[0].index],
            TShape::Face { surface: 1, .. }
        ));
        assert!(matches!(
            b.shapes[faces[1].index],
            TShape::Face { surface: 2, .. }
        ));
    }

    #[test]
    fn aresta_de_costura_tem_duas_curvas_2d() {
        let b = parse(CILINDRO).unwrap();
        // a aresta de costura é a de índice (do fim) 8 → posição 1
        let TShape::Edge { reps, children, .. } = &b.shapes[1] else {
            panic!()
        };
        assert_eq!(
            children.len(),
            2,
            "dois vértices (o mesmo, nas duas pontas)"
        );
        assert!(reps.iter().any(|r| matches!(
            r,
            EdgeRep::OnClosedSurface {
                pcurve1: 1,
                pcurve2: 2,
                surface: 1,
                ..
            }
        )));
        // o círculo tem uma curva 2D no cilindro com a localização inversa
        let TShape::Edge { reps, .. } = &b.shapes[2] else {
            panic!()
        };
        assert!(reps.iter().any(|r| matches!(
            r,
            EdgeRep::OnSurface {
                pcurve: 5,
                surface: 1,
                loc: 3,
                ..
            }
        )));
    }

    #[test]
    fn rejeita_texto_que_nao_e_brep() {
        assert!(parse("nada").is_err());
        assert!(parse("CASCADE Topology V9\nLocations 0\n").is_err());
        // seção desconhecida
        assert!(
            parse("CASCADE Topology V1\nFoo 1\n")
                .unwrap_err()
                .contains("desconhecida")
        );
        // forma que aponta para fora da tabela
        let ruim = CILINDRO.replace("+1 1 ", "+99 1 ");
        assert!(parse(&ruim).unwrap_err().contains("fora de"));
    }

    #[test]
    fn composicao_de_orientacoes() {
        use Orient::*;
        assert_eq!(Forward.compose(Forward), Forward);
        assert_eq!(Reversed.compose(Forward), Reversed);
        assert_eq!(Reversed.compose(Reversed), Forward);
        assert_eq!(Forward.compose(Reversed), Reversed);
        assert_eq!(Internal.compose(Reversed), Internal);
    }
}
