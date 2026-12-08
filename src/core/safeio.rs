//! Leitura de arquivos com teto de tamanho, para entradas que vêm de terceiros
//! (modelos, projetos, pacotes). Sem isso, um arquivo forjado pode esgotar a
//! memória (`/dev/zero`, zip bomb) ou travar a interface (FIFO).

use std::io::Read;
use std::path::Path;

/// Teto para modelos 3D e pacotes (STL, OBJ, FCStd, fzz, fzpz).
pub(crate) const MAX_MODELO: u64 = 1 << 30; // 1 GiB
/// Teto para projetos salvos e bibliotecas em JSON.
pub(crate) const MAX_PROJETO: u64 = 256 << 20; // 256 MiB
/// Teto para cada arquivo interno de um zip (XML, SVG, BREP) depois de expandido.
pub(crate) const MAX_ENTRADA_ZIP: u64 = 512 << 20; // 512 MiB

/// Confere que o caminho é um arquivo comum (não FIFO, dispositivo ou pasta) e
/// que cabe no teto.
pub(crate) fn verificar(path: &Path, max: u64) -> Result<u64, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("o caminho não é um arquivo comum".into());
    }
    if meta.len() > max {
        return Err(format!(
            "arquivo grande demais ({} MiB; o limite é {} MiB)",
            meta.len() >> 20,
            max >> 20
        ));
    }
    Ok(meta.len())
}

/// Lê um arquivo inteiro respeitando o teto, mesmo que ele cresça durante a leitura.
pub(crate) fn ler(path: impl AsRef<Path>, max: u64) -> Result<Vec<u8>, String> {
    let path = path.as_ref();
    verificar(path, max)?;
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    ler_de(f, max)
}

pub(crate) fn ler_texto(path: impl AsRef<Path>, max: u64) -> Result<String, String> {
    let bytes = ler(path, max)?;
    String::from_utf8(bytes).map_err(|_| "o arquivo não é texto UTF-8".into())
}

/// Lê de qualquer fonte (por exemplo uma entrada de zip) com teto de bytes.
pub(crate) fn ler_de(r: impl Read, max: u64) -> Result<Vec<u8>, String> {
    let mut buf = vec![];
    r.take(max + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > max {
        return Err(format!(
            "conteúdo expandido passa do limite de {} MiB (arquivo forjado?)",
            max >> 20
        ));
    }
    Ok(buf)
}

/// Grava sem nunca deixar o arquivo pela metade: escreve num temporário na mesma
/// pasta, força para o disco e troca por `rename` (atômico). A versão anterior
/// fica em `<arquivo>.bak`. Uma queda de energia ou falha no meio da gravação
/// deixa o arquivo antigo intacto.
pub(crate) fn gravar_atomico(path: impl AsRef<Path>, dados: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let path = path.as_ref();
    let nome = path
        .file_name()
        .ok_or("caminho sem nome de arquivo")?
        .to_string_lossy()
        .into_owned();
    let tmp = path.with_file_name(format!("{nome}.tmp"));
    let escrever = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(dados)?;
        f.sync_all()?;
        Ok(())
    };
    if let Err(e) = escrever() {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if path.is_file() {
        let _ = std::fs::copy(path, path.with_file_name(format!("{nome}.bak")));
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recusa_pasta_e_dispositivo() {
        assert!(ler("/tmp", 10).is_err());
        assert!(ler("/dev/zero", 1 << 20).is_err());
    }

    #[test]
    fn corta_fonte_infinita_no_teto() {
        let r = ler_de(std::io::repeat(0), 1000);
        assert!(r.unwrap_err().contains("limite"));
        assert_eq!(ler_de(&b"abc"[..], 10).unwrap(), b"abc");
    }

    #[test]
    fn gravacao_atomica_troca_o_arquivo_e_guarda_a_versao_anterior() {
        let d = std::env::temp_dir().join(format!("atomico-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.json");
        gravar_atomico(&p, b"um").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"um");
        assert!(!d.join("a.json.bak").exists());
        gravar_atomico(&p, b"dois").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"dois");
        assert_eq!(std::fs::read(d.join("a.json.bak")).unwrap(), b"um");
        assert!(!d.join("a.json.tmp").exists(), "temporário deve sumir");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn recusa_arquivo_acima_do_teto() {
        let p = std::env::temp_dir().join("safeio_teto.bin");
        std::fs::write(&p, vec![0u8; 100]).unwrap();
        assert!(ler(&p, 50).unwrap_err().contains("grande demais"));
        assert_eq!(ler(&p, 100).unwrap().len(), 100);
        let _ = std::fs::remove_file(p);
    }
}
