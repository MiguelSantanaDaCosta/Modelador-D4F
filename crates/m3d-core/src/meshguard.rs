//! Portão único entre malhas de terceiros e o Manifold (C++, sem segurança de
//! memória). Tudo que vira `Manifold` passa por aqui: índices fora da faixa,
//! coordenadas não finitas ou absurdas e tamanhos descabidos são recusados em
//! Rust seguro, antes de a malha chegar ao código nativo.

use glam::Vec3;
use manifold3d::Manifold;

/// Maior coordenada aceita (mm): 1000 km.
pub const COORD_MAX: f32 = 1e9;
/// Limites de tamanho (uma montagem real tem ~10^5 triângulos).
pub const MAX_VERTS: usize = 20_000_000;
pub const MAX_TRIS: usize = 40_000_000;

/// Confere a malha sem criar nada nativo.
pub fn validar(verts: &[Vec3], tris: &[[u32; 3]]) -> Result<(), String> {
    if verts.len() > MAX_VERTS || tris.len() > MAX_TRIS {
        return Err(format!(
            "malha grande demais ({} vértices, {} triângulos)",
            verts.len(),
            tris.len()
        ));
    }
    if tris.is_empty() {
        return Err("malha sem triângulos".into());
    }
    if let Some(v) = verts
        .iter()
        .find(|v| !v.is_finite() || v.abs().max_element() > COORD_MAX)
    {
        return Err(format!("vértice inválido na malha: {v:?}"));
    }
    let n = verts.len() as u64;
    if tris.iter().flatten().any(|&i| u64::from(i) >= n) {
        return Err("triângulo aponta para um vértice que não existe".into());
    }
    Ok(())
}

/// Cria o `Manifold` depois de validar. Devolve erro de texto, nunca pânico.
pub fn para_manifold(verts: &[Vec3], tris: &[[u32; 3]]) -> Result<Manifold, String> {
    validar(verts, tris)?;
    let v: Vec<f32> = verts.iter().flat_map(|v| v.to_array()).collect();
    let i: Vec<u32> = tris.iter().flatten().copied().collect();
    Manifold::from_mesh_f32(&v, 3, &i).map_err(|e| format!("malha recusada: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tetraedro() -> (Vec<Vec3>, Vec<[u32; 3]>) {
        (
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
                Vec3::new(0.0, 10.0, 0.0),
                Vec3::new(0.0, 0.0, 10.0),
            ],
            vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        )
    }

    #[test]
    fn aceita_malha_valida() {
        let (v, t) = tetraedro();
        assert!(para_manifold(&v, &t).unwrap().volume() > 100.0);
    }

    #[test]
    fn recusa_indice_fora_da_faixa_sem_tocar_o_codigo_nativo() {
        let (v, mut t) = tetraedro();
        t[0][1] = 4;
        assert!(validar(&v, &t).unwrap_err().contains("não existe"));
        t[0][1] = u32::MAX;
        assert!(para_manifold(&v, &t).is_err());
    }

    #[test]
    fn recusa_coordenadas_ruins_e_malha_vazia() {
        let (mut v, t) = tetraedro();
        v[1].x = f32::NAN;
        assert!(para_manifold(&v, &t).is_err());
        v[1].x = f32::INFINITY;
        assert!(para_manifold(&v, &t).is_err());
        v[1].x = 2e9;
        assert!(para_manifold(&v, &t).is_err());
        let (v, _) = tetraedro();
        assert!(para_manifold(&v, &[]).is_err());
    }
}

/// Fuzzer da fronteira com o Manifold: malhas hostis que **passam** pelo portão
/// (índices válidos, coordenadas finitas) vão para as operações que o app usa.
/// Nenhuma pode derrubar o processo. Rode: `cargo test -p m3d-core --release
/// -- --ignored --nocapture fuzz_manifold` (variáveis ITER e SEED).
#[cfg(test)]
mod fuzz {
    use super::*;
    use manifold3d::Manifold;

    fn env(n: &str, d: u64) -> u64 {
        std::env::var(n)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    }

    /// Esfera UV fechada com `n` faixas.
    fn esfera(n: usize) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let mut v = vec![Vec3::new(0.0, 10.0, 0.0)];
        for i in 1..n {
            let phi = std::f32::consts::PI * i as f32 / n as f32;
            for j in 0..(2 * n) {
                let th = std::f32::consts::PI * j as f32 / n as f32;
                v.push(Vec3::new(
                    10.0 * phi.sin() * th.cos(),
                    10.0 * phi.cos(),
                    10.0 * phi.sin() * th.sin(),
                ));
            }
        }
        v.push(Vec3::new(0.0, -10.0, 0.0));
        let w = 2 * n;
        let ring = |i: usize, j: usize| (1 + (i - 1) * w + j % w) as u32;
        let mut t = vec![];
        for j in 0..w {
            t.push([0, ring(1, j + 1), ring(1, j)]);
            t.push([(v.len() - 1) as u32, ring(n - 1, j), ring(n - 1, j + 1)]);
        }
        for i in 1..n - 1 {
            for j in 0..w {
                t.push([ring(i, j), ring(i, j + 1), ring(i + 1, j)]);
                t.push([ring(i, j + 1), ring(i + 1, j + 1), ring(i + 1, j)]);
            }
        }
        (v, t)
    }

    #[test]
    #[ignore]
    fn fuzz_manifold_malhas_hostis() {
        let iter = env("ITER", 3000);
        let mut st = env("SEED", 0x9E3779B97F4A7C15);
        let mut rnd = move || {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            st
        };
        let (mut aceitas, mut recusadas) = (0u32, 0u32);
        let (verts0, tris0) = esfera(6);
        assert!(
            para_manifold(&verts0, &tris0).unwrap().volume() > 1000.0,
            "esfera base inválida"
        );
        let cubo = Manifold::cube(20.0, 20.0, 20.0, true);
        for k in 0..iter {
            // parte de um sólido fechado válido e o corrompe de formas sutis
            let (mut verts, mut tris) = esfera(3 + (rnd() % 8) as usize);
            let escala = [1e-30f32, 1e-6, 1.0, 10.0, 1e3, 1e8, 9e8][(rnd() % 7) as usize];
            let nv = verts.len();
            for _ in 0..(rnd() % 6) {
                let v = (rnd() % nv as u64) as usize;
                if tris.is_empty() {
                    break;
                }
                let t = (rnd() % tris.len() as u64) as usize;
                match rnd() % 7 {
                    0 => verts[v] *= escala,
                    1 => verts[v] = Vec3::splat(((rnd() % 5) as f32 - 2.0) * escala),
                    2 => tris[t].swap(0, 2),
                    3 => tris[t][(rnd() % 3) as usize] = (rnd() % nv as u64) as u32,
                    4 => {
                        let u = (rnd() % nv as u64) as usize;
                        verts[v] = verts[u]; // vértices duplicados
                    }
                    5 => tris.push(tris[t]), // triângulo repetido
                    _ => {
                        tris.remove(t); // buraco
                    }
                }
            }
            eprintln!("caso {k}: nv={nv} nt={} escala={escala}", tris.len());
            match para_manifold(&verts, &tris) {
                Ok(m) => {
                    aceitas += 1;
                    let _ = m.volume();
                    let _ = m.difference(&cubo).volume();
                    let _ = m.intersection(&cubo).num_tri();
                    let _ = m.union(&cubo).to_mesh_f32();
                    let _ = m.project();
                    let _ = m.rotate(90.0, 0.0, 0.0).project();
                    let _ = m.translate(1e3, 0.0, 0.0).surface_area();
                    let _ = m.simplify(0.01).num_tri();
                }
                Err(_) => recusadas += 1,
            }
        }
        println!(
            "fuzz Manifold: {iter} malhas -> {aceitas} aceitas, {recusadas} recusadas, 0 abortos"
        );
    }

    /// Demonstra por que o portão existe: sem ele, um índice fora da faixa vai
    /// direto para o C++. Só roda quando pedido (pode abortar ou corromper memória).
    #[test]
    #[ignore]
    fn sem_portao_indice_fora_da_faixa() {
        let v = [0.0f32, 0., 0., 10., 0., 0., 0., 10., 0., 0., 0., 10.];
        let t = [0u32, 1, 2, 0, 2, 7_000_000, 0, 3, 1, 1, 3, 2];
        let r = Manifold::from_mesh_f32(&v, 3, &t);
        println!(
            "sem portão: {:?}",
            r.as_ref()
                .map(|m| m.num_tri())
                .map_err(|e| format!("{e:?}"))
        );
    }
}
