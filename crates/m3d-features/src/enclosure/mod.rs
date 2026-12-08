//! Gerador de caixa ao redor dos moldes + recursos (parafusos, suportes, encaixes).
//!
//! Tudo vira formas normais nas vistas (Base / Une / Corta), então pode ser movido,
//! editado e exportado como qualquer outra forma. Formas geradas ficam marcadas como
//! `auto` e são substituídas quando se gera de novo.
//!
//! Montagem: a caixa fica aberta em cima; a tampa fica sobre ela, com uma borda
//! (lip) que entra na cavidade. Y é a altura.

mod box_layout;
mod contorno;
mod features;
mod generate;
mod mechanical;
mod openings;
mod params;

use crate::mold::{PlacedMold, view_rect};
use crate::ports::{self, PortKind};
use crate::sketch::{Corner, Geometry, Op, Shape, ViewKind};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub use box_layout::*;
pub use contorno::contorno_da_caixa;
pub use features::*;
pub use generate::*;
pub use mechanical::*;
use openings::*;
pub use params::*;

#[cfg(test)]
#[path = "tests/base.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/bordas_redondas.rs"]
mod tests_bordas_redondas;
#[cfg(test)]
#[path = "tests/caixa_em_volta_dos_escolhidos.rs"]
mod tests_caixa_em_volta_dos_escolhidos;
#[cfg(test)]
#[path = "tests/dobradica.rs"]
mod tests_dobradica;
#[cfg(test)]
#[path = "tests/dobradica_postes.rs"]
mod tests_dobradica_postes;
#[cfg(test)]
#[path = "tests/orelhas.rs"]
mod tests_orelhas;
#[cfg(test)]
#[path = "tests/orelhas_com_fundo_redondo.rs"]
mod tests_orelhas_com_fundo_redondo;
#[cfg(test)]
#[path = "tests/parafusos_livres.rs"]
mod tests_parafusos_livres;
#[cfg(test)]
#[path = "tests/postes.rs"]
mod tests_postes;
#[cfg(test)]
#[path = "tests/reforco_em_canto_redondo.rs"]
mod tests_reforco_em_canto_redondo;
#[cfg(test)]
#[path = "tests/reforcos.rs"]
mod tests_reforcos;
#[cfg(test)]
#[path = "tests/suportes_livres_de_componentes.rs"]
mod tests_suportes_livres_de_componentes;
