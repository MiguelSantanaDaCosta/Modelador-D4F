//! Tarefas em segundo plano com cancelamento e proteção contra pânico.
//!
//! Trabalhos que leem arquivos de terceiros (FCStd, BREP, Delaunay) podem ser
//! lentos ou falhar de formas inesperadas. Rodá-los na thread da interface
//! congela a janela e, num pânico, derruba o programa com o trabalho do
//! usuário. Aqui cada tarefa roda numa thread própria; o pânico vira erro e o
//! cancelamento é cooperativo: o código pesado chama [`cancelada`] nos laços.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Pedido de cancelamento compartilhado entre a interface e a tarefa.
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>, Option<Instant>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Cancelada pelo usuário ou com o prazo estourado.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed) || self.1.is_some_and(|d| Instant::now() >= d)
    }
}

thread_local! {
    static ATUAL: RefCell<Option<Cancel>> = const { RefCell::new(None) };
}

/// A tarefa em execução nesta thread foi cancelada? Sempre `false` fora de uma tarefa.
pub fn cancelada() -> bool {
    ATUAL.with(|c| c.borrow().as_ref().is_some_and(Cancel::is_cancelled))
}

/// O prazo da tarefa desta thread estourou (e ninguém cancelou à mão)?
pub fn prazo_estourado() -> bool {
    ATUAL.with(|c| {
        c.borrow()
            .as_ref()
            .is_some_and(|c| !c.0.load(Ordering::Relaxed) && c.is_cancelled())
    })
}

/// Troca [`CANCELADO`] por [`PRAZO_ESGOTADO`] quando foi o prazo que estourou.
pub fn traduzir_prazo<T>(r: Result<T, String>) -> Result<T, String> {
    match r {
        Err(e) if e == CANCELADO && prazo_estourado() => Err(PRAZO_ESGOTADO.into()),
        r => r,
    }
}

/// Mensagem padrão devolvida por código que percebeu o cancelamento.
pub const CANCELADO: &str = "cancelado pelo usuário";

/// Devolvida no lugar de [`CANCELADO`] quando foi o prazo que estourou.
pub const PRAZO_ESGOTADO: &str = "demorou demais e foi interrompido (o arquivo é muito \
complexo ou está corrompido)";

/// Prazo padrão de uma tarefa. Arquivos reais levam menos de 1 s; passar disso
/// por muito tempo indica entrada gigante, corrompida ou forjada.
pub const PRAZO_PADRAO: Duration = Duration::from_secs(90);

pub struct Job<T> {
    pub label: String,
    rx: mpsc::Receiver<Result<T, String>>,
    cancel: Cancel,
    started: Instant,
}

impl<T: Send + 'static> Job<T> {
    /// Inicia `f` numa thread própria. Pânicos viram `Err("falha interna: ...")`.
    pub fn spawn(
        label: impl Into<String>,
        f: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Job<T> {
        Self::spawn_com_prazo(label, None, f)
    }

    /// Como `spawn`, mas a tarefa é cancelada sozinha depois de `prazo`. O erro
    /// devolvido nesse caso é [`PRAZO_ESGOTADO`] (em vez de [`CANCELADO`]).
    pub fn spawn_com_prazo(
        label: impl Into<String>,
        prazo: Option<Duration>,
        f: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Job<T> {
        let (tx, rx) = mpsc::channel();
        let cancel = Cancel(Arc::default(), prazo.map(|p| Instant::now() + p));
        let na_thread = cancel.clone();
        let label = label.into();
        let r = std::thread::Builder::new()
            .name(format!("job: {label}"))
            .stack_size(16 << 20)
            .spawn(move || {
                ATUAL.with(|c| *c.borrow_mut() = Some(na_thread));
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
                    .unwrap_or_else(|e| Err(format!("falha interna: {}", mensagem_de(&*e))));
                let _ = tx.send(r);
            });
        if let Err(e) = r {
            // sem thread não há como rodar; o `poll` devolverá o erro
            let (tx2, rx2) = mpsc::channel();
            let _ = tx2.send(Err(format!("não foi possível iniciar a tarefa: {e}")));
            return Job {
                label,
                rx: rx2,
                cancel,
                started: Instant::now(),
            };
        }
        Job {
            label,
            rx,
            cancel,
            started: Instant::now(),
        }
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// Cancelamento por prazo vira uma mensagem própria.
    fn traduzir(&self, r: Result<T, String>) -> Result<T, String> {
        match r {
            Err(e) if e == CANCELADO && !self.cancel.0.load(Ordering::Relaxed) => {
                Err(PRAZO_ESGOTADO.into())
            }
            r => r,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// `Some` quando terminou (com sucesso, erro ou pânico); `None` se ainda roda.
    pub fn poll(&self) -> Option<Result<T, String>> {
        match self.rx.try_recv() {
            Ok(r) => Some(self.traduzir(r)),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("a tarefa terminou sem resultado".into()))
            }
        }
    }

    /// Espera o fim (usado em testes e em operações de linha de comando).
    pub fn wait(&self) -> Result<T, String> {
        let r = self
            .rx
            .recv()
            .unwrap_or_else(|_| Err("a tarefa terminou sem resultado".into()));
        self.traduzir(r)
    }
}

impl<T> Drop for Job<T> {
    /// Descartar a tarefa (fechar o app, trocar de projeto) pede o cancelamento.
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn mensagem_de(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "erro desconhecido".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devolve_o_resultado() {
        let j = Job::spawn("soma", || Ok(2 + 2));
        assert_eq!(j.wait().unwrap(), 4);
    }

    #[test]
    fn panico_vira_erro_e_nao_derruba() {
        let j: Job<u32> = Job::spawn("ruim", || panic!("boom {}", 7));
        let e = j.wait().unwrap_err();
        assert!(e.contains("falha interna") && e.contains("boom 7"), "{e}");
    }

    #[test]
    fn cancelamento_chega_a_tarefa() {
        let j: Job<u32> = Job::spawn("laco", || {
            while !cancelada() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(CANCELADO.into())
        });
        assert!(j.poll().is_none());
        j.cancel();
        assert_eq!(j.wait().unwrap_err(), CANCELADO);
    }

    #[test]
    fn prazo_estourado_cancela_sozinho_com_mensagem_propria() {
        let j: Job<u32> = Job::spawn_com_prazo("lenta", Some(Duration::from_millis(30)), || {
            while !cancelada() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(CANCELADO.into())
        });
        assert_eq!(j.wait().unwrap_err(), PRAZO_ESGOTADO);
        // cancelar à mão continua com a mensagem de cancelamento
        let k: Job<u32> = Job::spawn_com_prazo("lenta", Some(Duration::from_secs(60)), || {
            while !cancelada() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(CANCELADO.into())
        });
        k.cancel();
        assert_eq!(k.wait().unwrap_err(), CANCELADO);
    }

    #[test]
    fn fora_de_tarefa_nunca_esta_cancelada() {
        assert!(!cancelada());
    }
}
