//! Inicialização da janela e captura opcional da própria interface para diagnóstico.

use super::{App, egui};

struct Native {
    app: App,
    capture: Option<std::path::PathBuf>,
    frames: u32,
    /// Em quantos quadros a captura é feita (dá tempo de redimensionar a janela).
    quadros: u32,
}

impl eframe::App for Native {
    fn on_exit(&mut self) {
        self.app.ao_fechar();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.app.draw_ui(ui);
        if self.capture.is_some() {
            self.frames += 1;
            ui.ctx().request_repaint();
            if self.frames == self.quadros {
                let path = self.capture.take().unwrap();
                let ctx = ui.ctx().clone();
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::ScreenshotCallback::new(move |image| {
                            let mut pixmap = resvg::tiny_skia::Pixmap::new(
                                image.width() as u32,
                                image.height() as u32,
                            )
                            .unwrap();
                            for (dst, src) in pixmap
                                .data_mut()
                                .as_chunks_mut::<4>()
                                .0
                                .iter_mut()
                                .zip(&image.pixels)
                            {
                                dst.copy_from_slice(&src.to_array());
                            }
                            match pixmap.save_png(&path) {
                                Ok(()) => eprintln!("Interface capturada: {}", path.display()),
                                Err(e) => eprintln!("Não foi possível capturar a interface: {e}"),
                            }
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }),
                    ));
            }
        }
    }
}

pub(crate) fn run() -> eframe::Result {
    eframe::run_native(
        "Modelador 3D",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1500.0, 900.0]),
            ..Default::default()
        },
        Box::new(|_cc| {
            let mut app = App::new();
            app.aba_inicial();
            // captura de diagnóstico não deve deixar autosave nem pedir recuperação
            if std::env::var_os("MODELADOR_CAPTURA").is_some() {
                app.auto.arquivo = None;
                app.auto.oferta = None;
            }
            app.iniciar_autosave();
            if let Some(nome) = std::env::var_os("MODELADOR_CENARIO") {
                let nome = nome.to_string_lossy().to_string();
                if let Err(e) = super::cenarios::aplicar(&mut app, &nome) {
                    eprintln!("Cenário {nome} ignorado: {e}");
                    std::process::exit(3);
                }
            }
            for path in std::env::args_os().skip(1) {
                app.import_model(&path.to_string_lossy());
                // com captura, o quadro precisa sair já com o modelo
                if std::env::var_os("MODELADOR_CAPTURA").is_some() {
                    app.esperar_tarefas();
                }
            }
            Ok(Box::new(Native {
                app,
                capture: std::env::var_os("MODELADOR_CAPTURA").map(Into::into),
                frames: 0,
                quadros: std::env::var("MODELADOR_CAPTURA_QUADROS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(10),
            }))
        }),
    )
}
