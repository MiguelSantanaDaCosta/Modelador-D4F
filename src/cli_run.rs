//! Subcomandos sem janela: `gerar`, `verificar` e `info`.

use crate::app::App;
use crate::cli::{Comando, Parte};
use crate::enclosure::Part;
use crate::solid::{self, Solid};

/// Importa o projeto, marca tudo na caixa e devolve o `App` pronto.
fn carregar(entrada: &str) -> Result<App, String> {
    let mut a = App::sem_janela();
    if entrada.to_ascii_lowercase().ends_with(".kicad_pcb") {
        a.import_kicad_project(entrada);
    } else {
        a.fz.index = crate::fritzing::scan(&crate::fritzing::default_parts_dir());
        a.fz.proj = entrada.to_string();
        a.fz.replace = true;
        a.import_fz_project();
    }
    if a.molds.is_empty() {
        return Err(a.status.clone());
    }
    a.mark_on_box();
    Ok(a)
}

/// Gera uma das partes e devolve o sólido já na orientação de impressão.
fn gerar_parte(a: &mut App, parte: Part) -> Result<Solid, String> {
    a.generate_enclosure(parte, false);
    solid::build_defined(&a.sk, a.build_opts())
        .ok_or_else(|| format!("não foi possível gerar a peça: {}", a.status))
}

fn deslocar(s: &Solid, dx: f32) -> Solid {
    Solid {
        verts: s
            .verts
            .iter()
            .map(|v| *v + glam::Vec3::new(dx, 0.0, 0.0))
            .collect(),
        tris: s.tris.clone(),
        edges: s.edges.clone(),
    }
}

pub(crate) fn executar(c: Comando) -> Result<String, String> {
    match c {
        Comando::Info { entrada } => {
            let a = carregar(&entrada)?;
            let mut t = format!("{} componentes:\n", a.molds.len());
            for m in &a.molds {
                let (lo, hi) = m.body_box();
                let d = hi - lo;
                t += &format!(
                    "  - {} ({:.1} x {:.1} x {:.1} mm)\n",
                    m.comp.name, d.x, d.z, d.y
                );
            }
            if let Ok(l) = crate::enclosure::layout(&a.molds, &a.enc) {
                let d = l.out_max - l.out_min;
                t += &format!("caixa: {:.1} x {:.1} x {:.1} mm\n", d.x, d.z, d.y);
            }
            Ok(t)
        }
        Comando::Verificar { entrada } => {
            let mut a = carregar(&entrada)?;
            a.solid = Some(gerar_parte(&mut a, Part::Base)?);
            let stamp = a.check_stamp();
            let (r, esp) = a.calcular_verificacao(stamp, a.print.thick_limit)?;
            let avisos = r.warnings();
            let mut t = format!("avisos de impressão: {avisos}\n");
            match esp.min {
                Some(m) => {
                    t += &format!(
                        "espessura mínima: {m:.2} mm ({} regiões finas)\n",
                        esp.thin.len()
                    )
                }
                None => t += "espessura mínima: não medida\n",
            }
            if avisos > 0 { Err(t) } else { Ok(t) }
        }
        Comando::Gerar {
            entrada,
            saida,
            parte,
        } => {
            let mut a = carregar(&entrada)?;
            let mut pecas: Vec<(&str, Solid)> = vec![];
            if matches!(parte, Parte::Caixa | Parte::Ambas) {
                pecas.push(("Caixa", gerar_parte(&mut a, Part::Base)?));
            }
            if matches!(parte, Parte::Tampa | Parte::Ambas) {
                pecas.push(("Tampa", gerar_parte(&mut a, Part::Lid)?));
            }
            let cor = a.material.color;
            let tres_mf = saida.to_ascii_lowercase().ends_with(".3mf");
            let bytes = if tres_mf {
                let lista: Vec<(&str, &Solid, Option<[u8; 3]>)> =
                    pecas.iter().map(|(n, s)| (*n, s, Some(cor))).collect();
                crate::export::to_3mf_parts(&lista, "Caixa")?
            } else if saida.to_ascii_lowercase().ends_with(".stl") {
                // STL tem um objeto só: as peças ficam lado a lado
                let mut x = 0.0;
                let mut juntas = vec![];
                for (_, s) in &pecas {
                    let (lo, hi) = s.bounds();
                    juntas.push(deslocar(s, x - lo.x));
                    x += hi.x - lo.x + 10.0;
                }
                let refs: Vec<&Solid> = juntas.iter().collect();
                crate::export::merge(&refs).to_stl()
            } else {
                return Err("a saída deve terminar em .stl ou .3mf".into());
            };
            crate::safeio::gravar_atomico(std::path::Path::new(&saida), &bytes)
                .map_err(|e| format!("não foi possível gravar {saida}: {e}"))?;
            let nomes: Vec<&str> = pecas.iter().map(|p| p.0).collect();
            Ok(format!(
                "gravado {saida} ({}, {} KB)\n",
                nomes.join(" + "),
                bytes.len() / 1024
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemplo() -> Option<String> {
        let d = crate::fritzing::default_parts_dir();
        let ex = d.parent()?.join("exemplos/sketches/core");
        if !d.join("core").exists() {
            return None;
        }
        let mut v: Vec<_> = std::fs::read_dir(ex)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "fzz"))
            .collect();
        v.sort();
        v.first().map(|p| p.to_string_lossy().to_string())
    }

    #[test]
    fn gera_caixa_a_partir_de_placa_kicad() {
        let dir = std::env::temp_dir().join(format!("m3d-kicad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pcb = dir.join("placa.kicad_pcb").to_string_lossy().to_string();
        std::fs::write(&pcb, crate::app::KICAD_EXEMPLO).unwrap();
        let info = executar(Comando::Info {
            entrada: pcb.clone(),
        })
        .unwrap();
        assert!(
            info.contains("PCB (KiCad)") && info.contains("caixa:"),
            "{info}"
        );
        let mf = dir.join("k.3mf").to_string_lossy().to_string();
        let t = executar(Comando::Gerar {
            entrada: pcb,
            saida: mf.clone(),
            parte: Parte::Ambas,
        })
        .unwrap();
        assert!(t.contains("Caixa + Tampa"), "{t}");
        assert_eq!(&std::fs::read(&mf).unwrap()[..2], b"PK");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn gerar_info_e_erros_sem_janela() {
        let Some(proj) = exemplo() else { return };
        let info = executar(Comando::Info {
            entrada: proj.clone(),
        })
        .unwrap();
        assert!(
            info.contains("componentes") && info.contains("caixa:"),
            "{info}"
        );
        let dir = std::env::temp_dir().join(format!("m3d-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stl = dir.join("c.stl").to_string_lossy().to_string();
        let t = executar(Comando::Gerar {
            entrada: proj.clone(),
            saida: stl.clone(),
            parte: Parte::Ambas,
        })
        .unwrap();
        assert!(t.contains("Caixa + Tampa"), "{t}");
        let bytes = std::fs::read(&stl).unwrap();
        let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 84 + 50 * n, "STL binário consistente");
        let mf = dir.join("c.3mf").to_string_lossy().to_string();
        executar(Comando::Gerar {
            entrada: proj,
            saida: mf.clone(),
            parte: Parte::Tampa,
        })
        .unwrap();
        assert_eq!(&std::fs::read(&mf).unwrap()[..2], b"PK", "3MF é um zip");
        assert!(
            executar(Comando::Gerar {
                entrada: "nao-existe.fzz".into(),
                saida: stl,
                parte: Parte::Caixa
            })
            .is_err()
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
