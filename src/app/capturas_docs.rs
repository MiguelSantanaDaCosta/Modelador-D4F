//! Gera as capturas de `docs/capturas/` **sem abrir janela**: a interface é
//! desenhada fora da tela (egui_kittest + wgpu). Não usa o monitor, o teclado
//! nem o mouse do usuário. Rode por `scripts/capturas.sh`.

use super::*;
use egui_kittest::Harness;

/// Fontes do sistema com os símbolos da interface (▶ ▼ ✓ ›...), que a fonte
/// embutida do egui não tem. `FONTE_FALLBACK` indica outra.
fn fonte_de_reserva() -> Option<Vec<u8>> {
    let candidatas = [
        std::env::var("FONTE_FALLBACK").unwrap_or_default(),
        "/usr/share/fonts/TTF/DejaVuSans.ttf".into(),
        "/usr/share/fonts/dejavu/DejaVuSans.ttf".into(),
        "/usr/share/fonts/TTF/JetBrainsMonoNerdFontPropo-Regular.ttf".into(),
        "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf".into(),
    ];
    candidatas.iter().find_map(|c| std::fs::read(c).ok())
}

const LARGURA: f32 = 1500.0;
const ALTURA: f32 = 900.0;

/// `CENARIOS=a,b` limita a rodada; `SAIDA` troca a pasta (padrão `docs/capturas`).
#[test]
#[ignore]
fn gerar_capturas_da_documentacao() {
    let saida = std::path::PathBuf::from(
        std::env::var("SAIDA")
            .unwrap_or_else(|_| format!("{}/docs/capturas", env!("CARGO_MANIFEST_DIR"))),
    );
    std::fs::create_dir_all(&saida).unwrap();
    let so: Option<Vec<String>> = std::env::var("CENARIOS")
        .ok()
        .map(|v| v.split(',').map(|s| s.trim().to_string()).collect());
    for (nome, _, _) in CENARIOS {
        if so.as_ref().is_some_and(|l| !l.iter().any(|x| x == nome)) {
            continue;
        }
        let mut app = App::new();
        app.fz.rx = None;
        let destino = saida.join(format!("{nome}.png"));
        if let Err(e) = cenarios::aplicar(&mut app, nome) {
            let _ = std::fs::remove_file(&destino);
            println!("PULADO {nome}: {e}");
            continue;
        }
        let reserva = fonte_de_reserva();
        let tem_reserva = reserva.is_some();
        let mut b = Harness::builder()
            .with_size(egui::vec2(LARGURA, ALTURA))
            .wgpu()
            // a acessibilidade do app é o item D1 do roteiro; aqui só interessa a imagem
            .with_accessibility_check(false)
            .with_context_setup(move |ctx| {
                if let Some(bytes) = reserva {
                    let mut f = egui::FontDefinitions::default();
                    f.font_data.insert(
                        "reserva".into(),
                        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                    );
                    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                        f.families.entry(fam).or_default().push("reserva".into());
                    }
                    ctx.set_fonts(f);
                }
            });
        if !tem_reserva {
            b = b.allow_missing_glyphs();
        }
        let mut h = b.build_ui_state(|ui, app: &mut App| app.draw_ui(ui), app);
        h.run_steps(12);
        match h.render() {
            Ok(img) => {
                img.save(&destino).expect("gravar PNG");
                println!("OK {nome}");
            }
            Err(e) => panic!("não foi possível desenhar {nome} fora da tela: {e}"),
        }
    }
}
