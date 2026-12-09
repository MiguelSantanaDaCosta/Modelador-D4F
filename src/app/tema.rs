//! Cores e tamanhos mínimos do tema, com a conta de contraste da WCAG 2.
//!
//! Regras (P do roteiro, "Contraste"): texto com pelo menos 4,5:1 e 12 px;
//! linhas e eixos com pelo menos 3:1. Os testes daqui medem as cores que o
//! programa de fato usa (as do egui depois de `setup_style` e os tokens abaixo).

use eframe::egui::Color32;

/// Menor tamanho de fonte (px) permitido em qualquer texto da interface.
pub(crate) const TEXTO_MIN_PX: f32 = 12.0;

/// Texto comum (rótulos, valores). Antes era o cinza 140 do egui.
pub(crate) const TEXTO: Color32 = Color32::from_gray(208);
/// Texto secundário (títulos de grupo, dicas): mais fraco que o comum, ainda legível.
pub(crate) const TEXTO_FRACO: Color32 = Color32::from_gray(160);
/// Botão indisponível: fica visivelmente apagado (a WCAG dispensa contraste mínimo aqui).
pub(crate) const TEXTO_DESABILITADO: Color32 = Color32::from_gray(105);

/// Fundo das vistas 2D e do 3D.
pub(crate) const FUNDO_VISTA_2D: Color32 = Color32::from_gray(30);
pub(crate) const FUNDO_VISTA_3D: Color32 = Color32::from_gray(38);
/// Título de cada vista e coordenadas do mouse, desenhados sobre elas.
pub(crate) const TEXTO_VISTA: Color32 = Color32::from_gray(210);
pub(crate) const TEXTO_VISTA_FRACO: Color32 = Color32::from_gray(170);
/// Dica de mouse no canto do 3D.
pub(crate) const DICA_3D: Color32 = Color32::from_gray(165);

/// Eixos X (vermelho) e Y (verde) das vistas 2D. O vermelho antigo (160, 70, 70)
/// dava 2,75:1; este passa de 3:1.
pub(crate) const EIXO_X: Color32 = Color32::from_rgb(205, 90, 90);
pub(crate) const EIXO_Y: Color32 = Color32::from_rgb(70, 160, 70);

#[cfg(test)]
/// Luminância relativa (WCAG 2): cores sRGB linearizadas.
pub(crate) fn luminancia(c: Color32) -> f32 {
    let lin = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

#[cfg(test)]
/// Razão de contraste entre duas cores opacas, de 1 a 21.
pub(crate) fn contraste(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminancia(a), luminancia(b));
    let (claro, escuro) = if la > lb { (la, lb) } else { (lb, la) };
    (claro + 0.05) / (escuro + 0.05)
}

#[cfg(test)]
/// Cor `fg` (com transparência) desenhada sobre o fundo opaco `bg`.
pub(crate) fn sobre(fg: Color32, bg: Color32) -> Color32 {
    let a = fg.a() as f32 / 255.0;
    let mix = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(
        mix(fg.r(), bg.r()),
        mix(fg.g(), bg.g()),
        mix(fg.b(), bg.b()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::app::icons::ACCENT;
    use crate::app::layout::legend_color;

    #[test]
    fn conta_de_contraste_confere_com_valores_conhecidos() {
        assert!((contraste(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contraste(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-4);
        // cinza 119 sobre branco é o clássico 4,48:1 da WCAG
        assert!((contraste(Color32::from_gray(119), Color32::WHITE) - 4.48).abs() < 0.02);
    }

    /// Visuais do egui como o programa os deixa depois de `setup_style`.
    fn visuais() -> eframe::egui::Visuals {
        let mut a = App::new();
        a.fz.rx = None;
        let ctx = eframe::egui::Context::default();
        let _ = ctx.run_ui(Default::default(), |ui| a.draw_ui(ui));
        ctx.global_style().visuals.clone()
    }

    fn exige(nome: &str, fg: Color32, bg: Color32, minimo: f32) {
        let c = contraste(sobre(fg, bg), bg);
        assert!(
            c >= minimo,
            "{nome}: contraste {c:.2}:1 abaixo de {minimo}:1 (fg {fg:?} sobre {bg:?})"
        );
    }

    /// Texto: pelo menos 4,5:1 sobre todos os fundos em que aparece.
    #[test]
    fn texto_da_interface_tem_pelo_menos_4_5_para_1() {
        let v = visuais();
        let fundos = [
            ("painel", v.panel_fill),
            ("janela", v.window_fill),
            ("campo de texto", v.extreme_bg_color),
        ];
        for (fnome, fundo) in fundos {
            exige(&format!("texto/{fnome}"), v.text_color(), fundo, 4.5);
            exige(
                &format!("texto fraco/{fnome}"),
                v.weak_text_color(),
                fundo,
                4.5,
            );
            exige(&format!("destaque/{fnome}"), ACCENT, fundo, 4.5);
            exige(&format!("link/{fnome}"), v.hyperlink_color, fundo, 4.5);
            exige(&format!("aviso/{fnome}"), v.warn_fg_color, fundo, 4.5);
        }
        // texto dos botões sobre o próprio fundo, em cada estado
        for (estado, w) in [
            ("repouso", v.widgets.inactive),
            ("mouse em cima", v.widgets.hovered),
            ("apertado", v.widgets.active),
        ] {
            exige(
                &format!("botão {estado}/fundo"),
                w.fg_stroke.color,
                w.bg_fill,
                4.5,
            );
            exige(
                &format!("botão {estado}/fundo leve"),
                w.fg_stroke.color,
                w.weak_bg_fill,
                4.5,
            );
        }
        // texto comum também sobre o botão (rótulos desenhados à mão nos botões da barra)
        exige(
            "rótulo sobre botão",
            v.text_color(),
            v.widgets.hovered.weak_bg_fill,
            4.5,
        );
        // textos desenhados sobre as vistas
        exige("título da vista", TEXTO_VISTA, FUNDO_VISTA_2D, 4.5);
        exige("coordenadas", TEXTO_VISTA_FRACO, FUNDO_VISTA_2D, 4.5);
        exige("título do 3D", TEXTO_VISTA, FUNDO_VISTA_3D, 4.5);
        exige("dica do 3D", DICA_3D, FUNDO_VISTA_3D, 4.5);
        // nomes de objetos e componentes escritos sobre as formas (com o véu de cada um)
        let veu_obj = sobre(
            Color32::from_rgba_unmultiplied(205, 170, 130, 30),
            FUNDO_VISTA_2D,
        );
        exige(
            "nome do objeto",
            Color32::from_rgb(190, 160, 120),
            veu_obj,
            4.5,
        );
        exige(
            "nome do objeto selecionado",
            Color32::from_rgb(255, 190, 90),
            veu_obj,
            4.5,
        );
        let veu_mold = sobre(
            Color32::from_rgba_unmultiplied(120, 170, 120, 26),
            FUNDO_VISTA_2D,
        );
        exige("nome do componente", legend_color(4), veu_mold, 4.5);
        exige(
            "nome do componente selecionado",
            Color32::from_rgb(160, 230, 160),
            veu_mold,
            4.5,
        );
    }

    /// Linhas e eixos desenhados nas vistas: pelo menos 3:1.
    #[test]
    fn eixos_e_contornos_tem_pelo_menos_3_para_1() {
        exige("eixo X", EIXO_X, FUNDO_VISTA_2D, 3.0);
        exige("eixo Y", EIXO_Y, FUNDO_VISTA_2D, 3.0);
        for (i, nome) in ["Base", "Saliência", "Corte"].iter().enumerate().take(3) {
            exige(
                &format!("contorno {nome}"),
                legend_color(i),
                FUNDO_VISTA_2D,
                3.0,
            );
        }
    }

    /// Texto e botão desabilitado ficam mais apagados que o texto comum.
    #[test]
    fn hierarquia_do_texto_se_mantem() {
        let v = visuais();
        let c = |a, b| contraste(a, b);
        let f = v.panel_fill;
        assert!(c(v.text_color(), f) > c(v.weak_text_color(), f));
        assert!(c(v.weak_text_color(), f) > c(TEXTO_DESABILITADO, f));
        assert!(
            c(TEXTO_DESABILITADO, f) >= 3.0,
            "desabilitado ainda visível"
        );
    }

    /// Nenhum texto escrito no código com menos de 12 px.
    #[test]
    fn nenhum_texto_com_menos_de_12_px() {
        fn arquivos(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    arquivos(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut fontes = vec![];
        arquivos(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut fontes,
        );
        let mut achados = vec![];
        for p in fontes {
            let nome = p.file_name().unwrap().to_string_lossy().to_string();
            if matches!(
                nome.as_str(),
                "tema.rs" | "e2e_tests.rs" | "capturas_docs.rs"
            ) {
                continue;
            }
            let texto = std::fs::read_to_string(&p).unwrap();
            let producao = texto.split("#[cfg(test)]").next().unwrap();
            for padrao in ["proportional(", "monospace(", ".size("] {
                for (i, _) in producao.match_indices(padrao) {
                    let resto = &producao[i + padrao.len()..];
                    let fim = resto.find([',', ')']).unwrap_or(0);
                    if let Ok(n) = resto[..fim].trim().parse::<f32>()
                        && n < TEXTO_MIN_PX
                    {
                        let linha = producao[..i].matches('\n').count() + 1;
                        achados.push(format!("{nome}:{linha} {padrao}{n}"));
                    }
                }
            }
        }
        assert!(achados.is_empty(), "texto menor que 12 px: {achados:?}");
    }

    #[test]
    fn estilos_de_texto_do_egui_respeitam_o_minimo() {
        let mut a = App::new();
        a.fz.rx = None;
        let ctx = eframe::egui::Context::default();
        let _ = ctx.run_ui(Default::default(), |ui| a.draw_ui(ui));
        for (estilo, f) in &ctx.global_style().text_styles {
            assert!(f.size >= TEXTO_MIN_PX, "{estilo:?}: {} px", f.size);
        }
    }
}
