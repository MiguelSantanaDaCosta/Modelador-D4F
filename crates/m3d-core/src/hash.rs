//! SHA-256 (nomes de arquivos guardados por conteúdo e assinaturas de pacotes).

use sha2::{Digest, Sha256};

/// SHA-256 em hexadecimal minúsculo (64 caracteres).
pub fn sha256_hex(dados: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(dados);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vetores_conhecidos() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
