//! Perfil de impressão: impressora Bambu + bico + material.
//! Os números são pontos de partida (regra prática) e podem ser ajustados à mão
//! depois de um teste de encaixe na sua impressora.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Printer {
    A1Mini,
    A1,
    P1P,
    P1S,
    X1C,
    X1E,
    H2D,
    Custom,
}

impl Printer {
    pub const ALL: [Printer; 8] = [
        Printer::A1Mini,
        Printer::A1,
        Printer::P1P,
        Printer::P1S,
        Printer::X1C,
        Printer::X1E,
        Printer::H2D,
        Printer::Custom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Printer::A1Mini => "Bambu Lab A1 mini",
            Printer::A1 => "Bambu Lab A1",
            Printer::P1P => "Bambu Lab P1P",
            Printer::P1S => "Bambu Lab P1S",
            Printer::X1C => "Bambu Lab X1 Carbon",
            Printer::X1E => "Bambu Lab X1E",
            Printer::H2D => "Bambu Lab H2D",
            Printer::Custom => "Personalizada",
        }
    }

    /// Volume de impressão (X, Y, Z) em mm.
    pub fn volume(self) -> [f32; 3] {
        match self {
            Printer::A1Mini => [180.0, 180.0, 180.0],
            Printer::A1 | Printer::P1P | Printer::P1S | Printer::X1C | Printer::X1E => {
                [256.0, 256.0, 256.0]
            }
            Printer::H2D => [325.0, 320.0, 325.0],
            Printer::Custom => [200.0, 200.0, 200.0],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Material {
    Pla,
    Petg,
    Abs,
    Asa,
    Tpu,
    Pa,
    Pc,
    PlaCf,
}

impl Material {
    pub const ALL: [Material; 8] = [
        Material::Pla,
        Material::Petg,
        Material::Abs,
        Material::Asa,
        Material::Tpu,
        Material::Pa,
        Material::Pc,
        Material::PlaCf,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Material::Pla => "PLA",
            Material::Petg => "PETG",
            Material::Abs => "ABS",
            Material::Asa => "ASA",
            Material::Tpu => "TPU",
            Material::Pa => "PA (nylon)",
            Material::Pc => "PC",
            Material::PlaCf => "PLA-CF / PETG-CF",
        }
    }

    /// (folga por lado em mm, encolhimento em %) — valores iniciais.
    fn defaults(self) -> (f32, f32) {
        match self {
            Material::Pla => (0.10, 0.2),
            Material::Petg => (0.15, 0.4),
            Material::Abs => (0.20, 0.7),
            Material::Asa => (0.20, 0.6),
            Material::Tpu => (0.25, 0.3),
            Material::Pa => (0.25, 1.5),
            Material::Pc => (0.25, 0.7),
            Material::PlaCf => (0.15, 0.1),
        }
    }
}

pub const NOZZLES: [f32; 4] = [0.2, 0.4, 0.6, 0.8];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub printer: Printer,
    pub nozzle: f32,
    pub material: Material,
    /// Folga por lado aplicada aos cortes (furos, recortes) na exportação, em mm.
    pub clearance: f32,
    /// Compensação de encolhimento aplicada à escala na exportação, em %.
    pub shrink_pct: f32,
    /// Espessura mínima de parede recomendada, em mm.
    pub min_wall: f32,
    pub volume: [f32; 3],
    /// Aplicar folga e encolhimento ao exportar.
    pub apply_on_export: bool,
}

impl Default for Profile {
    fn default() -> Self {
        let mut p = Profile {
            printer: Printer::A1,
            nozzle: 0.4,
            material: Material::Pla,
            clearance: 0.0,
            shrink_pct: 0.0,
            min_wall: 0.0,
            volume: [256.0; 3],
            apply_on_export: true,
        };
        p.reset_to_defaults();
        p
    }
}

impl Profile {
    /// Recalcula os valores sugeridos a partir de impressora, bico e material.
    pub fn reset_to_defaults(&mut self) {
        let (c, s) = self.material.defaults();
        // Bico maior tolera menos precisão fina: folga cresce um pouco.
        let nozzle_factor = (self.nozzle / 0.4).max(0.75);
        self.clearance = (c * nozzle_factor * 100.0).round() / 100.0;
        self.shrink_pct = s;
        // 3 perímetros de ~1.05 × diâmetro do bico
        self.min_wall = (3.0 * self.nozzle * 1.05 * 100.0).round() / 100.0;
        if self.printer != Printer::Custom {
            self.volume = self.printer.volume();
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "{} / bico {} / {}",
            self.printer.name(),
            self.nozzle,
            self.material.name()
        )
    }
}
