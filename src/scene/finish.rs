//! Acabamentos aplicados numa face: texto gravado ou em relevo, grades de
//! ventilação e texturas de pontos. Tudo vira formas 2D comuns (Corta/Une),
//! portanto entram no sólido e no STL exportado.

use crate::sketch::{Corner, Geometry, Op};
use glam::Vec2;

/// Limite de formas por aplicação, para não travar a geração do sólido.
pub(crate) const MAX_SHAPES: usize = 600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FinishKind {
    Text,
    Slots,
    Dots,
}

impl FinishKind {
    pub(crate) const ALL: [FinishKind; 3] = [FinishKind::Text, FinishKind::Slots, FinishKind::Dots];

    pub(crate) fn label(self) -> &'static str {
        match self {
            FinishKind::Text => "Texto",
            FinishKind::Slots => "Ventilação (fendas)",
            FinishKind::Dots => "Textura de pontos",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FinishSpec {
    pub(crate) kind: FinishKind,
    pub(crate) text: String,
    /// Altura das letras (mm).
    pub(crate) text_h: f32,
    /// Relevo (une) em vez de gravado (corta).
    pub(crate) emboss: bool,
    /// Profundidade da gravação ou altura do relevo (mm).
    pub(crate) depth: f32,
    pub(crate) cols: u32,
    pub(crate) rows: u32,
    /// Comprimento da fenda ou diâmetro do ponto.
    pub(crate) size_a: f32,
    /// Largura da fenda.
    pub(crate) size_b: f32,
    /// Distância centro a centro na horizontal e na vertical.
    pub(crate) pitch_x: f32,
    pub(crate) pitch_y: f32,
    /// Fendas na vertical.
    pub(crate) vertical: bool,
}

impl Default for FinishSpec {
    fn default() -> Self {
        Self {
            kind: FinishKind::Text,
            text: "ECHOES".into(),
            text_h: 6.0,
            emboss: false,
            depth: 0.6,
            cols: 1,
            rows: 1,
            size_a: 12.0,
            size_b: 2.0,
            pitch_x: 4.0,
            pitch_y: 4.0,
            vertical: false,
        }
    }
}

impl FinishSpec {
    /// Troca o tipo aplicando medidas iniciais sensatas para ele.
    pub(crate) fn set_kind(&mut self, kind: FinishKind) {
        self.kind = kind;
        match kind {
            FinishKind::Text => {
                self.depth = 0.6;
            }
            FinishKind::Slots => {
                self.emboss = false;
                self.depth = 3.0;
                (self.cols, self.rows) = (1, 5);
                (self.size_a, self.size_b) = (14.0, 2.0);
                (self.pitch_x, self.pitch_y) = (4.0, 4.0);
            }
            FinishKind::Dots => {
                self.depth = 0.5;
                (self.cols, self.rows) = (8, 6);
                (self.size_a, self.size_b) = (1.6, 1.6);
                (self.pitch_x, self.pitch_y) = (3.0, 3.0);
            }
        }
    }

    /// Estilos prontos para começar.
    pub(crate) fn presets() -> Vec<(&'static str, FinishSpec)> {
        let base = FinishSpec::default();
        let mut vent = base.clone();
        vent.set_kind(FinishKind::Slots);
        let mut grill = vent.clone();
        grill.vertical = true;
        (grill.cols, grill.rows) = (6, 1);
        let mut dots = base.clone();
        dots.set_kind(FinishKind::Dots);
        let mut logo = base.clone();
        logo.emboss = true;
        logo.text_h = 8.0;
        logo.depth = 0.8;
        vec![
            ("Texto gravado", base),
            ("Título em relevo", logo),
            ("Ventilação horizontal", vent),
            ("Grade vertical", grill),
            ("Textura de pontos", dots),
        ]
    }

    pub(crate) fn op(&self) -> Op {
        if self.emboss { Op::Join } else { Op::Cut }
    }

    /// Faixa de profundidade (eixo da face) para uma face em `anchor`, com
    /// normal para fora de sinal `sign`. Gravar entra no sólido; relevo sai.
    pub(crate) fn span(&self, anchor: f32, sign: f32) -> (f32, f32) {
        let d = self.depth.abs().max(0.05);
        match (self.emboss, sign >= 0.0) {
            (false, true) => (anchor - d, anchor + 1.0),
            (false, false) => (anchor - 1.0, anchor + d),
            (true, true) => (anchor - 0.05, anchor + d),
            (true, false) => (anchor - d, anchor + 0.05),
        }
    }

    /// Formas centradas em `at`. `mirror` espelha o texto (faces voltadas
    /// para trás ou para baixo) para que leia certo vista de fora.
    pub(crate) fn shapes(&self, at: Vec2, mirror: bool) -> Vec<Geometry> {
        let mut out = match self.kind {
            FinishKind::Text => text_rects(&self.text, self.text_h, mirror)
                .into_iter()
                .map(|(a, b)| Geometry::Rect {
                    min: at + a,
                    max: at + b,
                    corner: Corner::default(),
                })
                .collect(),
            FinishKind::Slots | FinishKind::Dots => self.grid(at),
        };
        out.truncate(MAX_SHAPES);
        out
    }

    fn grid(&self, at: Vec2) -> Vec<Geometry> {
        let (cols, rows) = (
            self.cols.clamp(1, 40) as usize,
            self.rows.clamp(1, 40) as usize,
        );
        let px = self.pitch_x.abs().max(0.2);
        let py = self.pitch_y.abs().max(0.2);
        let origin = at
            - Vec2::new(
                px * (cols as f32 - 1.0) / 2.0,
                py * (rows as f32 - 1.0) / 2.0,
            );
        let mut out = Vec::with_capacity(cols * rows);
        for r in 0..rows {
            for c in 0..cols {
                let center = origin + Vec2::new(px * c as f32, py * r as f32);
                out.push(match self.kind {
                    FinishKind::Dots => Geometry::Circle {
                        center,
                        radius: self.size_a.abs().max(0.1) / 2.0,
                    },
                    _ => {
                        let width = self.size_b.abs().max(0.1);
                        Geometry::Slot {
                            center,
                            length: self.size_a.abs().max(width),
                            width,
                            angle: if self.vertical {
                                std::f32::consts::FRAC_PI_2
                            } else {
                                0.0
                            },
                        }
                    }
                });
            }
        }
        out
    }
}

/// Linhas da letra (7 linhas, 5 colunas; bit mais alto = esquerda).
fn glyph(c: char) -> [u8; 7] {
    let c = match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'é' | 'ê' | 'è' | 'É' | 'Ê' | 'È' => 'E',
        'í' | 'î' | 'Í' | 'Î' => 'I',
        'ó' | 'ô' | 'õ' | 'ò' | 'Ó' | 'Ô' | 'Õ' | 'Ò' => 'O',
        'ú' | 'û' | 'ü' | 'Ú' | 'Û' | 'Ü' => 'U',
        'ç' | 'Ç' => 'C',
        c => c.to_ascii_uppercase(),
    };
    let rows: [&str; 7] = match c {
        'A' => [
            "01110", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        'B' => [
            "11110", "10001", "10001", "11110", "10001", "10001", "11110",
        ],
        'C' => [
            "01110", "10001", "10000", "10000", "10000", "10001", "01110",
        ],
        'D' => [
            "11110", "10001", "10001", "10001", "10001", "10001", "11110",
        ],
        'E' => [
            "11111", "10000", "10000", "11110", "10000", "10000", "11111",
        ],
        'F' => [
            "11111", "10000", "10000", "11110", "10000", "10000", "10000",
        ],
        'G' => [
            "01110", "10001", "10000", "10111", "10001", "10001", "01111",
        ],
        'H' => [
            "10001", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        'I' => [
            "01110", "00100", "00100", "00100", "00100", "00100", "01110",
        ],
        'J' => [
            "00111", "00010", "00010", "00010", "00010", "10010", "01100",
        ],
        'K' => [
            "10001", "10010", "10100", "11000", "10100", "10010", "10001",
        ],
        'L' => [
            "10000", "10000", "10000", "10000", "10000", "10000", "11111",
        ],
        'M' => [
            "10001", "11011", "10101", "10101", "10001", "10001", "10001",
        ],
        'N' => [
            "10001", "10001", "11001", "10101", "10011", "10001", "10001",
        ],
        'O' => [
            "01110", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
        'P' => [
            "11110", "10001", "10001", "11110", "10000", "10000", "10000",
        ],
        'Q' => [
            "01110", "10001", "10001", "10001", "10101", "10010", "01101",
        ],
        'R' => [
            "11110", "10001", "10001", "11110", "10100", "10010", "10001",
        ],
        'S' => [
            "01111", "10000", "10000", "01110", "00001", "00001", "11110",
        ],
        'T' => [
            "11111", "00100", "00100", "00100", "00100", "00100", "00100",
        ],
        'U' => [
            "10001", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
        'V' => [
            "10001", "10001", "10001", "10001", "10001", "01010", "00100",
        ],
        'W' => [
            "10001", "10001", "10001", "10101", "10101", "10101", "01010",
        ],
        'X' => [
            "10001", "10001", "01010", "00100", "01010", "10001", "10001",
        ],
        'Y' => [
            "10001", "10001", "01010", "00100", "00100", "00100", "00100",
        ],
        'Z' => [
            "11111", "00001", "00010", "00100", "01000", "10000", "11111",
        ],
        '0' => [
            "01110", "10001", "10011", "10101", "11001", "10001", "01110",
        ],
        '1' => [
            "00100", "01100", "00100", "00100", "00100", "00100", "01110",
        ],
        '2' => [
            "01110", "10001", "00001", "00010", "00100", "01000", "11111",
        ],
        '3' => [
            "11110", "00001", "00001", "01110", "00001", "00001", "11110",
        ],
        '4' => [
            "00010", "00110", "01010", "10010", "11111", "00010", "00010",
        ],
        '5' => [
            "11111", "10000", "11110", "00001", "00001", "10001", "01110",
        ],
        '6' => [
            "00110", "01000", "10000", "11110", "10001", "10001", "01110",
        ],
        '7' => [
            "11111", "00001", "00010", "00100", "01000", "01000", "01000",
        ],
        '8' => [
            "01110", "10001", "10001", "01110", "10001", "10001", "01110",
        ],
        '9' => [
            "01110", "10001", "10001", "01111", "00001", "00010", "01100",
        ],
        '-' => [
            "00000", "00000", "00000", "11111", "00000", "00000", "00000",
        ],
        '_' => [
            "00000", "00000", "00000", "00000", "00000", "00000", "11111",
        ],
        '.' => [
            "00000", "00000", "00000", "00000", "00000", "01100", "01100",
        ],
        ':' => [
            "00000", "01100", "01100", "00000", "01100", "01100", "00000",
        ],
        '+' => [
            "00000", "00100", "00100", "11111", "00100", "00100", "00000",
        ],
        '/' => [
            "00001", "00001", "00010", "00100", "01000", "10000", "10000",
        ],
        '!' => [
            "00100", "00100", "00100", "00100", "00100", "00000", "00100",
        ],
        '?' => [
            "01110", "10001", "00001", "00010", "00100", "00000", "00100",
        ],
        _ => ["00000"; 7],
    };
    let mut out = [0u8; 7];
    for (o, r) in out.iter_mut().zip(rows) {
        *o = u8::from_str_radix(r, 2).unwrap_or(0);
    }
    out
}

/// Retângulos (min, max) do texto, centralizado na origem. Cada linha de
/// pixels contínuos vira um único retângulo; `mirror` inverte da esquerda
/// para a direita. Caracteres desconhecidos viram espaço.
pub(crate) fn text_rects(text: &str, height: f32, mirror: bool) -> Vec<(Vec2, Vec2)> {
    let chars: Vec<char> = text.chars().take(40).collect();
    if chars.is_empty() {
        return vec![];
    }
    let px = height.abs().max(0.5) / 7.0;
    let advance = 6.0; // 5 colunas + 1 de espaço
    let total_w = (chars.len() as f32 * advance - 1.0) * px;
    let mut out = vec![];
    for (ci, ch) in chars.iter().enumerate() {
        let g = glyph(*ch);
        for (row, bits) in g.iter().enumerate() {
            let mut col = 0;
            while col < 5 {
                if bits >> (4 - col) & 1 == 0 {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < 5 && bits >> (4 - col) & 1 == 1 {
                    col += 1;
                }
                let x0 = (ci as f32 * advance + start as f32) * px - total_w / 2.0;
                let x1 = (ci as f32 * advance + col as f32) * px - total_w / 2.0;
                // linha 0 é o topo
                let y1 = (3.5 - row as f32) * px;
                let y0 = y1 - px;
                let (a, b) = if mirror { (-x1, -x0) } else { (x0, x1) };
                out.push((Vec2::new(a, y0), Vec2::new(b, y1)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch::Shape;

    fn bounds(rects: &[(Vec2, Vec2)]) -> (Vec2, Vec2) {
        let lo = rects.iter().fold(Vec2::splat(f32::MAX), |a, r| a.min(r.0));
        let hi = rects.iter().fold(Vec2::splat(f32::MIN), |a, r| a.max(r.1));
        (lo, hi)
    }

    #[test]
    fn texto_tem_a_altura_pedida_e_fica_centrado() {
        let r = text_rects("HH", 7.0, false);
        let (lo, hi) = bounds(&r);
        assert!(((hi.y - lo.y) - 7.0).abs() < 1e-4, "{lo:?} {hi:?}");
        assert!((lo.x + hi.x).abs() < 1e-4, "centrado: {lo:?} {hi:?}");
        // 2 letras: 11 colunas de 1 mm
        assert!(((hi.x - lo.x) - 11.0).abs() < 1e-4);
    }

    #[test]
    fn espelhar_inverte_a_ordem_das_letras() {
        let a = text_rects("LT", 7.0, false);
        let b = text_rects("LT", 7.0, true);
        assert_eq!(a.len(), b.len());
        // o "L" tem a barra vertical à esquerda; espelhado fica à direita
        let first_a = a.iter().map(|r| r.0.x).fold(f32::MAX, f32::min);
        let last_b = b.iter().map(|r| r.1.x).fold(f32::MIN, f32::max);
        assert!((first_a + last_b).abs() < 1e-4);
    }

    #[test]
    fn minusculas_acentos_e_desconhecidos_nao_quebram() {
        assert_eq!(
            text_rects("aÇão", 7.0, false).len(),
            text_rects("ACAO", 7.0, false).len()
        );
        assert!(text_rects("   ", 7.0, false).is_empty());
        assert!(text_rects("", 7.0, false).is_empty());
        assert!(text_rects("@", 7.0, false).is_empty());
    }

    #[test]
    fn grade_de_fendas_tem_o_numero_e_o_espacamento() {
        let mut s = FinishSpec::default();
        s.set_kind(FinishKind::Slots);
        let g = s.shapes(Vec2::new(10.0, 5.0), false);
        assert_eq!(g.len(), (s.cols * s.rows) as usize);
        let cs: Vec<Vec2> = g
            .iter()
            .map(|g| Shape::new(g.clone(), Op::Cut).center())
            .collect();
        let mean = cs.iter().copied().sum::<Vec2>() / cs.len() as f32;
        assert!((mean - Vec2::new(10.0, 5.0)).length() < 1e-3);
        let dy = (cs[1].y - cs[0].y).abs();
        assert!((dy - s.pitch_y).abs() < 1e-3);
        assert!(g.iter().all(|g| Shape::new(g.clone(), Op::Cut).is_valid()));
    }

    #[test]
    fn profundidade_grava_para_dentro_e_relevo_para_fora() {
        let mut s = FinishSpec {
            depth: 0.8,
            ..Default::default()
        };
        let (a, b) = s.span(30.0, 1.0);
        assert!(a < 30.0 && (30.0 - a - 0.8).abs() < 1e-4 && b > 30.0);
        let (a, b) = s.span(0.0, -1.0);
        assert!(b > 0.0 && (b - 0.8).abs() < 1e-4 && a < 0.0);
        s.emboss = true;
        assert_eq!(s.op(), Op::Join);
        let (a, b) = s.span(30.0, 1.0);
        assert!(a < 30.0 && (b - 30.8).abs() < 1e-4);
        let (a, b) = s.span(0.0, -1.0);
        assert!((a + 0.8).abs() < 1e-4 && b > 0.0);
    }

    #[test]
    fn limite_de_formas_e_respeitado() {
        let mut s = FinishSpec::default();
        s.set_kind(FinishKind::Dots);
        s.cols = 40;
        s.rows = 40;
        assert_eq!(s.shapes(Vec2::ZERO, false).len(), MAX_SHAPES);
    }

    #[test]
    fn presets_geram_formas_validas() {
        for (_, p) in FinishSpec::presets() {
            let g = p.shapes(Vec2::ZERO, false);
            assert!(!g.is_empty());
            assert!(g.iter().all(|g| Shape::new(g.clone(), p.op()).is_valid()));
        }
    }
}
