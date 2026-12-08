//! Regras de negócio: gerador de caixa e tampa, importação Fritzing e
//! verificação/exportação de impressão. Nenhuma dependência de egui nem do `App`.
//! Reexporta os módulos das camadas de baixo na raiz para que `crate::mold`,
//! `crate::sketch` etc. continuem valendo dentro dos arquivos.

pub use m3d_core::{caminhos, handles, hash, jobs, meshguard, safeio, sketch, solid, thickness};
pub use m3d_scene::{
    circuit, combine, cuts, fcstd, finish, guides, mold, objects, objedit, picking, ports,
    primitives,
};

pub mod enclosure;
pub mod fritzing;
pub mod printing;

pub use printing::{check, export, printcheck, profile};
