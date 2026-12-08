//! Importa uma placa do KiCad (`.kicad_pcb`, formato de texto em S-expressões):
//! contorno real (camada Edge.Cuts), furos de fixação e componentes (caixa do
//! "courtyard" ou das pastilhas, com altura estimada).
//!
//! O arquivo é de terceiros: o leitor limita tamanho, profundidade e número de
//! nós, e recusa números não finitos ou absurdos.

use super::{Imported, guess_height};
use crate::mold::{MountHole, PlacedMold, custom_component};
use glam::{Vec2, Vec3};

const MAX_BYTES: u64 = 64 << 20;
const MAX_PROFUNDIDADE: usize = 64;
const MAX_NOS: usize = 3_000_000;
const MAX_COORD: f64 = 1.0e5;
const MAX_COMPONENTES: usize = 4000;
const ESPESSURA_PADRAO: f32 = 1.6;

#[derive(Debug, Clone)]
enum Sx {
    Atom(String),
    List(Vec<Sx>),
}

impl Sx {
    fn atom(&self) -> Option<&str> {
        match self {
            Sx::Atom(s) => Some(s),
            _ => None,
        }
    }
    fn list(&self) -> Option<&[Sx]> {
        match self {
            Sx::List(l) => Some(l),
            _ => None,
        }
    }
    fn num(&self) -> Option<f64> {
        let v: f64 = self.atom()?.parse().ok()?;
        (v.is_finite() && v.abs() <= MAX_COORD).then_some(v)
    }
}

fn parse(text: &str) -> Result<Sx, String> {
    let b = text.as_bytes();
    let (mut i, mut nos) = (0usize, 0usize);
    let mut pilha: Vec<Vec<Sx>> = vec![vec![]];
    while i < b.len() {
        match b[i] {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'(' => {
                if pilha.len() > MAX_PROFUNDIDADE {
                    return Err("arquivo com aninhamento profundo demais".into());
                }
                pilha.push(vec![]);
                i += 1;
            }
            b')' => {
                if pilha.len() < 2 {
                    return Err("parêntese fechando sem abrir".into());
                }
                let l = pilha.pop().unwrap();
                pilha.last_mut().unwrap().push(Sx::List(l));
                i += 1;
            }
            b'"' => {
                let mut s = String::new();
                i += 1;
                let ini = i;
                let mut esc = false;
                let mut buf: Vec<u8> = vec![];
                while i < b.len() {
                    let c = b[i];
                    if esc {
                        buf.push(c);
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'"' {
                        break;
                    } else {
                        buf.push(c);
                    }
                    i += 1;
                }
                if i >= b.len() {
                    return Err(format!("texto sem fechar aspas (posição {ini})"));
                }
                s.push_str(&String::from_utf8_lossy(&buf));
                i += 1;
                pilha.last_mut().unwrap().push(Sx::Atom(s));
            }
            _ => {
                let ini = i;
                while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | b'(' | b')') {
                    i += 1;
                }
                pilha
                    .last_mut()
                    .unwrap()
                    .push(Sx::Atom(String::from_utf8_lossy(&b[ini..i]).to_string()));
            }
        }
        nos += 1;
        if nos > MAX_NOS {
            return Err("arquivo grande demais".into());
        }
    }
    if pilha.len() != 1 {
        return Err("parênteses sem fechar".into());
    }
    let raiz = pilha.pop().unwrap();
    raiz.into_iter()
        .next()
        .ok_or_else(|| "arquivo vazio".to_string())
}

fn cabeca(l: &[Sx]) -> Option<&str> {
    l.first().and_then(Sx::atom)
}

fn filhos<'a>(l: &'a [Sx], nome: &'a str) -> impl Iterator<Item = &'a [Sx]> {
    l.iter()
        .filter_map(Sx::list)
        .filter(move |c| cabeca(c) == Some(nome))
}

fn par(l: &[Sx], nome: &str) -> Option<Vec2> {
    let c = filhos(l, nome).next()?;
    Some(Vec2::new(c.get(1)?.num()? as f32, c.get(2)?.num()? as f32))
}

fn camada(l: &[Sx]) -> &str {
    filhos(l, "layer")
        .next()
        .and_then(|c| c.get(1))
        .and_then(Sx::atom)
        .unwrap_or("")
}

/// Pontos de um arco por três pontos (início, meio, fim).
fn arco_por_tres(a: Vec2, m: Vec2, c: Vec2) -> Vec<Vec2> {
    let (d1, d2) = (m - a, c - m);
    let den = 2.0 * d1.perp_dot(d2);
    if den.abs() < 1e-9 {
        return vec![a, c];
    }
    let (s1, s2) = ((a + m) / 2.0, (m + c) / 2.0);
    // centro: interseção das mediatrizes
    let n1 = Vec2::new(-d1.y, d1.x);
    let n2 = Vec2::new(-d2.y, d2.x);
    let t = (s2 - s1).perp_dot(n2) / n1.perp_dot(n2);
    let centro = s1 + n1 * t;
    let r = centro.distance(a);
    let (ang_a, ang_m, ang_c) = (
        (a - centro).to_angle(),
        (m - centro).to_angle(),
        (c - centro).to_angle(),
    );
    let tau = std::f32::consts::TAU;
    let ccw = |de: f32, para: f32| (para - de).rem_euclid(tau);
    // o sentido é o que passa pelo ponto do meio
    let (varre, sinal) = if ccw(ang_a, ang_m) < ccw(ang_a, ang_c) {
        (ccw(ang_a, ang_c), 1.0)
    } else {
        (ccw(ang_c, ang_a), -1.0)
    };
    let n = ((varre / tau * 64.0).ceil() as usize).clamp(4, 96);
    (0..=n)
        .map(|k| centro + Vec2::from_angle(ang_a + sinal * varre * k as f32 / n as f32) * r)
        .collect()
}

/// Segmentos do contorno (camada Edge.Cuts) como polilinhas abertas ou fechadas.
fn pedacos_do_contorno(raiz: &[Sx]) -> Vec<(Vec<Vec2>, bool)> {
    let mut out = vec![];
    for it in raiz.iter().filter_map(Sx::list) {
        let Some(h) = cabeca(it) else { continue };
        if !matches!(
            h,
            "gr_line" | "gr_arc" | "gr_rect" | "gr_circle" | "gr_poly"
        ) || camada(it) != "Edge.Cuts"
        {
            continue;
        }
        match h {
            "gr_line" => {
                if let (Some(a), Some(b)) = (par(it, "start"), par(it, "end")) {
                    out.push((vec![a, b], false));
                }
            }
            "gr_arc" => {
                let (Some(a), Some(c)) = (par(it, "start"), par(it, "end")) else {
                    continue;
                };
                if let Some(m) = par(it, "mid") {
                    out.push((arco_por_tres(a, m, c), false));
                } else if let Some(ang) = filhos(it, "angle")
                    .next()
                    .and_then(|x| x.get(1))
                    .and_then(Sx::num)
                {
                    // formato antigo: start = centro, end = ponto inicial, angle = abertura
                    let r = (c - a).length();
                    let a0 = (c - a).to_angle();
                    let n = ((ang.abs() / 360.0 * 64.0).ceil() as usize).clamp(4, 96);
                    let pts = (0..=n)
                        .map(|k| {
                            a + Vec2::from_angle(
                                a0 + (ang as f32).to_radians() * k as f32 / n as f32,
                            ) * r
                        })
                        .collect();
                    out.push((pts, false));
                }
            }
            "gr_rect" => {
                if let (Some(a), Some(b)) = (par(it, "start"), par(it, "end")) {
                    out.push((vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)], true));
                }
            }
            "gr_circle" => {
                if let (Some(c), Some(e)) = (par(it, "center"), par(it, "end")) {
                    let r = c.distance(e);
                    out.push((
                        (0..64)
                            .map(|k| {
                                c + Vec2::from_angle(k as f32 / 64.0 * std::f32::consts::TAU) * r
                            })
                            .collect(),
                        true,
                    ));
                }
            }
            _ => {
                if let Some(p) = filhos(it, "pts").next() {
                    let v: Vec<Vec2> = p
                        .iter()
                        .filter_map(Sx::list)
                        .filter(|x| cabeca(x) == Some("xy"))
                        .filter_map(|x| {
                            Some(Vec2::new(x.get(1)?.num()? as f32, x.get(2)?.num()? as f32))
                        })
                        .collect();
                    if v.len() >= 3 {
                        out.push((v, true));
                    }
                }
            }
        }
    }
    out
}

/// Junta os pedaços em contornos fechados (pontas a menos de 0,02 mm).
fn fechar_contornos(mut pedacos: Vec<(Vec<Vec2>, bool)>) -> Vec<Vec<Vec2>> {
    let mut fechados: Vec<Vec<Vec2>> = vec![];
    for (p, f) in pedacos.iter_mut() {
        if *f {
            fechados.push(std::mem::take(p));
        }
    }
    let mut abertos: Vec<Vec<Vec2>> = pedacos
        .into_iter()
        .filter(|(p, f)| !f && p.len() >= 2)
        .map(|(p, _)| p)
        .collect();
    const TOL: f32 = 0.02;
    while let Some(mut atual) = abertos.pop() {
        loop {
            if atual.len() > 2 && atual[0].distance(*atual.last().unwrap()) < TOL {
                atual.pop();
                fechados.push(atual);
                break;
            }
            let fim = *atual.last().unwrap();
            let prox = abertos
                .iter()
                .position(|o| o[0].distance(fim) < TOL || o.last().unwrap().distance(fim) < TOL);
            match prox {
                Some(k) => {
                    let mut o = abertos.remove(k);
                    if o[0].distance(fim) >= TOL {
                        o.reverse();
                    }
                    atual.extend(o.into_iter().skip(1));
                }
                None => break, // contorno aberto: descartado
            }
        }
    }
    fechados.retain(|p| p.len() >= 3);
    fechados
}

fn area(p: &[Vec2]) -> f32 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f32>()
        / 2.0
}

fn gira(p: Vec2, graus: f32) -> Vec2 {
    let (s, c) = graus.to_radians().sin_cos();
    // KiCad: eixo Y para baixo, rotação positiva anti-horária na tela
    Vec2::new(p.x * c + p.y * s, -p.x * s + p.y * c)
}

struct Pegada {
    nome: String,
    ref_: String,
    pos: Vec2,
    rot: f32,
    costas: bool,
    caixa: Option<(Vec2, Vec2)>,
    furos: Vec<(Vec2, f32)>,
}

fn ler_pegada(it: &[Sx]) -> Option<Pegada> {
    let nome = it.get(1)?.atom()?.to_string();
    let at = filhos(it, "at").next()?;
    let pos = Vec2::new(at.get(1)?.num()? as f32, at.get(2)?.num()? as f32);
    let rot = at.get(3).and_then(Sx::num).unwrap_or(0.0) as f32;
    let costas = camada(it).starts_with('B');
    let ref_ = filhos(it, "property")
        .find(|p| p.get(1).and_then(Sx::atom) == Some("Reference"))
        .and_then(|p| p.get(2))
        .and_then(Sx::atom)
        .or_else(|| {
            filhos(it, "fp_text")
                .find(|t| t.get(1).and_then(Sx::atom) == Some("reference"))
                .and_then(|t| t.get(2))
                .and_then(Sx::atom)
        })
        .unwrap_or("?")
        .to_string();
    let lado = |v: Vec2| gira(if costas { Vec2::new(-v.x, v.y) } else { v }, rot);
    let mut pts_court: Vec<Vec2> = vec![];
    let mut pts_pad: Vec<Vec2> = vec![];
    let mut furos = vec![];
    for c in it.iter().filter_map(Sx::list) {
        let Some(h) = cabeca(c) else { continue };
        match h {
            "fp_line" | "fp_rect" | "fp_circle" | "fp_arc" | "fp_poly"
                if camada(c).ends_with("CrtYd") =>
            {
                for nome in ["start", "end", "center", "mid"] {
                    if let Some(p) = par(c, nome) {
                        pts_court.push(lado(p));
                    }
                }
                if let Some(p) = filhos(c, "pts").next() {
                    for x in p
                        .iter()
                        .filter_map(Sx::list)
                        .filter(|x| cabeca(x) == Some("xy"))
                    {
                        if let (Some(a), Some(b)) =
                            (x.get(1).and_then(Sx::num), x.get(2).and_then(Sx::num))
                        {
                            pts_court.push(lado(Vec2::new(a as f32, b as f32)));
                        }
                    }
                }
                if h == "fp_circle"
                    && let (Some(ce), Some(e)) = (par(c, "center"), par(c, "end"))
                {
                    let r = ce.distance(e);
                    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                        pts_court.push(lado(ce + d * r));
                    }
                }
            }
            "pad" => {
                let (Some(a), Some(s)) = (par(c, "at"), par(c, "size")) else {
                    continue;
                };
                for d in [
                    Vec2::new(-1.0, -1.0),
                    Vec2::new(1.0, -1.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(-1.0, 1.0),
                ] {
                    pts_pad.push(lado(a + d * s / 2.0));
                }
                let tipo = c.get(2).and_then(Sx::atom).unwrap_or("");
                let broca = filhos(c, "drill")
                    .next()
                    .and_then(|d| d.iter().skip(1).find_map(Sx::num))
                    .unwrap_or(0.0) as f32;
                if tipo == "np_thru_hole" && broca >= 1.5 {
                    furos.push((lado(a) + pos, broca));
                }
            }
            _ => {}
        }
    }
    let pontos = if pts_court.len() >= 2 {
        pts_court
    } else {
        pts_pad
    };
    let caixa = (pontos.len() >= 2).then(|| {
        pontos.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| {
            (l.min(*p + pos), h.max(*p + pos))
        })
    });
    Some(Pegada {
        nome,
        ref_,
        pos,
        rot,
        costas,
        caixa,
        furos,
    })
}

/// Lê o texto de um `.kicad_pcb`.
pub fn parse_kicad_pcb(text: &str) -> Result<Imported, String> {
    let raiz = parse(text)?;
    let r = raiz.list().ok_or("não é um arquivo do KiCad")?;
    if cabeca(r) != Some("kicad_pcb") {
        return Err("não é um .kicad_pcb (falta o cabeçalho kicad_pcb)".into());
    }
    let espessura = filhos(r, "general")
        .next()
        .and_then(|g| filhos(g, "thickness").next())
        .and_then(|t| t.get(1))
        .and_then(Sx::num)
        .map_or(ESPESSURA_PADRAO, |v| v as f32)
        .clamp(0.2, 10.0);
    let mut contornos = fechar_contornos(pedacos_do_contorno(r));
    contornos.sort_by(|a, b| area(b).abs().total_cmp(&area(a).abs()));
    let contorno = contornos.first().cloned();
    let (minp, maxp) = contorno.as_ref().map_or((Vec2::ZERO, Vec2::ZERO), |c| {
        c.iter()
            .fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)))
    });
    let mut pegadas: Vec<Pegada> = vec![];
    let mut ignorados = 0usize;
    for it in r.iter().filter_map(Sx::list) {
        if matches!(cabeca(it), Some("footprint" | "module")) {
            if pegadas.len() >= MAX_COMPONENTES {
                ignorados += 1;
                continue;
            }
            match ler_pegada(it) {
                Some(p) => pegadas.push(p),
                None => ignorados += 1,
            }
        }
    }
    // sem contorno desenhado: usa a caixa que envolve os componentes
    let (minp, maxp, contorno) = if contorno.is_some() {
        (minp, maxp, contorno)
    } else {
        let caixas: Vec<(Vec2, Vec2)> = pegadas.iter().filter_map(|p| p.caixa).collect();
        if caixas.is_empty() {
            return Err("não achei o contorno da placa (Edge.Cuts) nem componentes".into());
        }
        let (l, h) = caixas
            .iter()
            .fold((Vec2::MAX, Vec2::MIN), |(l, h), (a, b)| {
                (l.min(*a), h.max(*b))
            });
        (l, h, None)
    };
    let (w, d) = (maxp.x - minp.x, maxp.y - minp.y);
    if !(w > 1.0 && d > 1.0 && w < 2000.0 && d < 2000.0) {
        return Err(format!(
            "medidas da placa fora do razoável ({w:.1} × {d:.1} mm)"
        ));
    }
    let mut placa = PlacedMold::new(custom_component("PCB (KiCad)", Vec3::new(w, espessura, d)));
    if let Some(c) = &contorno {
        let mut pts: Vec<Vec2> = c.iter().map(|p| *p - minp).collect();
        if area(&pts) < 0.0 {
            pts.reverse();
        }
        placa.comp.outline = pts;
    }
    let mut molds = vec![];
    let mut holes = 0usize;
    let mut sem_tamanho = vec![];
    for p in &pegadas {
        for (c, dia) in &p.furos {
            let l = *c - minp;
            if l.x >= 0.0 && l.y >= 0.0 && l.x <= w && l.y <= d {
                placa.comp.holes.push(MountHole {
                    mark: true,
                    x: l.x,
                    z: l.y,
                    diameter: *dia,
                });
                holes += 1;
            }
        }
        if p.nome.contains("MountingHole") || !p.furos.is_empty() {
            continue; // furo de fixação, não componente
        }
        let Some((lo, hi)) = p.caixa else {
            sem_tamanho.push(p.ref_.clone());
            continue;
        };
        let altura = guess_height(&p.nome, "", &p.nome).clamp(0.5, 40.0);
        let (lo, hi) = (lo - minp, hi - minp);
        let tam = Vec3::new((hi.x - lo.x).max(0.5), altura, (hi.y - lo.y).max(0.5));
        let mut c = custom_component(
            &format!(
                "{} · {}",
                p.ref_,
                p.nome.rsplit(':').next().unwrap_or(&p.nome)
            ),
            tam,
        );
        c.height_guessed = true;
        let mut m = PlacedMold::new(c);
        let y = if p.costas { -altura } else { espessura };
        m.pos = Vec3::new(lo.x, y, lo.y);
        let _ = (p.pos, p.rot);
        molds.push(m);
    }
    molds.insert(0, placa);
    Ok(Imported {
        molds,
        missing: sem_tamanho,
        skipped: ignorados + contornos.len().saturating_sub(1),
        wires: 0,
        board: Some((w, d)),
        holes,
        nets: vec![],
    })
}

/// Importa um arquivo `.kicad_pcb`.
pub fn import_kicad_pcb(path: &std::path::Path) -> Result<Imported, String> {
    let texto = crate::safeio::ler_texto(path, MAX_BYTES)?;
    parse_kicad_pcb(&texto)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Placa em L de 60 × 40 mm, com um resistor em cima, um chip atrás e um furo.
    pub(crate) const AMOSTRA: &str = r#"(kicad_pcb (version 20221018) (generator pcbnew)
  (general (thickness 1.6))
  (gr_line (start 100 100) (end 160 100) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 160 100) (end 160 115) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 160 115) (end 125 115) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 125 115) (end 125 140) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 125 140) (end 100 140) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 100 140) (end 100 100) (layer "Edge.Cuts") (width 0.1))
  (gr_line (start 0 0) (end 5 5) (layer "F.SilkS") (width 0.1))
  (footprint "Resistor_SMD:R_0805_2012Metric" (layer "F.Cu") (at 110 110 90)
    (property "Reference" "R1")
    (fp_rect (start -1.7 -1) (end 1.7 1) (layer "F.CrtYd"))
    (pad "1" smd roundrect (at -1 0) (size 1 1.3) (layers "F.Cu")))
  (footprint "Package_QFP:LQFP-48" (layer "B.Cu") (at 115 120)
    (property "Reference" "U1")
    (fp_rect (start -5 -5) (end 5 5) (layer "B.CrtYd")))
  (footprint "MountingHole:MountingHole_3.2mm_M3" (layer "F.Cu") (at 104 104)
    (property "Reference" "H1")
    (pad "" np_thru_hole circle (at 0 0) (size 3.2 3.2) (drill 3.2) (layers "*.Cu")))
)"#;

    #[test]
    fn le_contorno_em_l_componentes_e_furo() {
        let i = parse_kicad_pcb(AMOSTRA).unwrap();
        assert_eq!(i.board, Some((60.0, 40.0)));
        assert_eq!(i.holes, 1);
        let placa = &i.molds[0];
        assert_eq!(placa.comp.outline.len(), 6, "{:?}", placa.comp.outline);
        assert!((placa.comp.size.y - 1.6).abs() < 1e-4);
        let a = area(&placa.comp.outline);
        assert!((a - (60.0 * 15.0 + 25.0 * 25.0)).abs() < 1e-2, "área {a}");
        assert_eq!(placa.comp.holes.len(), 1);
        assert!(
            (placa.comp.holes[0].x - 4.0).abs() < 1e-3
                && (placa.comp.holes[0].z - 4.0).abs() < 1e-3
        );
        // resistor em cima da placa, chip embaixo; o furo não vira componente
        assert_eq!(i.molds.len(), 3, "placa + R1 + U1");
        let r1 = i
            .molds
            .iter()
            .find(|m| m.comp.name.starts_with("R1"))
            .unwrap();
        assert!((r1.pos.y - 1.6).abs() < 1e-4);
        let u1 = i
            .molds
            .iter()
            .find(|m| m.comp.name.starts_with("U1"))
            .unwrap();
        assert!(u1.pos.y < 0.0, "componente de trás fica sob a placa");
        assert!((u1.comp.size.x - 10.0).abs() < 1e-3);
        // o resistor foi girado 90°: a caixa 3,4 × 2 vira 2 × 3,4
        assert!(
            (r1.comp.size.x - 2.0).abs() < 1e-3 && (r1.comp.size.z - 3.4).abs() < 1e-3,
            "{:?}",
            r1.comp.size
        );
    }

    #[test]
    fn arcos_e_retangulos_formam_contorno_fechado() {
        let t = r#"(kicad_pcb (general (thickness 1.2))
          (gr_arc (start 10 0) (mid 0 10) (end -10 0) (layer "Edge.Cuts"))
          (gr_line (start -10 0) (end 10 0) (layer "Edge.Cuts")))"#;
        let i = parse_kicad_pcb(t).unwrap();
        let (w, d) = i.board.unwrap();
        assert!(
            (w - 20.0).abs() < 0.1 && (d - 10.0).abs() < 0.1,
            "{w} x {d}"
        ); // meia lua
        assert!((i.molds[0].comp.size.y - 1.2).abs() < 1e-4);
        let r = r#"(kicad_pcb (gr_rect (start 0 0) (end 30 20) (layer "Edge.Cuts")))"#;
        assert_eq!(parse_kicad_pcb(r).unwrap().board, Some((30.0, 20.0)));
        let c = r#"(kicad_pcb (gr_circle (center 0 0) (end 12 0) (layer "Edge.Cuts")))"#;
        let (w, _) = parse_kicad_pcb(c).unwrap().board.unwrap();
        assert!((w - 24.0).abs() < 0.2);
    }

    #[test]
    fn contorno_aberto_ou_sem_nada_e_recusado_com_mensagem() {
        assert!(
            parse_kicad_pcb("(kicad_pcb)")
                .err()
                .unwrap()
                .contains("contorno")
        );
        assert!(
            parse_kicad_pcb("(outra_coisa)")
                .err()
                .unwrap()
                .contains("kicad_pcb")
        );
        assert!(parse_kicad_pcb("").is_err());
        assert!(parse_kicad_pcb("(kicad_pcb (gr_line").is_err());
        // coordenadas absurdas não passam
        let t = r#"(kicad_pcb (gr_rect (start 0 0) (end 1e30 20) (layer "Edge.Cuts")))"#;
        assert!(parse_kicad_pcb(t).is_err());
    }

    #[test]
    fn entradas_hostis_nao_quebram() {
        let fundo = "(".repeat(200) + &")".repeat(200);
        assert!(parse_kicad_pcb(&format!("(kicad_pcb {fundo})")).is_err());
        let mut rnd = 0x1234_5678_9abc_def0u64;
        for _ in 0..3000 {
            let mut b: Vec<u8> = AMOSTRA.bytes().collect();
            for _ in 0..8 {
                rnd ^= rnd << 13;
                rnd ^= rnd >> 7;
                rnd ^= rnd << 17;
                let i = (rnd % b.len() as u64) as usize;
                b[i] = rnd as u8;
            }
            let _ = parse_kicad_pcb(&String::from_utf8_lossy(&b));
        }
    }

    #[test]
    fn caixa_gerada_acompanha_o_contorno_importado() {
        let i = parse_kicad_pcb(AMOSTRA).unwrap();
        let p = crate::enclosure::EncParams::default();
        let g = crate::enclosure::generate(&i.molds, &p, crate::enclosure::Part::Base, 1).unwrap();
        let externo = g
            .shapes
            .iter()
            .find(|(v, s)| {
                *v == crate::sketch::ViewKind::Top && s.op == crate::sketch::Op::Add && s.auto
            })
            .unwrap();
        assert!(
            matches!(&externo.1.geom, crate::sketch::Geometry::Poly { pts, .. } if pts.len() > 8)
        );
    }
}
