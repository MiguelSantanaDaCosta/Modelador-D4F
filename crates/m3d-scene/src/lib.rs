//! Objetos e consultas geométricas da cena, sem dependência de egui.
//! Reexporta os módulos do `m3d-core` na raiz para que `crate::sketch` etc.
//! continuem valendo dentro dos arquivos.

pub use m3d_core::{caminhos, handles, hash, jobs, meshguard, safeio, sketch, solid, thickness};

pub mod circuit;
pub mod combine;
pub mod cuts;
pub mod fcstd;
pub mod finish;
pub mod fixtures;
pub mod guides;
pub mod mold;
pub mod objects;
pub mod objedit;
pub mod picking;
pub mod ports;
pub mod primitives;
