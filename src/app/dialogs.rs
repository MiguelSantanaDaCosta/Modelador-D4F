//! Seletor de arquivos do sistema. O diálogo abre numa thread (a janela do
//! aplicativo continua respondendo) e o resultado volta por um canal, lido a
//! cada quadro; ao escolher, o arquivo já é importado.

use super::*;
use std::path::PathBuf;

/// O que o arquivo escolhido vai alimentar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DialogTarget {
    /// Modelo 3D (STL, OBJ ou FCStd) como objeto.
    Model3D,
    /// Projeto Fritzing (.fzz).
    FzProject,
    /// Peça avulsa do Fritzing (.fzpz).
    FzPart,
    /// STL como molde de referência.
    MoldStl,
    /// Placa do KiCad (.kicad_pcb).
    KicadPcb,
    /// Pasta da biblioteca de peças do Fritzing.
    FzLibraryDir,
    ProjectOpen,
    ProjectSave,
}

impl DialogTarget {
    fn title(self) -> &'static str {
        match self {
            DialogTarget::Model3D => "Importar modelo 3D",
            DialogTarget::FzProject => "Abrir projeto Fritzing",
            DialogTarget::FzPart => "Importar peça do Fritzing",
            DialogTarget::MoldStl => "Importar STL como molde",
            DialogTarget::KicadPcb => "Abrir placa do KiCad",
            DialogTarget::FzLibraryDir => "Escolher a pasta da biblioteca",
            DialogTarget::ProjectOpen => "Abrir projeto",
            DialogTarget::ProjectSave => "Salvar projeto",
        }
    }

    /// Nome do filtro e extensões aceitas (vazio = pasta).
    /// Nos testes o seletor do sistema não abre, então ninguém chama.
    #[cfg_attr(test, allow(dead_code))]
    fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            DialogTarget::Model3D => ("Modelos 3D (STL, OBJ, FreeCAD)", &["stl", "obj", "fcstd"]),
            DialogTarget::FzProject => ("Projeto Fritzing (.fzz)", &["fzz"]),
            DialogTarget::FzPart => ("Peça Fritzing (.fzpz)", &["fzpz"]),
            DialogTarget::MoldStl => ("STL", &["stl"]),
            DialogTarget::KicadPcb => ("Placa KiCad (.kicad_pcb)", &["kicad_pcb"]),
            DialogTarget::FzLibraryDir => ("", &[]),
            DialogTarget::ProjectOpen | DialogTarget::ProjectSave => ("Projeto (.json)", &["json"]),
        }
    }
}

/// Diálogo aberto, aguardando a escolha do usuário.
pub(crate) struct PendingDialog {
    pub(crate) target: DialogTarget,
    pub(crate) rx: mpsc::Receiver<Option<PathBuf>>,
}

impl App {
    /// Texto do campo de caminho que corresponde ao alvo (para começar na pasta certa).
    fn dialog_start_dir(&self, target: DialogTarget) -> Option<PathBuf> {
        let text = match target {
            DialogTarget::Model3D => &self.obj.path,
            DialogTarget::FzProject => &self.fz.proj,
            DialogTarget::FzPart => &self.fz.path,
            DialogTarget::MoldStl => &self.stl_path,
            DialogTarget::KicadPcb => &self.fz.proj,
            DialogTarget::FzLibraryDir => &self.fz.dir,
            DialogTarget::ProjectOpen | DialogTarget::ProjectSave => &self.project_path,
        };
        let p = expand_path(text);
        let dir = if p.is_dir() {
            Some(p)
        } else {
            p.parent().map(|d| d.to_path_buf())
        };
        dir.filter(|d| d.is_dir())
    }

    /// Abre o seletor de arquivos do sistema para `target`.
    pub(crate) fn browse(&mut self, ctx: &egui::Context, target: DialogTarget) {
        if self.dialog.is_some() {
            self.status = "Já há uma janela de escolha de arquivo aberta.".into();
            return;
        }
        let start = self.dialog_start_dir(target);
        let save_name = std::path::Path::new(&self.project_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string());
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        // nos testes nunca se abre janela do sistema: o diálogo fica pendente
        #[cfg(test)]
        let _ = (&start, &save_name, &ctx);
        #[cfg(not(test))]
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().set_title(target.title());
            let (nome, exts) = target.filter();
            if !exts.is_empty() {
                d = d.add_filter(nome, exts);
            }
            if let Some(dir) = start {
                d = d.set_directory(dir);
            }
            let r = match target {
                DialogTarget::FzLibraryDir => d.pick_folder(),
                DialogTarget::ProjectSave => {
                    if let Some(n) = save_name {
                        d = d.set_file_name(n);
                    }
                    d.save_file()
                }
                _ => d.pick_file(),
            };
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        #[cfg(test)]
        std::mem::forget(tx); // canal aberto: o diálogo fica pendente
        self.dialog = Some(PendingDialog { target, rx });
        self.status = format!(
            "{}: escolha o arquivo na janela do sistema.",
            target.title()
        );
    }

    /// Lê o resultado do diálogo, se já veio, e aplica.
    pub(crate) fn poll_dialog(&mut self) {
        let Some(d) = &self.dialog else { return };
        let result = match d.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let target = d.target;
        self.dialog = None;
        match result {
            Some(path) => self.apply_dialog(target, &path.to_string_lossy()),
            None => self.status = "Nenhum arquivo escolhido.".into(),
        }
    }

    /// Usa o caminho escolhido: preenche o campo e já faz a importação.
    pub(crate) fn apply_dialog(&mut self, target: DialogTarget, path: &str) {
        match target {
            DialogTarget::Model3D => {
                self.obj.path = path.into();
                self.import_model(path);
            }
            DialogTarget::FzProject => {
                self.fz.proj = path.into();
                self.import_fz_project();
            }
            DialogTarget::FzPart => {
                self.fz.path = path.into();
                self.import_fz_part_file();
            }
            DialogTarget::MoldStl => {
                self.stl_path = path.into();
                self.import_stl_mold();
            }
            DialogTarget::KicadPcb => self.import_kicad_project(path),
            DialogTarget::FzLibraryDir => {
                self.fz.dir = path.into();
                self.start_index();
            }
            DialogTarget::ProjectOpen => {
                self.project_path = path.into();
                self.load_project();
            }
            DialogTarget::ProjectSave => {
                let mut p = path.to_string();
                if !p.to_lowercase().ends_with(".json") {
                    p.push_str(".json");
                }
                self.project_path = p;
                self.save_project();
            }
        }
    }
}
