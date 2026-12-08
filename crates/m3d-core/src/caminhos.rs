//! Onde o programa guarda dados, configuração e cache. Tudo passa por aqui,
//! para que portar para Windows e macOS seja trocar só este arquivo.
//!
//! - Linux: `$XDG_DATA_HOME` (ou `~/.local/share`), `$XDG_CONFIG_HOME`
//!   (ou `~/.config`) e `$XDG_CACHE_HOME` (ou `~/.cache`).
//! - Windows: `%APPDATA%` e `%LOCALAPPDATA%`.
//! - macOS: `~/Library/Application Support` e `~/Library/Caches`.
//!
//! Nunca usa o diretório atual: iniciar o programa numa pasta alheia não pode
//! carregar nem gravar nada de lá.

use std::path::PathBuf;

const NOME: &str = "modelador3d";

fn var(nome: &str) -> Option<PathBuf> {
    std::env::var_os(nome)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    var("HOME").or_else(|| var("USERPROFILE"))
}

fn base(xdg: &str, relativo_linux: &str, windows: &str, relativo_mac: &str) -> PathBuf {
    let b = if cfg!(target_os = "windows") {
        var(windows).or_else(|| home().map(|h| h.join("AppData/Roaming")))
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join(relativo_mac))
    } else {
        var(xdg).or_else(|| home().map(|h| h.join(relativo_linux)))
    };
    // sem pasta pessoal conhecida: uma pasta temporária própria, nunca o diretório atual
    b.unwrap_or_else(|| std::env::temp_dir().join(format!("{NOME}-sem-home")))
}

/// Dados do usuário: autosave, peças do Fritzing, moldes, pacotes.
pub fn dados() -> PathBuf {
    base(
        "XDG_DATA_HOME",
        ".local/share",
        "APPDATA",
        "Library/Application Support",
    )
    .join(NOME)
}

/// Preferências.
pub fn config() -> PathBuf {
    base(
        "XDG_CONFIG_HOME",
        ".config",
        "APPDATA",
        "Library/Application Support",
    )
    .join(NOME)
}

/// Cache descartável (miniaturas, índices refeitos).
pub fn cache() -> PathBuf {
    if cfg!(target_os = "windows") {
        var("LOCALAPPDATA")
            .or_else(|| home().map(|h| h.join("AppData/Local")))
            .unwrap_or_else(std::env::temp_dir)
            .join(NOME)
    } else {
        base("XDG_CACHE_HOME", ".cache", "LOCALAPPDATA", "Library/Caches").join(NOME)
    }
}

/// Biblioteca de moldes do usuário (`*.json`).
pub fn moldes() -> PathBuf {
    dados().join("moldes")
}

/// Peças do Fritzing já extraídas.
pub fn pecas_fritzing() -> PathBuf {
    dados().join("fritzing-parts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nunca_usa_o_diretorio_atual_e_termina_no_nome_do_programa() {
        for p in [dados(), config(), cache(), moldes(), pecas_fritzing()] {
            assert!(p.is_absolute(), "{p:?} deve ser absoluto");
            assert!(p.to_string_lossy().contains(NOME));
        }
        assert!(moldes().starts_with(dados()));
    }
}
