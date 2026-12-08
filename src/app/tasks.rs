//! Tarefas pesadas em segundo plano, sem congelar a janela.
//!
//! Duas formas de uso:
//! - [`App::executar`]: o trabalho recebe só dados (`Send`) e devolve um
//!   resultado; `concluir` roda na thread da interface quando ele chega.
//! - [`App::executar_em_copia`]: o trabalho recebe uma **cópia de trabalho** do
//!   `App` (sem janela), reconstruída de um instantâneo do projeto. Assim o
//!   mesmo código que já existe (`export_pieces`, verificações...) roda fora da
//!   interface sem ser reescrito, e o usuário pode continuar editando.
//!
//! Cada tarefa mostra tempo e botão Cancelar na barra de status, captura
//! pânicos (viram mensagem de erro) e é cancelada se for descartada.

use super::*;
use crate::jobs::Job;

type Aplicar = Box<dyn FnOnce(&mut App) + Send>;

struct Tarefa {
    job: Job<Aplicar>,
}

pub(crate) struct Tarefas {
    em_andamento: Vec<Tarefa>,
    /// Espera cada tarefa terminar já na chamada (testes e uso sem quadros).
    pub(crate) sincronas: bool,
}

impl Tarefas {
    pub(crate) fn new() -> Self {
        Tarefas {
            em_andamento: vec![],
            sincronas: cfg!(test),
        }
    }

    pub(crate) fn rotulos(&self) -> Vec<(String, f32)> {
        self.em_andamento
            .iter()
            .map(|t| (t.job.label.clone(), t.job.elapsed().as_secs_f32()))
            .collect()
    }

    pub(crate) fn ocupado(&self) -> bool {
        !self.em_andamento.is_empty()
    }
}

impl App {
    /// Roda `trabalho` numa thread; `concluir` recebe o resultado na interface.
    /// Se a tarefa for cancelada, `concluir` recebe `Err(jobs::CANCELADO)`.
    pub(crate) fn executar<R: Send + 'static>(
        &mut self,
        rotulo: impl Into<String>,
        trabalho: impl FnOnce() -> Result<R, String> + Send + 'static,
        concluir: impl FnOnce(&mut App, Result<R, String>) + Send + 'static,
    ) {
        let rotulo = rotulo.into();
        let job =
            Job::spawn_com_prazo(rotulo.clone(), Some(crate::jobs::PRAZO_PADRAO), move || {
                let r = crate::jobs::traduzir_prazo(trabalho());
                Ok(Box::new(move |app: &mut App| concluir(app, r)) as Aplicar)
            });
        self.tasks.em_andamento.push(Tarefa { job });
        if self.tasks.sincronas {
            self.esperar_tarefas();
        }
    }

    /// Como [`App::executar`], mas o trabalho roda sobre uma cópia do projeto atual.
    pub(crate) fn executar_em_copia<R: Send + 'static>(
        &mut self,
        rotulo: impl Into<String>,
        trabalho: impl FnOnce(&mut App) -> Result<R, String> + Send + 'static,
        concluir: impl FnOnce(&mut App, Result<R, String>) + Send + 'static,
    ) {
        let projeto = self.project();
        let selecao = self.obj.selected.clone();
        self.executar(
            rotulo,
            move || {
                let mut w = App::sem_janela();
                w.restore_project(projeto);
                w.obj.selected = selecao;
                w.solid = solid::build_defined(&w.sk, BuildOpts::default());
                trabalho(&mut w)
            },
            concluir,
        );
    }

    /// Consulta as tarefas; chamada a cada quadro.
    pub(crate) fn poll_tarefas(&mut self, ctx: &egui::Context) {
        let mut prontas: Vec<Result<Aplicar, String>> = vec![];
        let mut rotulos = vec![];
        self.tasks.em_andamento.retain(|t| match t.job.poll() {
            None => true,
            Some(r) => {
                rotulos.push(t.job.label.clone());
                prontas.push(r);
                false
            }
        });
        for (r, rotulo) in prontas.into_iter().zip(rotulos) {
            match r {
                Ok(aplicar) => aplicar(self),
                Err(e) => self.status = format!("{rotulo}: {e}"),
            }
        }
        if self.tasks.ocupado() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Bloqueia até todas as tarefas acabarem.
    pub(crate) fn esperar_tarefas(&mut self) {
        while self.tasks.ocupado() {
            let t = self.tasks.em_andamento.remove(0);
            match t.job.wait() {
                Ok(aplicar) => aplicar(self),
                Err(e) => self.status = format!("{}: {e}", t.job.label),
            }
        }
    }

    /// Cancela todas as tarefas em andamento.
    pub(crate) fn cancelar_tarefas(&mut self) {
        if self.tasks.ocupado() {
            for t in self.tasks.em_andamento.drain(..) {
                t.job.cancel();
            }
            self.status = "Tarefa cancelada.".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projeto_e_resultados_podem_cruzar_threads() {
        fn send<T: Send>() {}
        send::<Project>();
        send::<crate::mold::MeshData>();
    }

    #[test]
    fn concluir_roda_na_interface_com_o_resultado() {
        let mut a = App::new();
        a.fz.rx = None;
        a.tasks.sincronas = false;
        a.executar(
            "soma",
            || Ok(40 + 2),
            |app, r| {
                app.status = format!("deu {}", r.unwrap());
            },
        );
        assert!(a.tasks.ocupado() || a.status == "deu 42");
        let ctx = egui::Context::default();
        for _ in 0..500 {
            a.poll_tarefas(&ctx);
            if !a.tasks.ocupado() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(a.status, "deu 42");
    }

    #[test]
    fn panico_na_tarefa_vira_mensagem_e_o_app_continua() {
        let mut a = App::new();
        a.fz.rx = None;
        a.executar::<u8>(
            "ruim",
            || panic!("explodiu"),
            |app, _| app.status = "nunca".into(),
        );
        assert!(
            a.status.contains("ruim") && a.status.contains("explodiu"),
            "{}",
            a.status
        );
        assert!(!a.tasks.ocupado());
    }

    #[test]
    fn cancelar_descarta_sem_aplicar_o_resultado() {
        let mut a = App::new();
        a.fz.rx = None;
        a.tasks.sincronas = false;
        a.executar::<u8>(
            "lenta",
            || {
                while !crate::jobs::cancelada() {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                Err(crate::jobs::CANCELADO.into())
            },
            |app, _| app.status = "aplicou".into(),
        );
        a.cancelar_tarefas();
        assert!(!a.tasks.ocupado());
        assert_eq!(a.status, "Tarefa cancelada.");
    }

    #[test]
    fn copia_de_trabalho_ve_o_projeto_mas_nao_altera_o_original() {
        let mut a = App::new();
        a.fz.rx = None;
        a.molds.push(PlacedMold::new(a.library[0].clone()));
        a.executar_em_copia(
            "copia",
            |w| {
                let n = w.molds.len();
                w.molds.clear();
                Ok(n)
            },
            |app, r| app.status = format!("copia viu {} componente(s)", r.unwrap()),
        );
        assert_eq!(a.status, "copia viu 1 componente(s)");
        assert_eq!(a.molds.len(), 1, "o original não pode mudar");
    }
}
