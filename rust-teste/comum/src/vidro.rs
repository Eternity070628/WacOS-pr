//! comum/vidro.h: a borda do Liquid Glass desenhada em D2D (borda escurecida + brilho especular nos cantos). O Shell
//! (shell/src/vidro.rs) e o menu de contexto usam a mesma.
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

use crate::*;

/// GitHub #3: força do contorno do Liquid Glass (vidro_contorno, 0 a 200 %; 100 = o desenho original), em bits de f32.
/// u32::MAX = ainda não lido: o primeiro uso lê o ajustes.txt; o Shell atualiza a cada ShellAjustesMudaram
/// (backdrop::reload) e o Ajustes quando o controle muda.
static CONTORNO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
fn contorno_de(v: &str) -> f32 {
    v.trim().trim_end_matches('%').parse::<f32>().unwrap_or(100.0).clamp(0.0, 200.0) / 100.0
}
/// o fator do contorno (0..2) que todo desenho do aro do Liquid Glass multiplica
pub fn contorno() -> f32 {
    let v = CONTORNO.load(std::sync::atomic::Ordering::Relaxed);
    if v != u32::MAX {
        return f32::from_bits(v);
    }
    let f = contorno_de(&crate::ajustes::setting("vidro_contorno", "100"));
    CONTORNO.store(f.to_bits(), std::sync::atomic::Ordering::Relaxed);
    f
}
/// novo valor de vidro_contorno ("0".."200")
pub fn set_contorno(v: &str) {
    CONTORNO.store(contorno_de(v).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

thread_local! {
    static CACHE: std::cell::RefCell<Option<BordaCache>> = const { std::cell::RefCell::new(None) };
}

struct BordaCache {
    rt: ID2D1RenderTarget,
    _stops: ID2D1GradientStopCollection,
    lit: ID2D1LinearGradientBrush,
    back: ID2D1LinearGradientBrush,
    solid: ID2D1SolidColorBrush,
}

/// Solte o cache de pincéis quando o alvo D2D for descartado.
pub fn descartar_alvo(rt: &ID2D1RenderTarget) {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().is_some_and(|x| x.rt == *rt) {
            *c = None;
        }
    });
}

/// clara: o vidro "clear" (Central, cartões, botões): sem a borda escura, fio branco em volta; senão o "regular".
/// spec: força do brilho dos cantos; lx, ly: a luz seguindo o ponteiro (0..1; < 0 = canto de cima à esquerda)
pub unsafe fn borda(rt: &ID2D1RenderTarget, r: RectF, rad: f32, px: f32, dark: bool, k: f32, clara: bool, spec: f32, lx: f32, ly: f32) {
    let k = k * contorno(); // vidro_contorno (GitHub #3)
    if r.right - r.left < 4.0 || r.bottom - r.top < 4.0 || k <= 0.001 {
        return;
    }
    let rrect = |inn: f32| rr(rf(r.left + inn, r.top + inn, r.right - inn, r.bottom - inn), (rad - inn).max(0.0), (rad - inn).max(0.0));
    // Issue #304 + reutilização por alvo: a coleção de paradas e os pincéis da borda
    // ficam em cache por ID2D1RenderTarget (por thread), evitando 3–4 alocações COM por cartão.
    let brushes = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().map(|x| x.rt != *rt).unwrap_or(true) {
            let st = [
                D2D1_GRADIENT_STOP { position: 0.0, color: col(1.0, 1.0, 1.0, 1.0) },
                D2D1_GRADIENT_STOP { position: 0.45, color: col(1.0, 1.0, 1.0, 0.28) },
                D2D1_GRADIENT_STOP { position: 1.0, color: col(1.0, 1.0, 1.0, 0.0) },
            ];
            let built = (|| -> windows::core::Result<BordaCache> {
                let stops = rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(0.0, 0.0), endPoint: pt(1.0, 1.0) };
                let lit = rt.CreateLinearGradientBrush(&lp, None, &stops)?;
                let back = rt.CreateLinearGradientBrush(&lp, None, &stops)?;
                let solid = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 1.0), None)?;
                Ok(BordaCache { rt: rt.clone(), _stops: stops, lit, back, solid })
            })();
            *c = built.ok();
        }
        c.as_ref().map(|x| (x.lit.clone(), x.back.clone(), x.solid.clone()))
    });
    let Some((lit_b, back_b, solid_b)) = brushes else { return };
    if !clara {
        solid_b.SetColor(&col(0.0, 0.0, 0.0, (if dark { 0.30 } else { 0.10 }) * k));
        rt.DrawRoundedRectangle(&rrect(0.5 * px), &solid_b, px, None); // borda escurecida
    }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let span = w.min(h) * 0.5 + w.max(h) * 0.18; // até onde o brilho de cada canto chega
    let gain = (if dark { 0.75 } else { 0.95 }) * k;
    let d = span / std::f32::consts::SQRT_2;
    // de onde a luz vem: o canto de cima à esquerda, ou o lado do ponteiro (a de preenchimento fica no oposto)
    let (kx, ky, ux, uy);
    if lx >= 0.0 && ly >= 0.0 {
        let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let (vx, vy) = ((lx - 0.5) * w, (ly - 0.5) * h);
        let len = (vx * vx + vy * vy).sqrt();
        if len > 0.5 {
            ux = -vx / len;
            uy = -vy / len;
        } else {
            ux = 0.70711;
            uy = 0.70711;
        }
        kx = cx - ux * (w / 2.0);
        ky = cy - uy * (h / 2.0);
    } else {
        ux = 0.70711;
        uy = 0.70711;
        kx = r.left;
        ky = r.top;
    }
    let has_spec = spec > 0.001;
    let (la, ba) = (0.42 * gain * spec, 0.20 * gain * spec);
    if has_spec {
        lit_b.SetStartPoint(pt(kx, ky));
        lit_b.SetEndPoint(pt(kx + ux * d, ky + uy * d));
        let (bx, by) = (2.0 * ((r.left + r.right) / 2.0) - kx, 2.0 * ((r.top + r.bottom) / 2.0) - ky);
        back_b.SetStartPoint(pt(bx, by));
        back_b.SetEndPoint(pt(bx - ux * d, by - uy * d));
        // dois aros de 1 px: o fio nítido e um resto bem fraco do brilho
        for i in 0..2 {
            let inn = (1.0 + i as f32) * px;
            let a = if i == 0 { 0.85 } else { 0.10 };
            let rr_ = rrect(inn);
            lit_b.SetOpacity((a * la).min(1.0));
            rt.DrawRoundedRectangle(&rr_, &lit_b, px, None);
            back_b.SetOpacity((a * ba).min(1.0));
            rt.DrawRoundedRectangle(&rr_, &back_b, px, None);
        }
    }
    // fio bem fraco em volta toda (o vidro nunca fica sem borda nos lados)
    let a = (if clara {
        if dark {
            0.24
        } else {
            0.42
        }
    } else if dark {
        0.16
    } else {
        0.22
    }) * k;
    solid_b.SetColor(&col(1.0, 1.0, 1.0, a));
    rt.DrawRoundedRectangle(&rrect(px), &solid_b, px, None);
}
