//! Leitor de arquivos FreeCAD (`.FCStd`), sem depender do FreeCAD: abre o zip,
//! lê o documento e o BREP de cada objeto visível e o transforma em malha.
//! Sem egui.

pub(crate) mod brep;
pub(crate) mod document;
pub(crate) mod geom;
pub(crate) mod tessellate;

pub(crate) use tessellate::TessParams;

use crate::mold::MeshData;

/// Uma peça do documento FreeCAD já em malha, em mm e com Z para cima, como
/// no FreeCAD (a conversão de eixos fica por conta de quem importa).
pub(crate) struct FcPart {
    /// Nome interno do objeto no documento (único).
    pub(crate) name: String,
    /// Rótulo mostrado ao usuário.
    pub(crate) label: String,
    pub(crate) mesh: MeshData,
    /// A malha é um sólido fechado (permite furos e combinações).
    pub(crate) closed: bool,
}

pub(crate) struct FcRead {
    pub(crate) parts: Vec<FcPart>,
    /// Avisos do que foi ignorado ou falhou (um texto por item).
    pub(crate) notes: Vec<String>,
}

/// Lê um `.FCStd` e transforma em malha os objetos visíveis que têm sólidos ou
/// faces. Esboços e objetos sem geometria são ignorados e aparecem nos avisos.
pub(crate) fn read_file(path: &str, p: &TessParams) -> Result<FcRead, String> {
    let mut f = document::FcStd::open(path)?;
    let visiveis: Vec<(String, String, String)> = f
        .visible_shapes()
        .iter()
        .map(|o| {
            (
                o.name.clone(),
                o.label.clone(),
                o.shape_file.clone().unwrap_or_default(),
            )
        })
        .collect();
    if visiveis.is_empty() {
        return Err(
            "o arquivo não tem objetos visíveis com forma (no FreeCAD, deixe visível o que quer importar)"
                .into(),
        );
    }
    let (mut parts, mut notes) = (vec![], vec![]);
    for (name, label, arquivo) in visiveis {
        let texto = f.read_text(&arquivo)?;
        if texto.trim().is_empty() {
            notes.push(format!("{label}: sem geometria"));
            continue;
        }
        let brep = match brep::parse(&texto) {
            Ok(b) => b,
            Err(e) => {
                notes.push(format!("{label}: {e}"));
                continue;
            }
        };
        match tessellate::tessellate(&brep, p) {
            Ok(t) => {
                if !t.skipped.is_empty() {
                    notes.push(format!(
                        "{label}: {} face(s) não puderam ser trianguladas",
                        t.skipped.len()
                    ));
                }
                let closed = tessellate::is_closed(&t.mesh);
                parts.push(FcPart {
                    name,
                    label,
                    mesh: t.mesh,
                    closed,
                });
            }
            Err(e) if e.contains("não tem faces") => {
                notes.push(format!("{label}: só linhas (esboço), ignorado"))
            }
            Err(e) => notes.push(format!("{label}: {e}")),
        }
    }
    if parts.is_empty() {
        return Err(format!(
            "nenhum objeto visível pôde virar malha ({})",
            notes.first().cloned().unwrap_or_default()
        ));
    }
    Ok(FcRead { parts, notes })
}

#[cfg(test)]
mod tests {
    use super::document::FcStd;

    /// Passa por todos os BREPs dos arquivos em `FCSTD_ARQUIVOS` (caminhos
    /// separados por ':') e conta os que o analisador lê. Rode com
    /// `cargo test --release -- --ignored --nocapture le_todos_os_brep`.
    #[test]
    #[ignore]
    fn le_todos_os_brep_dos_arquivos_reais() {
        let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
            return;
        };
        let (mut ok, mut falhas, mut vazios) = (0, vec![], 0);
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
                println!("não abriu: {caminho}");
                continue;
            };
            let arquivos: Vec<String> = f
                .objects
                .iter()
                .filter_map(|o| o.shape_file.clone())
                .collect();
            for a in arquivos {
                let t = f.read_text(&a).unwrap();
                if t.trim().is_empty() {
                    vazios += 1;
                    continue;
                }
                match super::brep::parse(&t) {
                    Ok(_) => ok += 1,
                    Err(e) => falhas.push(format!("{caminho}:{a}: {e}")),
                }
            }
        }
        println!(
            "BREPs lidos: {ok}; vazios: {vazios}; falhas: {}",
            falhas.len()
        );
        for f in falhas.iter().take(12) {
            println!("  {f}");
        }
        assert!(falhas.is_empty());
    }

    /// Em todas as arestas reais com curva 3D e curva 2D numa superfície, o
    /// ponto 3D deve coincidir com o ponto da curva 2D levado à superfície.
    /// Mede a coerência entre curvas, superfícies e localizações.
    #[test]
    #[ignore]
    fn geometria_das_arestas_reais_e_coerente() {
        use super::brep::{EdgeRep, TShape};
        let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
            return;
        };
        let (mut pares, mut ruins, mut sem_avaliar) = (0usize, vec![], 0usize);
        let mut pior: f64 = 0.0;
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
                continue;
            };
            let arquivos: Vec<String> = f
                .objects
                .iter()
                .filter_map(|o| o.shape_file.clone())
                .collect();
            for a in arquivos {
                let t = f.read_text(&a).unwrap();
                if t.trim().is_empty() {
                    continue;
                }
                let b = super::brep::parse(&t).unwrap();
                for sh in &b.shapes {
                    let TShape::Edge {
                        reps,
                        degenerated: false,
                        ..
                    } = sh
                    else {
                        continue;
                    };
                    let Some((c, l3, first, last)) = reps.iter().find_map(|r| match r {
                        EdgeRep::Curve3D {
                            curve,
                            loc,
                            first,
                            last,
                        } => Some((*curve, *loc, *first, *last)),
                        _ => None,
                    }) else {
                        continue;
                    };
                    for r in reps {
                        let (pc, s, ls, pf, pl) = match r {
                            EdgeRep::OnSurface {
                                pcurve,
                                surface,
                                loc,
                                first,
                                last,
                            } => (*pcurve, *surface, *loc, *first, *last),
                            EdgeRep::OnClosedSurface {
                                pcurve1,
                                surface,
                                loc,
                                first,
                                last,
                                ..
                            } => (*pcurve1, *surface, *loc, *first, *last),
                            _ => continue,
                        };
                        let mut max: f64 = 0.0;
                        let mut ok = true;
                        for k in 0..=6 {
                            // cada curva tem o seu intervalo: compara pelo parâmetro normalizado
                            let sn = k as f64 / 6.0;
                            let tt = first + (last - first) * sn;
                            let t2 = pf + (pl - pf) * sn;
                            let p3 = b.curve3(c).and_then(|c| c.point(tt));
                            let uv = b.curve2(pc).and_then(|c| c.point(t2));
                            let q =
                                uv.and_then(|uv| b.surface(s).and_then(|s| s.point(uv.x, uv.y)));
                            match (p3, q) {
                                (Some(p3), Some(q)) => {
                                    let a = b.location(l3).transform_point3(p3);
                                    let q = b.location(ls).transform_point3(q);
                                    max = max.max((a - q).length());
                                }
                                _ => ok = false,
                            }
                        }
                        if !ok {
                            sem_avaliar += 1;
                            continue;
                        }
                        pares += 1;
                        pior = pior.max(max);
                        if max > 1e-3 {
                            let nome = |d: String| {
                                d.split(|c: char| !c.is_alphanumeric())
                                    .next()
                                    .unwrap_or("")
                                    .to_string()
                            };
                            ruins.push(format!(
                                "{a}: erro {max:.3} superfície {} curva3d {} curva2d {}",
                                nome(format!("{:?}", b.surface(s).unwrap())),
                                nome(format!("{:?}", b.curve3(c).unwrap())),
                                nome(format!("{:?}", b.curve2(pc).unwrap()))
                            ));
                        }
                    }
                }
            }
        }
        println!(
            "pares checados: {pares}; sem avaliar: {sem_avaliar}; pior erro: {pior:.2e}; acima de 1e-3: {}",
            ruins.len()
        );
        let mut resumo: std::collections::BTreeMap<String, usize> = Default::default();
        for r in &ruins {
            let chave = r
                .split("erro")
                .nth(1)
                .unwrap_or("")
                .split_once(' ')
                .map(|x| x.1)
                .unwrap_or("")
                .to_string();
            *resumo.entry(chave).or_default() += 1;
        }
        for (k, n) in &resumo {
            println!("  {n:4} × {k}");
        }
        // as raras arestas com tolerância alta (retas com 0,07 a 0,6 mm de folga)
        // não contam: o resto precisa fechar
        assert!(
            (ruins.len() as f64) < pares as f64 * 0.001,
            "{} de {pares} pares não fecham",
            ruins.len()
        );
    }

    /// Malha todos os BREPs dos arquivos reais e mede: quantos fecham (cada
    /// aresta em exatos dois triângulos), quantas faces falham e por quê.
    #[test]
    #[ignore]
    fn malha_de_todos_os_brep_reais() {
        use super::tessellate::{TessParams, tessellate, tests_util};
        let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
            return;
        };
        let (mut total, mut sem_faces, mut fechadas, mut abertas) = (0, 0, 0, 0);
        let (mut faces, mut falhas) = (0usize, 0usize);
        let mut motivos: std::collections::BTreeMap<String, usize> = Default::default();
        let mut abertas_lista = vec![];
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
                continue;
            };
            let arquivos: Vec<String> = f
                .objects
                .iter()
                .filter_map(|o| o.shape_file.clone())
                .collect();
            for a in arquivos {
                let t = f.read_text(&a).unwrap();
                if t.trim().is_empty() {
                    continue;
                }
                let b = super::brep::parse(&t).unwrap();
                total += 1;
                match tessellate(&b, &TessParams::default()) {
                    Err(e) => {
                        sem_faces += 1;
                        *motivos.entry(format!("sem malha: {e}")).or_default() += 1;
                    }
                    Ok(m) => {
                        faces += m.faces;
                        falhas += m.skipped.len();
                        for s in &m.skipped {
                            let motivo = s.split(": ").nth(1).unwrap_or("").to_string();
                            *motivos.entry(motivo).or_default() += 1;
                        }
                        if m.skipped.is_empty() {
                            match tests_util::fechada(&m.mesh) {
                                Ok(()) => fechadas += 1,
                                Err(e) => {
                                    abertas += 1;
                                    abertas_lista.push(format!("{a}: {e}"));
                                }
                            }
                        }
                    }
                }
            }
        }
        println!(
            "BREPs: {total}; sem malha: {sem_faces}; fechados: {fechadas}; abertos: {abertas}; faces: {faces}; faces com falha: {falhas}"
        );
        for (k, n) in &motivos {
            println!("  {n:5} × {k}");
        }
        for a in abertas_lista.iter().take(8) {
            println!("  aberto: {a}");
        }
    }

    /// Mostra as arestas abertas de um BREP: `FCSTD_ALVO=Pocket.Shape.brp`.
    #[test]
    #[ignore]
    fn diagnostico_de_arestas_abertas() {
        use super::tessellate::{TessParams, depuracao};
        let (Ok(lista), Ok(alvo)) = (std::env::var("FCSTD_ARQUIVOS"), std::env::var("FCSTD_ALVO"))
        else {
            return;
        };
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
                continue;
            };
            if !f
                .objects
                .iter()
                .any(|o| o.shape_file.as_deref() == Some(alvo.as_str()))
            {
                continue;
            }
            let b = super::brep::parse(&f.read_text(&alvo).unwrap()).unwrap();
            println!("== {caminho}");
            for l in depuracao::arestas_abertas(&b, &TessParams::default())
                .iter()
                .take(15)
            {
                println!("  {l}");
            }
        }
    }

    /// O que o app importaria: só os objetos visíveis com forma. Mede quantos
    /// viram malha fechada, por arquivo.
    #[test]
    #[ignore]
    fn malha_dos_objetos_visiveis() {
        use super::tessellate::{TessParams, tessellate, tests_util};
        let Ok(lista) = std::env::var("FCSTD_ARQUIVOS") else {
            return;
        };
        for caminho in lista.split(':').filter(|c| !c.is_empty()) {
            let Ok(mut f) = FcStd::open(caminho) else {
                continue;
            };
            let visiveis: Vec<(String, String)> = f
                .visible_shapes()
                .iter()
                .map(|o| (o.label.clone(), o.shape_file.clone().unwrap()))
                .collect();
            let mut linhas = vec![];
            for (rotulo, arq) in visiveis {
                let t = f.read_text(&arq).unwrap();
                if t.trim().is_empty() {
                    linhas.push(format!("    {rotulo}: vazio"));
                    continue;
                }
                let b = super::brep::parse(&t).unwrap();
                let ini = std::time::Instant::now();
                match tessellate(&b, &TessParams::default()) {
                    Err(e) => linhas.push(format!("    {rotulo}: sem malha ({e})")),
                    Ok(m) => {
                        let estado = match tests_util::fechada(&m.mesh) {
                            Ok(()) => "fechada".to_string(),
                            Err(e) => format!("ABERTA ({e})"),
                        };
                        linhas.push(format!(
                            "    {rotulo} [{}]: vol {:.2}, {} tri, {} faces, {} falhas, {estado}, {:.0} ms",
                            arq.trim_end_matches(".Shape.brp"),
                            tests_util::volume(&m.mesh),
                            m.mesh.tris.len(),
                            m.faces,
                            m.skipped.len(),
                            ini.elapsed().as_secs_f64() * 1000.0
                        ));
                    }
                }
            }
            let nome = caminho.rsplit('/').next().unwrap_or(caminho);
            println!("== {nome}: {} visíveis", linhas.len());
            for l in linhas.iter().take(8) {
                println!("{l}");
            }
        }
    }
}
