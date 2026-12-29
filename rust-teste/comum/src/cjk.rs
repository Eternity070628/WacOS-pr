//! Porte de src\comum\fonte_cjk.h: a reserva de fontes para coreano, japonês e chinês em todo formato de texto.

use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::DirectWrite::*;

use crate::{idioma, pc, wz};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

thread_local! {
    static FALLBACK: RefCell<Option<(IDWriteFactory, usize, Option<IDWriteFontFallback>)>> = const { RefCell::new(None) };
    static METRICAS: RefCell<VecDeque<Metricas>> = const { RefCell::new(VecDeque::new()) };
    static ICONES: RefCell<Option<Icones>> = const { RefCell::new(None) };
    static PARAGRAFOS: RefCell<VecDeque<IDWriteTextFormat>> = const { RefCell::new(VecDeque::new()) };
}

fn han_ranges() -> [(u32, u32); 12] {
    [
        (0x2E80, 0x2FDF), (0x3000, 0x303F), (0x3400, 0x4DBF), (0x4E00, 0x9FFF),
        (0xF900, 0xFAFF), (0xFE10, 0xFE1F), (0xFE30, 0xFE4F), (0xFF00, 0xFF65),
        (0xFFE0, 0xFFEF), (0x20000, 0x2EE5F), (0x2F800, 0x2FA1F), (0x30000, 0x3347F),
    ]
}

#[test]
fn cjk_fallback_covers_rare_names_and_leaves_latin_alone() {
    let mapped = |c: char| han_ranges().iter().any(|&(a, b)| (a..=b).contains(&(c as u32)));
    assert!("汉字，𠮷𰻞︙".chars().all(mapped));
    assert!("AZ9あ한🙂".chars().all(|c| !mapped(c)));
}

unsafe fn criar(f: &IDWriteFactory, lang: usize) -> Option<IDWriteFontFallback> {
    let f2: IDWriteFactory2 = f.cast().ok()?;
    let b = f2.CreateFontFallbackBuilder().ok()?;
    static FONTE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let font = FONTE.get_or_init(|| crate::ajustes::ler_padrao().remove("fonte_cjk").unwrap_or_default());
    let (ko, ja, zh, zhtw) = (lang == idioma::KO, lang == idioma::JA, lang == idioma::ZH, lang == idioma::ZHTW);
    let chain = |v: &[&str], mine: bool| -> Vec<Vec<u16>> {
        let mut out: Vec<Vec<u16>> = Vec::new();
        if mine && !font.is_empty() {
            out.push(wz(font));
        }
        out.extend(v.iter().map(|s| wz(s)));
        out
    };
    let kr = chain(&["Apple SD Gothic Neo", "Pretendard", "Pretendard Variable", "Noto Sans KR", "Malgun Gothic"], ko || (!ja && !zh && !zhtw));
    let jp = chain(&["Hiragino Sans", "Hiragino Kaku Gothic ProN", "Noto Sans JP", "Yu Gothic UI", "Meiryo UI"], ja);
    let cn = chain(&["PingFang SC", "Noto Sans SC", "Microsoft YaHei UI"], zh);
    let tw = chain(&["PingFang TC", "Noto Sans TC", "Microsoft JhengHei UI"], zhtw);
    let ptrs = |v: &Vec<Vec<u16>>| -> Vec<*const u16> { v.iter().map(|x| x.as_ptr()).collect() };
    let r = |a: u32, b: u32| DWRITE_UNICODE_RANGE { first: a, last: b };
    let hangul = [r(0x1100, 0x11FF), r(0x3130, 0x318F), r(0xA960, 0xA97F), r(0xAC00, 0xD7AF), r(0xD7B0, 0xD7FF), r(0xFFA0, 0xFFDC)];
    let kana = [r(0x3040, 0x30FF), r(0x31F0, 0x31FF), r(0xFF66, 0xFF9F)];
    let han = han_ranges().map(|(a, b)| r(a, b));
    // sem idioma no mapeamento (issue #234): o DirectWrite só usa um mapeamento com idioma quando o texto tem esse mesmo
    // idioma, e os formatos de texto são criados com "pt-br"/"": as listas daqui eram ignoradas em quase todas as janelas.
    // A escolha do idioma já foi feita acima (qual lista vai para o han).
    let _ = b.AddMapping(&hangul, &ptrs(&kr), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    let _ = b.AddMapping(&kana, &ptrs(&jp), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    if ko {
        let _ = b.AddMapping(&han, &ptrs(&kr), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    } else if ja {
        let _ = b.AddMapping(&han, &ptrs(&jp), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    } else if zh {
        let _ = b.AddMapping(&han, &ptrs(&cn), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    } else if zhtw {
        let _ = b.AddMapping(&han, &ptrs(&tw), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    }
    if let Ok(sys) = f2.GetSystemFontFallback() {
        let _ = b.AddMappings(&sys);
    }
    b.CreateFontFallback().ok()
}

fn reserva_para(f: &IDWriteFactory, lang: usize) -> Option<IDWriteFontFallback> {
    FALLBACK.with(|cache| {
        if let Some((factory, l, fb)) = &*cache.borrow() {
            if factory == f && *l == lang {
                return fb.clone();
            }
        }
        let fb = unsafe { criar(f, lang) };
        cache.replace(Some((f.clone(), lang, fb.clone())));
        fb
    })
}

pub fn reserva(f: &IDWriteFactory) -> Option<IDWriteFontFallback> {
    reserva_para(f, idioma::current())
}

fn aplicar(f: &IDWriteFactory, tf: &IDWriteTextFormat, lang: usize) {
    if let Some(fb) = reserva_para(f, lang) {
        if let Ok(t1) = tf.cast::<IDWriteTextFormat1>() {
            unsafe { let _ = t1.SetFontFallback(&fb); }
        }
    }
}

pub fn apply(f: &IDWriteFactory, tf: &IDWriteTextFormat) {
    aplicar(f, tf, idioma::current());
}

struct Metricas {
    colecao: IDWriteFontCollection,
    familia: String,
    peso: DWRITE_FONT_WEIGHT,
    estilo: DWRITE_FONT_STYLE,
    valor: DWRITE_FONT_METRICS,
}

// Unidades do desenho da fonte, independentes do tamanho pedido.
unsafe fn metricas(tf: &IDWriteTextFormat, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE) -> Option<DWRITE_FONT_METRICS> {
    let col = tf.GetFontCollection().ok()?;
    if let Some(m) = METRICAS.with(|c| c.borrow().iter().find(|m| {
        m.colecao == col && m.familia == family && m.peso == weight && m.estilo == style
    }).map(|m| m.valor)) {
        return Some(m);
    }
    let (mut idx, mut existe) = (0u32, windows::Win32::Foundation::BOOL(0));
    col.FindFamilyName(pc(&wz(family)), &mut idx, &mut existe).ok()?;
    if !existe.as_bool() {
        return None;
    }
    let ff = col.GetFontFamily(idx).ok()?;
    let font = ff.GetFirstMatchingFont(weight, DWRITE_FONT_STRETCH_NORMAL, style).ok()?;
    let mut m = DWRITE_FONT_METRICS::default();
    font.GetMetrics(&mut m);
    METRICAS.with(|cache| {
        let mut c = cache.borrow_mut();
        if c.len() == 32 {
            c.pop_front();
        }
        c.push_back(Metricas { colecao: col, familia: family.into(), peso: weight, estilo: style, valor: m });
    });
    Some(m)
}

/// Issue #257: cada linha pegava a altura e a linha de base da fonte que desenha o texto (Hiragino/PingFang sobem mais
/// e têm espaço entre linhas que o SF não tem: a 13 px o japonês ficava ~2 px mais baixo que o latim ao lado). Nos
/// idiomas CJK, a altura e a linha de base de todo formato vêm da fonte do próprio formato. Nos outros, como antes.
unsafe fn uniforme(tf: &IDWriteTextFormat, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE, size: f32) {
    let Some(m) = metricas(tf, family, weight, style) else { return };
    if m.designUnitsPerEm == 0 {
        return;
    }
    let em = size / m.designUnitsPerEm as f32;
    let _ = tf.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, (m.ascent as f32 + m.descent as f32 + m.lineGap as f32) * em, m.ascent as f32 * em);
}

/// factory->CreateTextFormat(...) com a reserva CJK. Em árabe (idioma::rtl) o formato sai da direita para a esquerda:
/// a ordem das palavras, a pontuação e os números/nomes em latim no meio da frase seguem o bidi do árabe. O layout das
/// telas não é espelhado: o texto fica no mesmo lugar (alinhamento padrão "fim" = esquerda em RTL, e o alinhar() troca
/// início <-> fim), só a frase dentro dele corre da direita para a esquerda.
pub fn format(f: &IDWriteFactory, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE, size: f32, locale: &str) -> Option<IDWriteTextFormat> {
    format_dir(f, family, weight, style, size, locale, idioma::current(), true)
}
/// o mesmo, sempre da esquerda para a direita (conteúdo que o usuário digita: Terminal, editor do Notas, TextEdit)
pub fn format_ltr(f: &IDWriteFactory, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE, size: f32, locale: &str) -> Option<IDWriteTextFormat> {
    format_dir(f, family, weight, style, size, locale, idioma::current(), false)
}
fn format_dir(f: &IDWriteFactory, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE, size: f32, locale: &str, lang: usize, bidi: bool) -> Option<IDWriteTextFormat> {
    let rtl = bidi && lang == idioma::AR;
    // System 1: a ChicagoFLF vem da coleção própria (não está instalada); ela só tem o peso normal (que já é o traço
    // grosso da fonte de 1984): o negrito sintético engrossava demais. Sem o arquivo, a reserva
    let s1 = family == crate::tema::FONTE_SYSTEM1;
    let colecao = if s1 { crate::tema::colecao_system1(f) } else { None };
    let family = if s1 && colecao.is_none() { crate::tema::FONTE_SYSTEM1_RESERVA } else { family };
    let weight = if s1 && colecao.is_some() { DWRITE_FONT_WEIGHT_NORMAL } else { weight };
    let fam = wz(family);
    // árabe: o locale do formato também, para a escolha de glifos e o fallback (a SF Pro não tem árabe: Segoe UI)
    let locale = if rtl && (locale.is_empty() || locale.eq_ignore_ascii_case("pt-br")) { idioma::INFO[lang].locale } else { locale };
    let loc = wz(locale);
    unsafe {
        let tf = f.CreateTextFormat(pc(&fam), colecao.as_ref(), weight, style, DWRITE_FONT_STRETCH_NORMAL, size, pc(&loc)).ok()?;
        aplicar(f, &tf, lang);
        if matches!(lang, idioma::KO | idioma::JA | idioma::ZH | idioma::ZHTW) {
            uniforme(&tf, family, weight, style, size);
        }
        if rtl {
            let _ = tf.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
            let _ = tf.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING); // o "início" visual de antes (esquerda)
        }
        Some(tf)
    }
}

/// SetTextAlignment que respeita o formato RTL (árabe): início e fim trocam, para o texto ficar no mesmo lado da tela
/// que nos outros idiomas (o layout não é espelhado). Formatos da esquerda para a direita: igual ao SetTextAlignment.
/// Aceita IDWriteTextFormat e IDWriteTextLayout.
pub fn alinhar<T: Interface>(f: &T, a: DWRITE_TEXT_ALIGNMENT) -> windows::core::Result<()> {
    let tf: IDWriteTextFormat = f.cast()?;
    unsafe {
        let a = if tf.GetReadingDirection() == DWRITE_READING_DIRECTION_RIGHT_TO_LEFT {
            match a {
                // parágrafo (o código pediu quebra de linha): em árabe, alinhado à direita
                DWRITE_TEXT_ALIGNMENT_LEADING | DWRITE_TEXT_ALIGNMENT_TRAILING if e_paragrafo(&tf) => DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_LEADING => DWRITE_TEXT_ALIGNMENT_TRAILING,
                DWRITE_TEXT_ALIGNMENT_TRAILING => DWRITE_TEXT_ALIGNMENT_LEADING,
                o => o,
            }
        } else {
            a
        };
        tf.SetTextAlignment(a)
    }
}

// O padrão do DirectWrite já é WRAP. Só a chamada explícita distingue
// parágrafos de rótulos. Uma referência mantém a identidade COM válida:
// endereços guardados depois do Release podiam marcar um novo rótulo.
fn e_paragrafo(tf: &IDWriteTextFormat) -> bool {
    PARAGRAFOS.with(|p| p.borrow().contains(tf))
}
/// SetWordWrapping que, num formato RTL (árabe), deixa os parágrafos alinhados à direita, como um texto árabe corrido.
/// Formatos da esquerda para a direita: igual ao SetWordWrapping. Aceita IDWriteTextFormat e IDWriteTextLayout.
pub fn quebrar<T: Interface>(f: &T, w: DWRITE_WORD_WRAPPING) -> windows::core::Result<()> {
    let tf: IDWriteTextFormat = f.cast()?;
    unsafe {
        tf.SetWordWrapping(w)?;
        if tf.GetReadingDirection() == DWRITE_READING_DIRECTION_RIGHT_TO_LEFT {
            PARAGRAFOS.with(|p| {
                let mut p = p.borrow_mut();
                if let Some(i) = p.iter().position(|t| t == &tf) {
                    p.remove(i);
                }
                if w != DWRITE_WORD_WRAPPING_NO_WRAP {
                    if p.len() == 64 {
                        p.pop_front();
                    }
                    p.push_back(tf.clone());
                }
            });
            if w != DWRITE_WORD_WRAPPING_NO_WRAP && tf.GetTextAlignment() == DWRITE_TEXT_ALIGNMENT_TRAILING {
                let _ = tf.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            }
        }
        Ok(())
    }
}

struct Icones {
    factory: IDWriteFactory,
    familia: &'static str,
    glifos: HashMap<u16, bool>,
}

/// No Windows 10 pode não existir Segoe Fluent Icons.
pub fn icon_family(f: &IDWriteFactory) -> &'static str {
    ICONES.with(|cache| {
        if let Some(c) = &*cache.borrow() {
            if c.factory == *f {
                return c.familia;
            }
        }
        let familia = if tem_familia(f, "Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
        cache.replace(Some(Icones { factory: f.clone(), familia, glifos: HashMap::new() }));
        familia
    })
}
fn tem_familia(f: &IDWriteFactory, nome: &str) -> bool {
    unsafe {
        let mut c: Option<IDWriteFontCollection> = None;
        if f.GetSystemFontCollection(&mut c, false).is_err() {
            return false;
        }
        let Some(c) = c else { return false };
        let (mut i, mut ex) = (0u32, windows::Win32::Foundation::BOOL(0));
        let _ = c.FindFamilyName(pc(&wz(nome)), &mut i, &mut ex);
        ex.as_bool()
    }
}
/// o glifo existe na família de ícones desta máquina? A MDL2 Assets não tem parte dos símbolos da Fluent: sem ele o
/// item fica sem ícone em vez de mostrar um quadrado. Guarda a resposta por glifo
pub fn icon_glyph_ok(f: &IDWriteFactory, ch: u16) -> bool {
    let fam = icon_family(f);
    if let Some(r) = ICONES.with(|c| c.borrow().as_ref()?.glifos.get(&ch).copied()) {
        return r;
    }
    let r = unsafe {
        (|| -> Option<bool> {
            let mut c: Option<IDWriteFontCollection> = None;
            f.GetSystemFontCollection(&mut c, false).ok()?;
            let c = c?;
            let (mut i, mut ex) = (0u32, windows::Win32::Foundation::BOOL(0));
            c.FindFamilyName(pc(&wz(fam)), &mut i, &mut ex).ok()?;
            if !ex.as_bool() {
                return Some(false);
            }
            let font = c.GetFontFamily(i).ok()?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()?;
            Some(font.HasCharacter(ch as u32).map(|b| b.as_bool()).unwrap_or(false))
        })()
        .unwrap_or(true)
    };
    ICONES.with(|c| {
        if let Some(i) = c.borrow_mut().as_mut().filter(|i| i.factory == *f) {
            if i.glifos.len() == 512 {
                i.glifos.clear();
            }
            i.glifos.insert(ch, r);
        }
    });
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn factory() -> IDWriteFactory {
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED).unwrap() }
    }

    fn formato(dw: &IDWriteFactory, lang: usize, bidi: bool) -> IDWriteTextFormat {
        format_dir(dw, "Segoe UI", DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, 14.0, "", lang, bidi).unwrap()
    }

    #[test]
    fn fontes_seguem_fabrica_e_idioma_sem_reabrir_o_aplicativo() {
        let dw = factory();
        let cn = reserva_para(&dw, idioma::ZH).unwrap();
        assert_eq!(reserva_para(&dw, idioma::ZH).unwrap(), cn);
        let tw = reserva_para(&dw, idioma::ZHTW).unwrap();
        assert_ne!(tw, cn);
        let outra = factory();
        assert_ne!(reserva_para(&outra, idioma::ZHTW).unwrap(), tw);
        for lang in [idioma::JA, idioma::EN, idioma::KO, idioma::ZH, idioma::ZHTW, idioma::FR] {
            let tf = formato(&dw, lang, true);
            let (mut metodo, mut altura, mut base) = (DWRITE_LINE_SPACING_METHOD_DEFAULT, 0.0, 0.0);
            unsafe { tf.GetLineSpacing(&mut metodo, &mut altura, &mut base).unwrap() };
            let cjk = matches!(lang, idioma::JA | idioma::KO | idioma::ZH | idioma::ZHTW);
            assert_eq!(metodo == DWRITE_LINE_SPACING_METHOD_UNIFORM, cjk);
            if cjk {
                assert!(altura > base && base > 0.0);
            }
        }
    }

    #[test]
    fn paragrafos_rtl_nao_alteram_rotulos_ou_editores_ltr() {
        let dw = factory();
        let tf = formato(&dw, idioma::AR, true);
        quebrar(&tf, DWRITE_WORD_WRAPPING_WRAP).unwrap();
        alinhar(&tf, DWRITE_TEXT_ALIGNMENT_LEADING).unwrap();
        assert_eq!(unsafe { tf.GetTextAlignment() }, DWRITE_TEXT_ALIGNMENT_LEADING);
        quebrar(&tf, DWRITE_WORD_WRAPPING_NO_WRAP).unwrap();
        alinhar(&tf, DWRITE_TEXT_ALIGNMENT_LEADING).unwrap();
        assert_eq!(unsafe { tf.GetTextAlignment() }, DWRITE_TEXT_ALIGNMENT_TRAILING);
        let editor = formato(&dw, idioma::AR, false);
        assert_eq!(unsafe { editor.GetReadingDirection() }, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT);
        for _ in 0..128 {
            let p = formato(&dw, idioma::AR, true);
            quebrar(&p, DWRITE_WORD_WRAPPING_WRAP).unwrap();
            let label = formato(&dw, idioma::AR, true);
            assert!(!e_paragrafo(&label));
        }
        PARAGRAFOS.with(|p| assert!(p.borrow().len() <= 64));
    }
}
