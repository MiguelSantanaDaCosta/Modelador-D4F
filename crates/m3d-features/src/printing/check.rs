//! Relatório de verificação de impressão: junta balanços, detalhes pequenos,
//! folgas, interferência e a orientação sugerida.

use super::profile::Profile;
use crate::enclosure::EncParams;
use crate::printcheck::{
    self, FaceScore, OverhangReport, PrintFace, SmallFeature, min_feature, overhangs, rank_faces,
};
use crate::sketch::Sketches;
use crate::solid::Solid;

/// Ângulo máximo, da vertical, que imprime sem apoio.
pub const MAX_ANGLE: f32 = 45.0;
/// Vão máximo (mm) de uma ponte que dispensa apoio.
pub const BRIDGE_LIMIT: f32 = 10.0;

/// Uma folga do projeto comparada com a faixa recomendada.
#[derive(Clone, Debug)]
pub struct GapCheck {
    pub name: &'static str,
    pub value: f32,
    pub min: f32,
    pub max: f32,
}

impl GapCheck {
    pub fn ok(&self) -> bool {
        self.value >= self.min - 1e-4 && self.value <= self.max + 1e-4
    }
}

#[derive(Clone, Debug)]
pub struct PrintReport {
    /// Versão do sólido analisado (some quando o sólido muda).
    pub version: u64,
    /// Normal externa da face que está na mesa.
    pub down: glam::Vec3,
    pub overhang: OverhangReport,
    pub small: Vec<SmallFeature>,
    pub min_feature: f32,
    /// Volume (mm³) em que caixa e tampa montadas se sobrepõem; None se uma
    /// das duas peças ainda não foi gerada.
    pub interference: Option<f32>,
    pub gaps: Vec<GapCheck>,
    /// Faces candidatas, da melhor para a pior.
    pub ranking: Vec<FaceScore>,
    /// Avisos extras (ex.: objeto que invade a caixa em modo Manter).
    pub notes: Vec<String>,
    /// Analisado no referencial do mundo (caixa deslocada incluída), e não no da caixa.
    pub world: bool,
}

impl PrintReport {
    /// Melhor face sugerida, se for claramente melhor que a atual: precisa de
    /// menos apoio, ou do mesmo apoio com bem mais contato com a mesa.
    pub fn suggestion(&self) -> Option<FaceScore> {
        let best = *self.ranking.first()?;
        let cur = self
            .ranking
            .iter()
            .find(|f| f.face.down(false) == self.down)?;
        if best.face.down(false) == self.down {
            return None;
        }
        let less_support = best.support_area + 1.0 < cur.support_area;
        let more_contact = (best.support_area - cur.support_area).abs() <= 1.0
            && best.bed_contact > cur.bed_contact * 1.5;
        (less_support || more_contact).then_some(best)
    }

    /// Total de pontos que merecem atenção (para o resumo).
    pub fn warnings(&self) -> usize {
        self.overhang
            .regions
            .iter()
            .filter(|r| r.needs_support)
            .count()
            + self.small.len()
            + self.gaps.iter().filter(|g| !g.ok()).count()
            + usize::from(self.interference.is_some_and(|v| v > 0.01))
            + self.notes.len()
    }
}

/// Folgas do projeto contra as faixas recomendadas para o perfil.
pub fn gap_checks(enc: &EncParams, profile: &Profile) -> Vec<GapCheck> {
    let mut out = vec![GapCheck {
        name: "Folga do encaixe da tampa (por lado)",
        value: enc.fit,
        min: profile.clearance.max(0.10),
        max: 0.5,
    }];
    if enc.hinge.on {
        out.push(GapCheck {
            name: "Folga da dobradiça",
            value: enc.hinge.gap,
            min: 0.3,
            max: 1.0,
        });
    }
    out
}

/// Roda todas as verificações para o sólido `solid` na orientação `face`.
#[allow(clippy::too_many_arguments)]
pub fn run(
    version: u64,
    solid: &Solid,
    face: PrintFace,
    flip: bool,
    base: Option<&Solid>,
    lid: Option<&Solid>,
    sketches: [&Sketches; 2],
    enc: &EncParams,
    profile: &Profile,
) -> PrintReport {
    let down = face.down(flip);
    let min = min_feature(profile.nozzle);
    let mut small = printcheck::small_features(sketches[0], min);
    small.extend(printcheck::small_features(sketches[1], min));
    small.sort_by(|a, b| a.size.total_cmp(&b.size));
    PrintReport {
        version,
        down,
        overhang: overhangs(solid, down, MAX_ANGLE, BRIDGE_LIMIT),
        small,
        min_feature: min,
        interference: match (base, lid) {
            (Some(b), Some(l)) => printcheck::interference(b, l),
            _ => None,
        },
        gaps: gap_checks(enc, profile),
        ranking: rank_faces(solid, MAX_ANGLE, BRIDGE_LIMIT),
        notes: vec![],
        world: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folga_dentro_e_fora_da_faixa() {
        let mut enc = EncParams::default();
        let profile = Profile::default();
        let g = gap_checks(&enc, &profile);
        assert_eq!(g.len(), 1);
        assert!(g[0].ok(), "0,2 mm está na faixa: {g:?}");
        enc.fit = 0.02;
        assert!(!gap_checks(&enc, &profile)[0].ok(), "folga apertada demais");
        enc.fit = 0.9;
        assert!(!gap_checks(&enc, &profile)[0].ok(), "folga frouxa demais");
        enc.hinge.on = true;
        enc.hinge.gap = 0.1;
        let g = gap_checks(&enc, &profile);
        assert_eq!(g.len(), 2);
        assert!(!g[1].ok());
    }
}
