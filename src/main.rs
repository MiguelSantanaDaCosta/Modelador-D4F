mod app;
mod cli;
mod cli_run;
mod render;
#[cfg(test)]
mod seguranca_tests;

// Camadas de baixo (crates do workspace), com os mesmos nomes de antes para que
// `crate::solid`, `crate::mold`, `crate::enclosure`... continuem valendo no app.
pub(crate) use m3d_features as features;

#[allow(unused_imports)]
pub(crate) use app::{App, DragPayload, Project, Tab, Tool, View2D, to_screen, to_world};
#[allow(unused_imports)]
pub(crate) use m3d_core::{caminhos, handles, hash, jobs, safeio, sketch, solid, thickness};
pub(crate) use m3d_features::enclosure;
pub(crate) use m3d_features::fritzing;
pub(crate) use m3d_features::printing::{check, export, printcheck, profile};
pub(crate) use m3d_scene::{
    circuit, combine, cuts, fcstd, finish, guides, mold, objects, objedit, picking, ports,
    primitives,
};

pub(crate) use eframe::egui;

fn main() -> eframe::Result {
    match cli::analisar(std::env::args_os().skip(1)) {
        cli::Cli::Ajuda => {
            print!("{}", cli::ajuda());
            Ok(())
        }
        cli::Cli::Comando(c) => match cli_run::executar(c) {
            Ok(t) => {
                print!("{t}");
                Ok(())
            }
            Err(e) => {
                eprintln!("modelador3d: {}", e.trim_end());
                std::process::exit(1);
            }
        },
        cli::Cli::Cenarios => {
            println!("{}", cli::cenarios_json());
            Ok(())
        }
        cli::Cli::Versao => {
            println!("{}", cli::versao());
            Ok(())
        }
        cli::Cli::Erro(e) => {
            eprintln!("modelador3d: {e}\nUse --help para ver as opções.");
            std::process::exit(2);
        }
        cli::Cli::Abrir(_) => app::run(),
    }
}
