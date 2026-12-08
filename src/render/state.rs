//! Estado da vista 3D: câmera, imagem em cache e a montagem caixa + tampa,
//! com as regras para saber quando a imagem precisa ser refeita.

use crate::solid::Solid;
use eframe::egui;
use glam::Vec3;
use std::hash::{Hash, Hasher};

/// Perspectivas prontas para a vista 3D (câmera em perspectiva): uma por vez.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Perspectiva {
    IsoFrenteDireita,
    IsoFrenteEsquerda,
    IsoTrasDireita,
    IsoTrasEsquerda,
    Cima,
    Baixo,
    Frente,
    Tras,
    Direita,
    Esquerda,
}

impl Perspectiva {
    pub(crate) const TODAS: [Perspectiva; 10] = [
        Perspectiva::IsoFrenteDireita,
        Perspectiva::IsoFrenteEsquerda,
        Perspectiva::IsoTrasDireita,
        Perspectiva::IsoTrasEsquerda,
        Perspectiva::Cima,
        Perspectiva::Baixo,
        Perspectiva::Frente,
        Perspectiva::Tras,
        Perspectiva::Direita,
        Perspectiva::Esquerda,
    ];

    pub(crate) fn nome(self) -> &'static str {
        match self {
            Perspectiva::IsoFrenteDireita => "Isométrica frente-direita",
            Perspectiva::IsoFrenteEsquerda => "Isométrica frente-esquerda",
            Perspectiva::IsoTrasDireita => "Isométrica trás-direita",
            Perspectiva::IsoTrasEsquerda => "Isométrica trás-esquerda",
            Perspectiva::Cima => "De cima",
            Perspectiva::Baixo => "De baixo",
            Perspectiva::Frente => "Frente",
            Perspectiva::Tras => "Trás",
            Perspectiva::Direita => "Direita",
            Perspectiva::Esquerda => "Esquerda",
        }
    }

    /// (guinada, elevação) da câmera, em radianos. A frente olha de +Z.
    pub(crate) fn angulos(self) -> (f32, f32) {
        use std::f32::consts::{FRAC_PI_2, PI};
        const ISO: f32 = 0.7;
        const ELEV: f32 = 0.5;
        // as vistas de cima e de baixo param um pouco antes do polo (a câmera usa Y como "cima")
        const POLO: f32 = 1.5;
        match self {
            Perspectiva::IsoFrenteDireita => (ISO, ELEV),
            Perspectiva::IsoFrenteEsquerda => (-ISO, ELEV),
            Perspectiva::IsoTrasDireita => (PI - ISO, ELEV),
            Perspectiva::IsoTrasEsquerda => (PI + ISO, ELEV),
            Perspectiva::Cima => (0.0, POLO),
            Perspectiva::Baixo => (0.0, -POLO),
            Perspectiva::Frente => (0.0, 0.0),
            Perspectiva::Tras => (PI, 0.0),
            Perspectiva::Direita => (FRAC_PI_2, 0.0),
            Perspectiva::Esquerda => (-FRAC_PI_2, 0.0),
        }
    }
}

pub(crate) struct ViewState {
    /// Perspectiva pronta em uso (some quando o usuário gira a câmera à mão).
    pub(crate) perspectiva: Option<Perspectiva>,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) dist: f32,
    pub(crate) target: Vec3,
    pub(crate) wireframe: bool,
    /// Quem desenha a cena (hoje só o rasterizador por software).
    pub(crate) renderer: Box<dyn super::Renderer>,
    /// Última imagem desenhada e o código do estado que a gerou.
    pub(crate) tex: Option<egui::TextureHandle>,
    pub(crate) tex_key: u64,
    /// Mostra a outra peça (caixa ou tampa) montada, com explosão.
    pub(crate) assembly: bool,
    pub(crate) explosion: f32,
    pub(crate) assembly_solid: Option<Solid>,
    pub(crate) assembly_key: u64,
}

impl ViewState {
    pub(crate) fn new() -> Self {
        ViewState {
            perspectiva: Some(Perspectiva::IsoFrenteDireita),
            yaw: 0.7,
            pitch: 0.5,
            dist: 160.0,
            target: Vec3::new(30.0, 10.0, -15.0),
            wireframe: false,
            renderer: Box::new(super::CpuRaster),
            tex: None,
            tex_key: 0,
            assembly: false,
            explosion: 15.0,
            assembly_solid: None,
            assembly_key: 0,
        }
    }

    /// Aponta a câmera para uma perspectiva pronta (mantém alvo e distância).
    pub(crate) fn usar_perspectiva(&mut self, p: Perspectiva) {
        let (yaw, pitch) = p.angulos();
        self.yaw = yaw;
        self.pitch = pitch;
        self.perspectiva = Some(p);
    }

    /// Direção do olho para o alvo.
    pub(crate) fn cam_dir(&self) -> Vec3 {
        Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        )
    }

    /// Entra na chave da imagem: qualquer mudança de câmera refaz o quadro.
    pub(crate) fn hash_camera(&self, h: &mut impl Hasher) {
        for f in [
            self.yaw,
            self.pitch,
            self.dist,
            self.target.x,
            self.target.y,
            self.target.z,
        ] {
            f.to_bits().hash(h);
        }
    }

    /// A imagem guardada não corresponde mais ao estado `key`?
    pub(crate) fn needs_redraw(&self, key: u64) -> bool {
        self.tex.is_none() || key != self.tex_key
    }

    /// Guarda a imagem nova (reaproveita a textura) e o código do estado dela.
    pub(crate) fn store_image(&mut self, ctx: &egui::Context, img: egui::ColorImage, key: u64) {
        match &mut self.tex {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => {
                self.tex = Some(ctx.load_texture("cena3d", img, egui::TextureOptions::LINEAR));
            }
        }
        self.tex_key = key;
    }

    /// Deslocamento da outra peça na vista explodida.
    pub(crate) fn explosion_offset(&self, active_is_base: bool) -> f32 {
        if active_is_base {
            self.explosion
        } else {
            -self.explosion
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;

    fn hash(v: &ViewState) -> u64 {
        let mut h = DefaultHasher::new();
        v.hash_camera(&mut h);
        h.finish()
    }

    #[test]
    fn camera_muda_a_chave_e_sem_imagem_sempre_redesenha() {
        let mut v = ViewState::new();
        let a = hash(&v);
        assert_eq!(a, hash(&v));
        v.yaw += 0.1;
        assert_ne!(a, hash(&v));
        assert!(v.needs_redraw(0), "sem textura, desenha");
    }

    #[test]
    fn direcao_da_camera_e_unitaria() {
        let mut v = ViewState::new();
        for (y, p) in [(0.0, 0.0), (1.0, 0.7), (-2.0, -0.4)] {
            v.yaw = y;
            v.pitch = p;
            assert!((v.cam_dir().length() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn explosao_afasta_para_lados_opostos() {
        let v = ViewState::new();
        assert_eq!(v.explosion_offset(true), -v.explosion_offset(false));
    }
}
