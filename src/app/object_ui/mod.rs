//! Objetos 3D importados: importação, seleção (um, vários ou todos),
//! transformação em grupo, edição, combinação com a caixa e painel.

mod combination;
mod edit;
mod import;
mod panel;
mod selection;
mod state;
mod transform;

pub(crate) use state::{FcJob, ObjectsState};

use super::interaction::Drag3D;
use super::*;
use crate::fcstd;
use crate::objects::{self, Object3D};
use crate::solid::Solid;
use glam::Vec3;

/// Arrasto de objetos no 3D: deslocamento no plano horizontal.
pub(crate) struct ObjDrag {
    pub(crate) start: Vec3,
    pub(crate) originals: Vec<(u32, Vec3)>,
}
