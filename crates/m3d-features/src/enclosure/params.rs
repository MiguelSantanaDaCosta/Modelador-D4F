//! Parâmetros da caixa: peça, parafusos, orelhas, reforços, dobradiça e `EncParams`.

use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Part {
    #[default]
    Base,
    Lid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ScrewMode {
    /// Furo piloto para parafuso autoatarraxante direto no plástico
    SelfTap,
    /// Furo com folga (parafuso passa livre)
    Clearance,
    /// Furo para inserto metálico de rosca (aquecido)
    Insert,
}

impl ScrewMode {
    pub fn label(self) -> &'static str {
        match self {
            ScrewMode::SelfTap => "Autoatarraxante (piloto)",
            ScrewMode::Clearance => "Passante (folga)",
            ScrewMode::Insert => "Inserto de rosca",
        }
    }
}

/// Diâmetro do furo para um parafuso de diâmetro nominal `d` (mm).
pub fn hole_diameter(mode: ScrewMode, d: f32) -> f32 {
    match mode {
        ScrewMode::SelfTap => (d * 0.8 * 10.0).round() / 10.0,
        ScrewMode::Clearance => d + 0.4,
        ScrewMode::Insert => d + 1.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SnapKind {
    None,
    /// Ressalto na borda da tampa que entra num rebaixo da parede
    Bump,
    /// Gancho flexível: língua cortada na borda da tampa com ressalto na ponta
    Hook,
}

/// Onde ficam as orelhas de fixação da caixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EarLayout {
    #[default]
    None,
    /// Uma orelha no meio de cada lado menor (±X).
    TwoSides,
    /// Duas orelhas em cada lado menor (±X), perto dos cantos.
    FourCorners,
}

impl EarLayout {
    pub const ALL: [EarLayout; 3] = [EarLayout::None, EarLayout::TwoSides, EarLayout::FourCorners];

    pub fn label(self) -> &'static str {
        match self {
            EarLayout::None => "Sem orelhas",
            EarLayout::TwoSides => "2 orelhas (uma em cada lado)",
            EarLayout::FourCorners => "4 orelhas (nos cantos)",
        }
    }
}

/// Abas com furo, na base da caixa, para parafusá-la numa superfície.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ears {
    pub layout: EarLayout,
    /// Quanto a aba sai para fora da parede.
    pub len: f32,
    /// Largura da aba ao longo da parede.
    pub width: f32,
    /// Espessura da aba (a partir do fundo da caixa).
    pub thick: f32,
    /// Diâmetro do furo de fixação.
    pub hole: f32,
}

impl Default for Ears {
    fn default() -> Self {
        Ears {
            layout: EarLayout::None,
            len: 10.0,
            width: 12.0,
            thick: 3.0,
            hole: 4.2,
        }
    }
}

/// Reforços triangulares (cotovelos) nos cantos internos da caixa.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Braces {
    pub on: bool,
    /// Comprimento de cada cateto ao longo das paredes.
    pub size: f32,
    /// Altura a partir do piso.
    pub height: f32,
}

impl Default for Braces {
    fn default() -> Self {
        Braces {
            on: false,
            size: 8.0,
            height: 10.0,
        }
    }
}

/// Dobradiça de pino na parede de trás: dois apoios na caixa e um nó com pino
/// na tampa. A tampa é montada flexionando levemente os apoios.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hinge {
    pub on: bool,
    /// Diâmetro do pino.
    pub pin_d: f32,
    /// Folga radial e axial entre as peças que se movem.
    pub gap: f32,
    /// Largura máxima da dobradiça (limitada a metade da caixa).
    pub width: f32,
}

impl Default for Hinge {
    fn default() -> Self {
        Hinge {
            on: false,
            pin_d: 3.0,
            gap: 0.4,
            width: 40.0,
        }
    }
}

/// Medidas calculadas da dobradiça para uma caixa.
#[derive(Clone, Copy, Debug)]
pub struct HingeGeo {
    /// Apoios da caixa (faixas em X).
    pub lugs: [(f32, f32); 2],
    /// Nó da tampa (faixa em X).
    pub knuckle: (f32, f32),
    /// Pino (faixa em X).
    pub pin: (f32, f32),
    /// Profundidade do furo cego em cada apoio.
    pub bore: f32,
    /// Eixo (z, y) e raio externo do nó.
    pub axis: (f32, f32),
    pub radius: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EncParams {
    pub wall: f32,
    pub floor: f32,
    pub lid: f32,
    /// Folga lateral entre os componentes e a parede
    pub gap: f32,
    /// Folga acima do componente mais alto
    pub gap_top: f32,
    /// Altura dos suportes sob a placa
    pub standoff_h: f32,
    pub corner_r: f32,
    pub lip_h: f32,
    pub lip_w: f32,
    /// Folga de encaixe da borda da tampa (por lado)
    pub fit: f32,
    pub corner_posts: bool,
    pub screw_d: f32,
    pub screw_mode: ScrewMode,
    pub post_wall: f32,
    pub pilot_depth: f32,
    pub standoffs: bool,
    pub cutouts: bool,
    pub cutout_margin: f32,
    pub snap: SnapKind,
    pub snap_per_side: u32,
    pub snap_w: f32,
    pub snap_prot: f32,
    /// Arredondamento (ou chanfro) das arestas horizontais externas.
    #[serde(default)]
    pub edge_r: f32,
    /// Usa chanfro em vez de arredondado nos cantos e arestas.
    #[serde(default)]
    pub edge_chamfer: bool,
    /// Parafusos da tampa em posições livres (X, Z), além dos 4 cantos.
    #[serde(default)]
    pub lid_screws: Vec<[f32; 2]>,
    /// Orelhas de fixação da caixa.
    #[serde(default)]
    pub ears: Ears,
    /// Reforços de canto.
    #[serde(default)]
    pub braces: Braces,
    /// Dobradiça de pino.
    #[serde(default)]
    pub hinge: Hinge,
    /// A caixa acompanha o contorno da placa (quando o componente tem um).
    #[serde(default = "verdadeiro")]
    pub follow_outline: bool,
}

fn verdadeiro() -> bool {
    true
}

impl Default for EncParams {
    fn default() -> Self {
        EncParams {
            wall: 2.0,
            floor: 2.0,
            lid: 2.0,
            gap: 2.0,
            gap_top: 3.0,
            standoff_h: 3.0,
            corner_r: 3.0,
            lip_h: 3.0,
            lip_w: 1.2,
            fit: 0.2,
            corner_posts: true,
            screw_d: 3.0,
            screw_mode: ScrewMode::SelfTap,
            post_wall: 1.6,
            pilot_depth: 8.0,
            standoffs: true,
            cutouts: true,
            cutout_margin: 0.2,
            snap: SnapKind::None,
            snap_per_side: 1,
            snap_w: 8.0,
            snap_prot: 0.5,
            edge_r: 0.0,
            edge_chamfer: false,
            lid_screws: vec![],
            ears: Ears::default(),
            braces: Braces::default(),
            hinge: Hinge::default(),
            follow_outline: true,
        }
    }
}
