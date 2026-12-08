//! Provas de conceito de segurança: entradas hostis contra os leitores de
//! arquivo do aplicativo. Todas são `#[ignore]` porque algumas derrubam o
//! processo de propósito; rode uma por vez com `scripts/seguranca.sh`.
//!
//! Cada teste imita o que um invasor faria: entregar um arquivo (.FCStd, .fzz,
//! .fzpz, STL, OBJ, projeto .json) que o usuário abre em boa-fé.

use std::io::Write;

fn zip_de(arquivos: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (n, c) in arquivos {
            z.start_file(*n, o).unwrap();
            z.write_all(c).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

fn pico_de_memoria_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0)
}

/// BREP com contagem gigante: `Vec::with_capacity(n)` com n vindo do arquivo.
#[test]
fn poc_brep_locations_gigante() {
    let n: u64 = std::env::var("N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000_000_000);
    let txt = format!("CASCADE Topology V1\nLocations {n}\n");
    let r = crate::fcstd::brep::parse(&txt);
    assert!(r.is_err(), "o BREP forjado deveria ser recusado");
}

/// BREP com multiplicidade de nó gigante em B-spline (`repeat_n(v, m)`).
#[test]
fn poc_brep_multiplicidade_de_no() {
    let m: u64 = std::env::var("N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4_000_000_000);
    let txt = format!(
        "CASCADE Topology V1\nLocations 0\nCurve2ds 0\nCurves 1\n7 0 0 1 2 2\n0 0 0 1 0 0\n0 {m} 1 {m}\nPolygon3D 0\nPolygonOnTriangulations 0\nSurfaces 0\nTriangulations 0\nTShapes 0\n"
    );
    let r = crate::fcstd::brep::parse(&txt);
    assert!(r.is_err(), "o BREP forjado deveria ser recusado");
}

/// FCStd com Document.xml de `GB` gigabytes de zeros (zip bomb, ~1000:1).
#[test]
#[ignore]
fn poc_zip_bomb_fcstd() {
    let gb: usize = std::env::var("GB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let mut xml = b"<Document>".to_vec();
    xml.resize(gb << 30, b' ');
    let zip = zip_de(&[("Document.xml", xml)]);
    println!("zip de {} KiB expande para {gb} GiB", zip.len() / 1024);
    let r = crate::fcstd::document::FcStd::from_bytes(zip);
    println!(
        "resultado: {:?}; pico {} MiB",
        r.err(),
        pico_de_memoria_kb() / 1024
    );
}

/// "Billion laughs" em XML com DTD habilitado (leitor do Fritzing).
#[test]
#[ignore]
fn poc_xml_entidades_em_cascata() {
    let mut dtd = String::from("<!DOCTYPE fz [<!ENTITY a0 \"AAAAAAAAAA\">");
    for i in 1..=9 {
        let prev = format!("&a{};", i - 1).repeat(10);
        dtd += &format!("<!ENTITY a{i} \"{prev}\">");
    }
    dtd += "]><module><title>&a9;</title></module>";
    let t = std::time::Instant::now();
    let r = crate::fritzing::parse_fzp(&dtd);
    println!("parse_fzp: {:?} em {:?}", r.is_some(), t.elapsed());
}

/// XML aninhado a 100 mil níveis.
#[test]
#[ignore]
fn poc_xml_aninhamento_profundo() {
    let mut s = String::from("<module>");
    s += &"<a>".repeat(100_000);
    s += &"</a>".repeat(100_000);
    s += "</module>";
    let r = crate::fritzing::parse_fzp(&s);
    println!("resultado: {:?}", r.is_some());
}

/// SVG com `<use>` em cascata: 10^k renderizações (CPU).
#[test]
#[ignore]
fn poc_svg_use_exponencial() {
    let mut s = String::from(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='10' height='10'><defs><rect id='r0' width='1' height='1'/>",
    );
    for i in 1..=12 {
        s += &format!("<g id='r{i}'>");
        for _ in 0..10 {
            s += &format!("<use xlink:href='#r{}'/>", i - 1);
        }
        s += "</g>";
    }
    s += "</defs><use xlink:href='#r12'/></svg>";
    let t = std::time::Instant::now();
    let r = crate::fritzing::render_svg(&s, 64, 64, [255; 4]);
    println!("render: {:?} em {:?}", r.is_some(), t.elapsed());
}

/// SVG que referencia um arquivo local arbitrário (`<image href=/etc/...>`).
#[test]
#[ignore]
fn poc_svg_le_arquivo_local() {
    let alvo = std::env::var("ALVO").unwrap_or("/etc/hostname".into());
    let s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='10' height='10'><image xlink:href='{alvo}' width='10' height='10'/></svg>"
    );
    // O usvg abre o caminho; só vira pixel se for imagem válida, mas o acesso ocorre.
    let r = crate::fritzing::render_svg(&s, 64, 64, [255; 4]);
    println!("render: {:?}", r.is_some());
}

/// STL/OBJ com NaN e infinito.
#[test]
#[ignore]
fn poc_obj_nan_inf() {
    let obj =
        "v nan nan nan\nv inf 0 0\nv 0 -inf 1e38\nv 1e38 1e38 1e38\nf 1 2 3\nf 1 3 4\nf 2 3 4\n";
    let m = crate::objects::parse_obj(obj);
    println!("obj: {:?}", m.as_ref().map(|m| m.tris.len()));
    if let Ok(mut m) = m {
        crate::objects::recenter(&mut m);
        let o = crate::objects::Object3D::new(1, "x", "x.obj", m);
        println!("sólido: {:?}", o.to_solid().map(|s| s.volume()));
    }
}

/// Projeto .json apontando o STL para um arquivo infinito.
#[test]
#[ignore]
fn poc_projeto_aponta_para_dev_zero() {
    let alvo = std::env::var("ALVO").unwrap_or("/dev/zero".into());
    let r = crate::mold::load_stl(&alvo);
    println!("resultado: {:?}", r.err());
}

/// Cabeçalho de STL binário com milhões de triângulos mas arquivo curto.
#[test]
#[ignore]
fn poc_stl_binario_contagem_falsa() {
    let mut d = vec![0u8; 84];
    d[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
    let p = std::env::temp_dir().join("poc_contagem.stl");
    std::fs::write(&p, d).unwrap();
    let r = crate::mold::load_stl(p.to_str().unwrap());
    println!("resultado: {:?}", r.err());
}

/// Fuzzer de mutação sobre BREPs reais: nenhuma entrada pode dar pânico
/// nem passar de alguns segundos. Registra a semente antes de cada rodada.
#[test]
#[ignore]
fn fuzz_brep_mutacao() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let iter: u64 = std::env::var("ITER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let base: Vec<String> = vec![
        m3d_scene::fixtures::CILINDRO.to_string(),
        m3d_scene::fixtures::CUBO.to_string(),
        m3d_scene::fixtures::TRONCO_DE_CONE.to_string(),
    ];
    let mut estado: u64 = std::env::var("SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0x9E3779B97F4A7C15);
    let mut rnd = move || {
        estado ^= estado << 13;
        estado ^= estado >> 7;
        estado ^= estado << 17;
        estado
    };
    let (mut panicos, mut lentos, mut ok, mut err) = (0, 0, 0, 0);
    let mut primeiro: Option<(u64, String)> = None;
    std::panic::set_hook(Box::new(|_| {}));
    for k in 0..iter {
        let src = &base[(rnd() % base.len() as u64) as usize];
        // tokens e separadores originais, para preservar as quebras de linha
        let mut toks: Vec<String> = vec![];
        let mut seps: Vec<String> = vec![];
        {
            let (mut tok, mut sep) = (String::new(), String::new());
            for c in src.chars() {
                if c.is_whitespace() {
                    if !tok.is_empty() {
                        toks.push(std::mem::take(&mut tok));
                        seps.push(String::new());
                    }
                    if let Some(l) = seps.last_mut() {
                        l.push(c);
                    }
                } else {
                    tok.push(c);
                }
            }
            let _ = &mut sep;
            if !tok.is_empty() {
                toks.push(tok);
                seps.push(String::new());
            }
        }
        let muts = 1 + rnd() % 4;
        for _ in 0..muts {
            let i = (rnd() % toks.len() as u64) as usize;
            match rnd() % 7 {
                0 => toks[i] = "-1".into(),
                1 => toks[i] = "0".into(),
                2 => toks[i] = "99999999".into(),
                3 => toks[i] = "nan".into(),
                4 => toks[i] = "1e308".into(),
                5 => {
                    let j = (rnd() % toks.len() as u64) as usize;
                    toks.swap(i, j)
                }
                _ => {
                    toks.truncate(i.max(3));
                    seps.truncate(i.max(3));
                }
            }
        }
        let texto: String = toks
            .iter()
            .zip(seps.iter().chain(std::iter::repeat(&" ".to_string())))
            .map(|(t, s)| format!("{t}{}", if s.is_empty() { " " } else { s }))
            .collect();
        if let Ok(d) = std::env::var("ULTIMA") {
            let _ = std::fs::write(d, &texto);
        }
        let t = std::time::Instant::now();
        let r = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(b) = crate::fcstd::brep::parse(&texto) {
                let _ = crate::fcstd::tessellate::tessellate(&b, &Default::default());
                true
            } else {
                false
            }
        }));
        let dt = t.elapsed();
        match r {
            Err(e) => {
                panicos += 1;
                if primeiro.is_none() {
                    let msg = e
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_default();
                    primeiro = Some((k, msg));
                }
            }
            Ok(true) => ok += 1,
            Ok(false) => err += 1,
        }
        if dt.as_secs_f32() > 3.0 {
            lentos += 1;
        }
    }
    let _ = std::panic::take_hook();
    println!(
        "fuzz BREP: {iter} entradas -> {ok} aceitas, {err} recusadas, {panicos} PÂNICOS, {lentos} lentas (>3 s). primeiro pânico: {primeiro:?}"
    );
}

/// Localização composta com potência gigante: laço de bilhões de multiplicações.
#[test]
fn poc_brep_localizacao_potencia_gigante() {
    let pot: u64 = std::env::var("N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4_000_000_000_000);
    let id = "1\n1 0 0 0 0 1 0 0 0 0 1 0\n";
    let txt = format!("CASCADE Topology V1\nLocations 2\n{id}2 1 {pot} 0\nCurve2ds 0\nCurves 0\n");
    let t = std::time::Instant::now();
    let r = crate::fcstd::brep::parse(&txt);
    assert!(r.is_err(), "o BREP forjado deveria ser recusado");
    assert!(t.elapsed().as_secs() < 2, "recusa deve ser imediata");
}

/// Reexecuta uma entrada gravada pelo fuzzer (variável ENTRADA).
#[test]
#[ignore]
fn reproduz_entrada() {
    let t = std::fs::read_to_string(std::env::var("ENTRADA").unwrap()).unwrap();
    let b = crate::fcstd::brep::parse(&t);
    println!("parse: {:?}", b.as_ref().err());
    if let Ok(b) = b {
        let r = crate::fcstd::tessellate::tessellate(&b, &Default::default());
        println!("tess: {:?}", r.as_ref().err());
    }
}

/// O SVG de um pacote não pode puxar imagens do disco do usuário.
#[test]
fn svg_nao_carrega_imagem_de_caminho_local() {
    let mut px = resvg::tiny_skia::Pixmap::new(8, 8).unwrap();
    px.fill(resvg::tiny_skia::Color::from_rgba8(255, 0, 0, 255));
    let png = std::env::temp_dir().join("seguranca_vermelho.png");
    px.save_png(&png).unwrap();
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='10' height='10'><image xlink:href='{}' width='10' height='10'/></svg>",
        png.display()
    );
    let rgba = crate::fritzing::render_svg(&svg, 32, 32, [255, 255, 255, 255]).unwrap();
    let centro = &rgba[(16 * 32 + 16) * 4..(16 * 32 + 16) * 4 + 3];
    let _ = std::fs::remove_file(png);
    assert_eq!(centro, [255, 255, 255], "a imagem local foi carregada");
}

/// Cadeia de suprimentos: o Manifold que o build baixou (por tag) precisa ser
/// exatamente o commit fixado em `manifold.pin`. Se a tag upstream for movida,
/// este teste falha. Fica de fora (com aviso) quando o build usou bibliotecas
/// pré-compiladas, que `scripts/build-prebuilt.sh` já confere por checksum.
#[test]
fn manifold_baixado_e_o_commit_fixado() {
    let pin =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/manifold.pin")).unwrap();
    let pin = pin.split_whitespace().next().unwrap().to_string();
    assert_eq!(
        pin.len(),
        40,
        "manifold.pin deve começar com o SHA completo"
    );
    // sobe pelos ancestrais do executável até achar `build/manifold-csg-sys/*/out/manifold-src`
    let exe = std::env::current_exe().unwrap();
    let mut achados = vec![];
    for anc in exe.ancestors() {
        let raiz = anc.join("build/manifold-csg-sys");
        if let Ok(rd) = std::fs::read_dir(&raiz) {
            for e in rd.flatten() {
                let src = e.path().join("out/manifold-src");
                if src.is_dir() {
                    achados.push(src);
                }
            }
            break;
        }
    }
    if achados.is_empty() {
        eprintln!("manifold-src não encontrado (build pré-compilado?): verificação pulada");
        return;
    }
    for src in achados {
        let out = std::process::Command::new("git")
            .args(["-C", &src.to_string_lossy(), "rev-parse", "HEAD"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("git é necessário para conferir o pin do Manifold");
        let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
        assert_eq!(
            sha, pin,
            "o Manifold baixado ({sha}) difere do fixado em manifold.pin; a tag upstream mudou?"
        );
    }
}

// ---------------------------------------------------------------------------
// Fuzz de STL, OBJ e JSON de projeto (E1 do roteiro)
// ---------------------------------------------------------------------------

/// Gerador xorshift com semente (SEED) para repetir uma rodada.
fn gerador(semente: u64) -> impl FnMut() -> u64 {
    let mut s = semente | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    }
}

/// Amostras válidas que os mutadores deformam.
fn amostras_de_entrada() -> (Vec<u8>, String, String, String) {
    let mut a = crate::app::App::sem_janela();
    for (v, x0, y0, x1, y1) in [
        (crate::sketch::ViewKind::Front, 0.0, 0.0, 30.0, 12.0),
        (crate::sketch::ViewKind::Top, 0.0, -20.0, 30.0, 0.0),
    ] {
        a.add_shape(
            v,
            crate::sketch::Shape::new(
                crate::sketch::Geometry::Rect {
                    min: glam::Vec2::new(x0, y0),
                    max: glam::Vec2::new(x1, y1),
                    corner: crate::sketch::Corner::default(),
                },
                crate::sketch::Op::Add,
            ),
        );
    }
    let s = crate::solid::build_defined(&a.sk, Default::default()).expect("sólido de teste");
    let stl_bin = s.to_stl();
    let mut obj = String::new();
    for v in &s.verts {
        obj += &format!("v {} {} {}\n", v.x, v.y, v.z);
    }
    for t in &s.tris {
        obj += &format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1);
    }
    let mut stl_txt = String::from("solid x\n");
    for t in &s.tris {
        stl_txt += "facet normal 0 0 1\nouter loop\n";
        for i in t {
            let v = s.verts[*i as usize];
            stl_txt += &format!("vertex {} {} {}\n", v.x, v.y, v.z);
        }
        stl_txt += "endloop\nendfacet\n";
    }
    stl_txt += "endsolid x\n";
    let json = crate::app::serializar(&a.project()).unwrap();
    (stl_bin, obj, stl_txt, json)
}

/// Deforma bytes: troca, apaga, repete trechos, corta e injeta números hostis.
fn mutar(base: &[u8], rnd: &mut impl FnMut() -> u64) -> Vec<u8> {
    const HOSTIS: [&str; 10] = [
        "nan",
        "inf",
        "-inf",
        "1e39",
        "-1e39",
        "4294967295",
        "-1",
        "0",
        "99999999999999999999",
        "1e-45",
    ];
    let mut d = base.to_vec();
    for _ in 0..(1 + rnd() % 6) {
        if d.is_empty() {
            break;
        }
        let i = (rnd() % d.len() as u64) as usize;
        match rnd() % 6 {
            0 => d[i] = rnd() as u8,
            1 => {
                let n = ((rnd() % 16) as usize).min(d.len() - i);
                d.drain(i..i + n);
            }
            2 => d.truncate(i),
            3 => {
                let n = ((rnd() % 64) as usize).min(d.len() - i);
                let trecho = d[i..i + n].to_vec();
                for _ in 0..(1 + rnd() % 8) {
                    d.splice(i..i, trecho.clone());
                }
            }
            4 => {
                let h = HOSTIS[(rnd() % HOSTIS.len() as u64) as usize];
                d.splice(i..i, h.bytes());
            }
            _ => d[i] ^= 1 << (rnd() % 8),
        }
    }
    d
}

/// Roda `f` numa thread: pânico ou mais de `limite` segundos é falha.
fn sem_panico_e_rapido(
    rotulo: String,
    limite: std::time::Duration,
    f: impl FnOnce() + Send + std::panic::UnwindSafe + 'static,
) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || {
            let r = std::panic::catch_unwind(f);
            let _ = tx.send(r.is_ok());
        })
        .unwrap();
    match rx.recv_timeout(limite) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!("{rotulo}: pânico")),
        Err(_) => Err(format!("{rotulo}: passou de {limite:?}")),
    }
}

fn rodada_fuzz(iter: u64, semente: u64) -> Vec<String> {
    let (stl_bin, obj, stl_txt, json) = amostras_de_entrada();
    let mut rnd = gerador(semente);
    let dir = std::env::temp_dir().join(format!("m3d-fuzz-{}-{semente}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut falhas = vec![];
    for k in 0..iter {
        let (alvo, base): (u64, &[u8]) = match rnd() % 4 {
            0 => (0, &stl_bin),
            1 => (1, obj.as_bytes()),
            2 => (2, stl_txt.as_bytes()),
            _ => (3, json.as_bytes()),
        };
        let entrada = mutar(base, &mut rnd);
        let arq = dir.join(format!(
            "f{k}.{}",
            ["stl", "obj", "stl", "json"][alvo as usize]
        ));
        std::fs::write(&arq, &entrada).unwrap();
        let caminho = arq.to_string_lossy().to_string();
        let r = sem_panico_e_rapido(
            format!("alvo {alvo}, caso {k} (SEED={semente}), arquivo {caminho}"),
            std::time::Duration::from_secs(10),
            move || {
                if alvo == 3 {
                    let t = String::from_utf8_lossy(&std::fs::read(&caminho).unwrap()).to_string();
                    if let Ok((p, _)) = crate::app::ler_projeto(&t) {
                        let mut a = crate::app::App::sem_janela();
                        a.restore_project(p);
                        let _ = crate::solid::build_defined(&a.sk, Default::default());
                    }
                } else if let Ok(mut m) = crate::objects::load_model(&caminho) {
                    crate::objects::recenter(&mut m);
                    let o = crate::objects::Object3D::new(1, "f", &caminho, m);
                    let _ = o.to_solid().map(|s| s.volume());
                }
            },
        );
        match r {
            Ok(()) => {
                let _ = std::fs::remove_file(&arq);
            }
            Err(e) => falhas.push(e),
        }
    }
    if falhas.is_empty() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    falhas
}

/// Versão curta, roda sempre: 150 entradas deformadas.
#[test]
fn fuzz_curto_de_stl_obj_e_json() {
    let f = rodada_fuzz(150, 0x51ED_2026);
    assert!(f.is_empty(), "{f:#?}");
}

/// Versão longa (CI noturno): `ITER=20000 SEED=1 cargo test --release fuzz_longo -- --ignored`.
#[test]
#[ignore]
fn fuzz_longo_de_stl_obj_e_json() {
    let iter = std::env::var("ITER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5_000);
    let seed = std::env::var("SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0xA11CE);
    let f = rodada_fuzz(iter, seed);
    println!("fuzz STL/OBJ/JSON: {iter} entradas, {} falhas", f.len());
    assert!(f.is_empty(), "{f:#?}");
}

/// Projeto com coordenada absurda: antes derrubava o programa com
/// "Rust cannot catch foreign exceptions" (exceção C++ do Manifold/Clipper).
#[test]
fn projeto_com_coordenada_absurda_nao_derruba() {
    let (_, _, _, json) = amostras_de_entrada();
    for hostil in [
        "12.01e39",
        "-2099999999999999999999.0",
        "999999999999999999990.0",
        "1e30",
    ] {
        // troca a primeira coordenada do retângulo
        let alterado = json.replacen(
            "\"min\": [\n                0.0,",
            &format!("\"min\": [\n                {hostil},"),
            1,
        );
        assert_ne!(alterado, json, "o JSON de teste mudou de formato");
        let Ok((p, _)) = crate::app::ler_projeto(&alterado) else {
            continue; // recusado já na leitura: também vale
        };
        let mut a = crate::app::App::sem_janela();
        a.restore_project(p);
        let _ = crate::solid::build_defined(&a.sk, Default::default());
        assert!(a.sk.views.iter().flatten().all(|s| s.is_sane()), "{hostil}");
    }
}

/// Folga e escala absurdas vindas do perfil também não podem abortar.
#[test]
fn folga_e_escala_absurdas_nao_derrubam() {
    let (_, _, _, json) = amostras_de_entrada();
    let (p, _) = crate::app::ler_projeto(&json).unwrap();
    let mut a = crate::app::App::sem_janela();
    a.restore_project(p);
    a.add_shape(
        crate::sketch::ViewKind::Top,
        crate::sketch::Shape::new(
            crate::sketch::Geometry::Circle {
                center: glam::Vec2::new(10.0, -10.0),
                radius: 3.0,
            },
            crate::sketch::Op::Cut,
        ),
    );
    for (clearance, scale) in [
        (1e30f32, 1.0f32),
        (1.0, 1e30),
        (f32::NAN, 1.0),
        (-5.0, 0.0),
        (1e9, 1e-9),
    ] {
        let opts = crate::solid::BuildOpts {
            clearance,
            scale,
            flip: false,
        };
        let _ = crate::solid::build_defined(&a.sk, opts);
    }
}
