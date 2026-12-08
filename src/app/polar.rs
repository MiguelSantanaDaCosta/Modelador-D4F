//! Rastreamento polar da polilinha: mostra o ângulo e "puxa" o próximo ponto
//! para 90° em relação ao segmento anterior (ou para os eixos), como o
//! rastreamento do AutoCAD. Shift aumenta a atração (modo ortogonal).

use glam::Vec2;

/// Tolerância normal e a do Shift (ortogonal), em graus.
pub(crate) const TOL: f32 = 6.0;
pub(crate) const TOL_ORTO: f32 = 45.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Trava {
    /// 0°, 90°, 180° ou 270° na vista.
    Eixo,
    /// 90° em relação ao segmento anterior.
    Perpendicular,
    /// Na continuação do segmento anterior (180° interno).
    Alinhado,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Polar {
    pub(crate) p: Vec2,
    pub(crate) trava: Option<Trava>,
    /// Direção (unitária) da trava, quando há.
    pub(crate) dir: Vec2,
}

/// Ângulo interno (0–180°) no vértice `ultimo`, entre o segmento anterior e o novo.
pub(crate) fn angulo_interno(anterior: Vec2, ultimo: Vec2, p: Vec2) -> f32 {
    let (a, b) = (anterior - ultimo, p - ultimo);
    if a.length_squared() < 1e-12 || b.length_squared() < 1e-12 {
        return 0.0;
    }
    a.normalize()
        .dot(b.normalize())
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Ajusta `p` (próximo ponto) às direções notáveis perto dele. `passo` arredonda
/// o comprimento (0 = não arredonda).
pub(crate) fn ajustar(
    anterior: Option<Vec2>,
    ultimo: Vec2,
    p: Vec2,
    tol_graus: f32,
    passo: f32,
) -> Polar {
    let livre = Polar {
        p,
        trava: None,
        dir: Vec2::ZERO,
    };
    let v = p - ultimo;
    if v.length_squared() < 1e-6 {
        return livre;
    }
    let u = v.normalize();
    let mut cand: Vec<(Vec2, Trava)> = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y]
        .into_iter()
        .map(|d| (d, Trava::Eixo))
        .collect();
    if let Some(a) = anterior
        && let Some(d) = (ultimo - a).try_normalize()
    {
        cand.push((d, Trava::Alinhado));
        cand.push((d.perp(), Trava::Perpendicular));
        cand.push((-d.perp(), Trava::Perpendicular));
    }
    // menor desvio; em empate (eixo que também é perpendicular) vence a perpendicular
    let mut melhor: Option<(f32, Vec2, Trava)> = None;
    for (d, t) in cand {
        let desvio = u.dot(d).clamp(-1.0, 1.0).acos().to_degrees();
        let vale = melhor.is_none_or(|m| {
            desvio < m.0 - 1e-3 || ((desvio - m.0).abs() <= 1e-3 && t == Trava::Perpendicular)
        });
        if desvio <= tol_graus && vale {
            melhor = Some((desvio, d, t));
        }
    }
    let Some((_, d, t)) = melhor else {
        return livre;
    };
    let mut len = v.dot(d);
    if passo > 0.0 {
        len = (len / passo).round().max(1.0) * passo;
    }
    Polar {
        p: ultimo + d * len,
        trava: Some(t),
        dir: d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angulo_interno_em_l() {
        let a = angulo_interno(Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 8.0));
        assert!((a - 90.0).abs() < 1e-3);
        let reto = angulo_interno(Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(20.0, 0.0));
        assert!((reto - 180.0).abs() < 1e-3);
    }

    #[test]
    fn puxa_para_90_graus_do_segmento_anterior() {
        // segmento inclinado a 30°; o ponto novo está ~3° fora da perpendicular
        let a = Vec2::ZERO;
        let ult = Vec2::from_angle(30f32.to_radians()) * 10.0;
        let alvo = ult + Vec2::from_angle(123f32.to_radians()) * 8.0;
        let r = ajustar(Some(a), ult, alvo, TOL, 0.0);
        assert_eq!(r.trava, Some(Trava::Perpendicular));
        assert!((angulo_interno(a, ult, r.p) - 90.0).abs() < 1e-3);
        assert!(
            (r.p.distance(ult) - 8.0).abs() < 0.1,
            "mantém o comprimento"
        );
    }

    #[test]
    fn eixo_longe_da_tolerancia_nao_puxa_e_shift_puxa() {
        let ult = Vec2::new(5.0, 5.0);
        let p = ult + Vec2::from_angle(20f32.to_radians()) * 10.0;
        assert_eq!(ajustar(None, ult, p, TOL, 0.0).trava, None);
        let r = ajustar(None, ult, p, TOL_ORTO, 0.0);
        assert_eq!(r.trava, Some(Trava::Eixo));
        assert!((r.p.y - 5.0).abs() < 1e-4, "ficou na horizontal");
    }

    #[test]
    fn arredonda_o_comprimento_pelo_passo_e_perpendicular_vence_eixo() {
        let ult = Vec2::new(10.0, 0.0);
        let r = ajustar(Some(Vec2::ZERO), ult, Vec2::new(10.2, 7.6), TOL, 1.0);
        assert_eq!(r.trava, Some(Trava::Perpendicular));
        assert_eq!(r.p, Vec2::new(10.0, 8.0));
        assert_eq!(
            ajustar(None, ult, ult, TOL, 1.0).trava,
            None,
            "ponto parado"
        );
    }
}
