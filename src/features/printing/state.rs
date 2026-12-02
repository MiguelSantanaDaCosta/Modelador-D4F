//! Estado da impressão: face na mesa, o que exportar, cor, a última
//! verificação e a análise de espessura, com as regras de "ficou velho".

use super::check::PrintReport;
use super::export::ExportScope;
use crate::printcheck::PrintFace;
use crate::thickness;
use std::hash::{Hash, Hasher};

pub(crate) struct PrintState {
    /// Face apoiada na mesa (Automática segue a opção de virar a tampa).
    pub(crate) face: PrintFace,
    /// Vira a peça ao exportar (modo automático).
    pub(crate) flip: bool,
    /// Inclui a cor da aparência no 3MF.
    pub(crate) color: bool,
    pub(crate) scope: ExportScope,
    /// Versão do sólido na última exportação (para a etapa Imprimir).
    pub(crate) exported_version: Option<u64>,
    /// Última verificação de impressão (vale enquanto o resultado não muda).
    pub(crate) report: Option<PrintReport>,
    pub(crate) show_overhangs: bool,
    /// Última análise de espessura e a versão do sólido em que foi feita.
    pub(crate) thick: Option<(u64, thickness::Report)>,
    pub(crate) thick_limit: f32,
    pub(crate) show_thin: bool,
}

impl PrintState {
    pub(crate) fn new() -> Self {
        PrintState {
            face: PrintFace::Auto,
            flip: false,
            color: true,
            scope: ExportScope::Box,
            exported_version: None,
            report: None,
            show_overhangs: true,
            thick: None,
            thick_limit: 1.2,
            show_thin: true,
        }
    }

    /// Código do que a verificação analisa. Só a caixa depende apenas da
    /// versão do sólido; com objetos entram a combinação, o escopo e, para
    /// "só os objetos", a seleção.
    pub(crate) fn stamp(&self, solid_version: u64, combined_key: u64, selected: &[u32]) -> u64 {
        if self.scope == ExportScope::Box {
            return solid_version;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (solid_version, combined_key, self.scope as u8).hash(&mut h);
        if self.scope == ExportScope::Objects {
            selected.hash(&mut h);
        }
        h.finish() | 1
    }

    /// A verificação guardada ainda corresponde ao resultado atual?
    pub(crate) fn report_is_current(&self, stamp: u64) -> bool {
        self.report.as_ref().is_some_and(|r| r.version == stamp)
    }

    /// A análise de espessura guardada vale para esta versão do sólido?
    pub(crate) fn thick_is_current(&self, solid_version: u64) -> bool {
        self.thick
            .as_ref()
            .is_some_and(|(v, _)| *v == solid_version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_caixa_depende_apenas_da_versao_do_solido() {
        let mut p = PrintState::new();
        assert_eq!(p.stamp(5, 99, &[1]), 5);
        p.scope = ExportScope::Combination;
        let comb = p.stamp(5, 99, &[1]);
        assert_ne!(comb, 5);
        assert_ne!(comb, p.stamp(5, 100, &[1]), "combinação nova");
        assert_eq!(comb, p.stamp(5, 99, &[2]), "a seleção não conta aqui");
        p.scope = ExportScope::Objects;
        assert_ne!(
            p.stamp(5, 99, &[1]),
            p.stamp(5, 99, &[2]),
            "a seleção conta"
        );
    }

    #[test]
    fn nada_guardado_nao_esta_atual() {
        let p = PrintState::new();
        assert!(!p.report_is_current(1) && !p.thick_is_current(1));
    }
}
