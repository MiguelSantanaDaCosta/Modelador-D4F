//! Aparência do sólido na vista 3D: cor e textura procedural. É só visual:
//! não altera a malha nem o STL exportado.

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Pattern {
    /// Superfície lisa, só sombreada.
    #[default]
    Smooth,
    /// Granulado fino, como plástico fosco.
    Grain,
    /// Riscos de escovado.
    Brushed,
    /// Quadriculado de linhas finas.
    Grid,
}

impl Pattern {
    pub const ALL: [Pattern; 4] = [
        Pattern::Smooth,
        Pattern::Grain,
        Pattern::Brushed,
        Pattern::Grid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pattern::Smooth => "Liso",
            Pattern::Grain => "Granulado",
            Pattern::Brushed => "Escovado",
            Pattern::Grid => "Quadriculado",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Material {
    pub color: [u8; 3],
    pub pattern: Pattern,
    /// Tamanho do detalhe da textura (mm).
    pub scale: f32,
    /// Intensidade do contraste, de 0 a 1.
    pub strength: f32,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            color: [125, 170, 235],
            pattern: Pattern::Smooth,
            scale: 0.6,
            strength: 0.35,
        }
    }
}

/// Cores prontas.
pub const COLORS: [(&str, [u8; 3]); 7] = [
    ("Azul", [125, 170, 235]),
    ("Branco", [232, 232, 226]),
    ("Cinza", [150, 154, 160]),
    ("Preto", [52, 54, 60]),
    ("Vermelho", [214, 84, 80]),
    ("Verde", [96, 184, 120]),
    ("Laranja", [236, 150, 70]),
];

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

impl Material {
    /// Fator de brilho (em torno de 1) da textura num ponto da superfície.
    pub fn factor(&self, p: Vec3, n: Vec3) -> f32 {
        let s = self.scale.max(0.05);
        let k = self.strength.clamp(0.0, 1.0);
        match self.pattern {
            Pattern::Smooth => 1.0,
            Pattern::Grain => {
                let q = p / s;
                1.0 + (hash(q.x.floor() as i32, q.y.floor() as i32, q.z.floor() as i32) - 0.5) * k
            }
            Pattern::Brushed => {
                // Riscos paralelos ao eixo mais "horizontal" da face.
                let t = if n.y.abs() > 0.7 { p.x } else { p.y } / (s * 0.5);
                1.0 + (hash(t.floor() as i32, 7, 3) - 0.5) * k
            }
            Pattern::Grid => {
                let a = n.abs();
                let (u, v) = if a.y >= a.x && a.y >= a.z {
                    (p.x, p.z)
                } else if a.x >= a.z {
                    (p.z, p.y)
                } else {
                    (p.x, p.y)
                };
                let cell = s * 8.0;
                let line = |c: f32| {
                    let f = c.rem_euclid(cell) / cell;
                    f < 0.06 || f > 0.94
                };
                if line(u) || line(v) {
                    1.0 - k * 0.6
                } else {
                    1.0
                }
            }
        }
    }

    /// Cor final: textura modulando a cor base, antes da iluminação.
    pub fn albedo(&self, p: Vec3, n: Vec3) -> [u8; 3] {
        let f = self.factor(p, n);
        self.color.map(|c| (c as f32 * f).clamp(0.0, 255.0) as u8)
    }

    pub fn is_textured(&self) -> bool {
        self.pattern != Pattern::Smooth
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liso_nao_muda_a_cor() {
        let m = Material::default();
        assert_eq!(m.albedo(Vec3::new(3.0, 4.0, 5.0), Vec3::Y), m.color);
        assert!(!m.is_textured());
    }

    #[test]
    fn texturas_variam_a_cor_de_forma_deterministica() {
        for pattern in [Pattern::Grain, Pattern::Brushed, Pattern::Grid] {
            let m = Material {
                pattern,
                strength: 0.8,
                ..Material::default()
            };
            let mut seen = std::collections::HashSet::new();
            for i in 0..400 {
                let p = Vec3::new(i as f32 * 0.37, i as f32 * 0.11, i as f32 * 0.23);
                let a = m.albedo(p, Vec3::Y);
                assert_eq!(a, m.albedo(p, Vec3::Y), "determinístico");
                seen.insert(a);
            }
            assert!(seen.len() > 1, "{pattern:?} deve variar");
            assert!(m.is_textured());
        }
    }

    #[test]
    fn intensidade_zero_desliga_o_contraste() {
        let m = Material {
            pattern: Pattern::Grain,
            strength: 0.0,
            ..Material::default()
        };
        assert_eq!(m.albedo(Vec3::new(1.3, 2.1, 0.4), Vec3::Z), m.color);
    }

    #[test]
    fn material_serializa_em_json() {
        let m = Material {
            pattern: Pattern::Brushed,
            ..Material::default()
        };
        let back: Material = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back, m);
    }
}
