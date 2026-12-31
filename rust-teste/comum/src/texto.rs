//! Medidas e desenhos de rótulos curtos. As duas operações têm limites
//! separados: medir uma pasta inteira não deve expulsar o texto dos menus.
//! Não se devolve um layout mutável ao chamador nem se guarda o alvo 2D.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::thread::LocalKey;

use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;

use crate::{pt, w, RectF};

mod corte;
pub use corte::{abreviar, com_sufixo, fim_visivel};

const MAX_TEXTO: usize = 256;
const MEDIDAS_MAX: usize = 512;
const DESENHOS_MAX: usize = 128;

// Cada unidade UTF-16 ocupa pelo menos um byte de UTF-8 na entrada.
// Rótulos frios e nomes de arquivo não precisam de um Vec temporário.
fn utf16<T>(s: &str, usar: impl FnOnce(&[u16]) -> T) -> T {
    if s.len() > MAX_TEXTO {
        return usar(&w(s));
    }
    let mut buf = [0u16; MAX_TEXTO];
    let mut n = 0;
    for unidade in s.encode_utf16() {
        buf[n] = unidade;
        n += 1;
    }
    usar(&buf[..n])
}

thread_local! {
    static MEDIDAS: RefCell<Cache<DWRITE_TEXT_METRICS>> = RefCell::new(Cache::novo(MEDIDAS_MAX));
    static DESENHOS: RefCell<Cache<IDWriteTextLayout>> = RefCell::new(Cache::novo(DESENHOS_MAX));
}

// A família, o tamanho, o peso e o locale são fixos num IDWriteTextFormat.
// As opções abaixo podem mudar sem troca de ponteiro, até entre duas pinturas.
#[derive(PartialEq)]
struct Opcoes {
    alinhamento: DWRITE_TEXT_ALIGNMENT,
    paragrafo: DWRITE_PARAGRAPH_ALIGNMENT,
    quebra: DWRITE_WORD_WRAPPING,
    leitura: DWRITE_READING_DIRECTION,
    fluxo: DWRITE_FLOW_DIRECTION,
    tab: f32,
    corte: DWRITE_TRIMMING,
    sinal: Option<IDWriteInlineObject>,
    linhas: DWRITE_LINE_SPACING,
    reserva: Option<IDWriteFontFallback>,
    ultima: bool,
    vertical: DWRITE_VERTICAL_GLYPH_ORIENTATION,
    optico: DWRITE_OPTICAL_ALIGNMENT,
    eixos: DWRITE_AUTOMATIC_FONT_AXES,
}

impl Opcoes {
    fn ler(tf: &IDWriteTextFormat) -> Option<Self> {
        // Layouts editáveis por intervalo e eixos variáveis seguem o caminho
        // direto. Também funciona no sistema sem IDWriteTextFormat3.
        let f = tf.cast::<IDWriteTextFormat3>().ok()?;
        unsafe {
            if f.GetFontAxisValueCount() != 0 || tf.cast::<IDWriteTextLayout>().is_ok() {
                return None;
            }
            let (mut corte, mut sinal) = (DWRITE_TRIMMING::default(), None);
            tf.GetTrimming(&mut corte, &mut sinal).ok()?;
            let mut linhas = DWRITE_LINE_SPACING::default();
            f.GetLineSpacing(&mut linhas).ok()?;
            Some(Self {
                alinhamento: tf.GetTextAlignment(),
                paragrafo: tf.GetParagraphAlignment(),
                quebra: tf.GetWordWrapping(),
                leitura: tf.GetReadingDirection(),
                fluxo: tf.GetFlowDirection(),
                tab: tf.GetIncrementalTabStop(),
                corte,
                sinal,
                linhas,
                reserva: f.GetFontFallback().ok(),
                ultima: f.GetLastLineWrapping().as_bool(),
                vertical: f.GetVerticalGlyphOrientation(),
                optico: f.GetOpticalAlignment(),
                eixos: f.GetAutomaticFontAxes(),
            })
        }
    }
}

struct Pedido<'a> {
    dw: &'a IDWriteFactory,
    tf: &'a IDWriteTextFormat,
    texto: &'a str,
    largura: f32,
    altura: f32,
    topo: bool,
}

impl Pedido<'_> {
    fn chave(&self) -> Option<u64> {
        if self.texto.is_empty()
            || self.texto.len() > MAX_TEXTO
            || !self.largura.is_finite()
            || !self.altura.is_finite()
            || self.largura <= 0.0
            || self.altura <= 0.0
        {
            return None;
        }
        let mut h = DefaultHasher::new();
        (self.dw.as_raw(), self.tf.as_raw(), self.texto, self.largura.to_bits(), self.altura.to_bits(), self.topo).hash(&mut h);
        Some(h.finish())
    }

    fn layout(&self) -> Option<IDWriteTextLayout> {
        unsafe {
            let l = utf16(self.texto, |s| self.dw.CreateTextLayout(s, self.tf, self.largura, self.altura)).ok()?;
            if self.topo {
                let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            }
            Some(l)
        }
    }

    fn medir(&self) -> Option<DWRITE_TEXT_METRICS> {
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { self.layout()?.GetMetrics(&mut m).ok()? };
        Some(m)
    }
}

struct Entrada<T> {
    dw: IDWriteFactory,
    tf: IDWriteTextFormat,
    texto: Box<str>,
    largura: f32,
    altura: f32,
    topo: bool,
    opcoes: Opcoes,
    valor: T,
}

impl<T> Entrada<T> {
    fn serve(&self, p: &Pedido, opcoes: &Opcoes) -> bool {
        // Colisões custam uma nova medida, nunca um rótulo errado. As referências
        // COM impedem a reutilização do endereço de um formato já liberado.
        self.tf == *p.tf
            && self.dw == *p.dw
            && self.largura == p.largura
            && self.altura == p.altura
            && self.topo == p.topo
            && &*self.texto == p.texto
            && &self.opcoes == opcoes
    }
}

struct Cache<T> {
    limite: usize,
    itens: HashMap<u64, Entrada<T>>,
    ordem: VecDeque<u64>,
    vistos: Vec<[u64; 2]>,
}

impl<T> Cache<T> {
    fn novo(limite: usize) -> Self {
        Self { limite, itens: HashMap::new(), ordem: VecDeque::new(), vistos: vec![[0; 2]; limite] }
    }

    fn admitir(&mut self, chave: u64) -> bool {
        // Só na segunda aparição. Rolagem por muitos nomes diferentes não
        // retém o texto nem cria centenas de objetos COM de uso único.
        if self.itens.contains_key(&chave) {
            return true;
        }
        // Duas assinaturas por posição, sem alocar ou varrer uma tabela
        // quando a pasta é maior que o cache. A entrada real confere o texto.
        let pos = &mut self.vistos[chave as usize % self.limite];
        if pos.contains(&chave) {
            return true;
        }
        *pos = [chave, pos[0]];
        false
    }

    fn inserir(&mut self, k: u64, entrada: Entrada<T>) -> Option<Entrada<T>> {
        if let Some(item) = self.itens.get_mut(&k) {
            return Some(std::mem::replace(item, entrada));
        }
        let antigo = if self.itens.len() >= self.limite { self.ordem.pop_front().and_then(|id| self.itens.remove(&id)) } else { None };
        self.ordem.push_back(k);
        self.itens.insert(k, entrada);
        antigo
    }
}

fn reutilizar<T: Clone + 'static>(cache: &'static LocalKey<RefCell<Cache<T>>>, p: &Pedido, criar: impl FnOnce() -> Option<T>) -> Option<T> {
    let k = p.chave()?;
    if !cache.with_borrow_mut(|c| c.admitir(k)) {
        return None;
    }
    let opcoes = Opcoes::ler(p.tf)?;
    if let Some(v) = cache.with_borrow(|c| c.itens.get(&k).filter(|e| e.serve(p, &opcoes)).map(|e| e.valor.clone())) {
        return Some(v);
    }
    // Criação, desenho e liberação dos objetos ficam fora do empréstimo.
    let valor = criar()?;
    let e = Entrada {
        dw: p.dw.clone(),
        tf: p.tf.clone(),
        texto: p.texto.into(),
        largura: p.largura,
        altura: p.altura,
        topo: p.topo,
        opcoes,
        valor: valor.clone(),
    };
    drop(cache.with_borrow_mut(|c| c.inserir(k, e)));
    Some(valor)
}

pub fn medidas(dw: &IDWriteFactory, tf: &IDWriteTextFormat, texto: &str, largura: f32, altura: f32) -> Option<DWRITE_TEXT_METRICS> {
    let p = Pedido { dw, tf, texto, largura, altura, topo: false };
    reutilizar(&MEDIDAS, &p, || p.medir()).or_else(|| p.medir())
}

pub fn largura(dw: &IDWriteFactory, tf: &IDWriteTextFormat, texto: &str) -> f32 {
    medidas(dw, tf, texto, 10000.0, 100.0).map_or(0.0, |m| m.widthIncludingTrailingWhitespace)
}

pub fn altura(dw: &IDWriteFactory, tf: &IDWriteTextFormat, texto: &str, largura: f32, altura: f32) -> f32 {
    let p = Pedido { dw, tf, texto, largura, altura, topo: true };
    reutilizar(&MEDIDAS, &p, || p.medir()).or_else(|| p.medir()).map_or(0.0, |m| m.height)
}

/// A cor, origem, opacidade, transformação e recorte pertencem ao desenho,
/// não ao layout. Só para DWRITE_MEASURING_MODE_NATURAL.
pub fn desenhar(
    rt: &ID2D1RenderTarget,
    dw: &IDWriteFactory,
    texto: &str,
    tf: &IDWriteTextFormat,
    r: RectF,
    b: &ID2D1Brush,
    op: D2D1_DRAW_TEXT_OPTIONS,
) {
    desenhar_com(rt, dw, texto, tf, r, r.right - r.left, r.bottom - r.top, b, op);
}

/// Igual a `desenhar`, mas usa `(largura, altura)` exatos na chave do cache.
/// Evita que o erro de ponto flutuante em `(y + h) - y` durante rolagem ou
/// deslize expulse o layout do cache a cada quadro.
pub fn desenhar_tam(
    rt: &ID2D1RenderTarget,
    dw: &IDWriteFactory,
    texto: &str,
    tf: &IDWriteTextFormat,
    origem: crate::Ponto,
    largura: f32,
    altura: f32,
    b: &ID2D1Brush,
    op: D2D1_DRAW_TEXT_OPTIONS,
) {
    let r = crate::rf(origem.x, origem.y, origem.x + largura, origem.y + altura);
    desenhar_com(rt, dw, texto, tf, r, largura, altura, b, op);
}

fn desenhar_com(
    rt: &ID2D1RenderTarget,
    dw: &IDWriteFactory,
    texto: &str,
    tf: &IDWriteTextFormat,
    r: RectF,
    largura: f32,
    altura: f32,
    b: &ID2D1Brush,
    op: D2D1_DRAW_TEXT_OPTIONS,
) {
    let p = Pedido { dw, tf, texto, largura, altura, topo: false };
    unsafe {
        if let Some(layout) = reutilizar(&DESENHOS, &p, || p.layout()) {
            rt.DrawTextLayout(pt(r.left, r.top), &layout, b, op);
        } else {
            utf16(texto, |s| rt.DrawText(s, tf, &r, b, op, DWRITE_MEASURING_MODE_NATURAL));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pc, wz};

    pub(super) fn fonte() -> (IDWriteFactory, IDWriteTextFormat) {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED).unwrap();
            let tf = dw
                .CreateTextFormat(
                    pc(&wz("Segoe UI")),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    14.0,
                    pc(&wz("en-US")),
                )
                .unwrap();
            (dw, tf)
        }
    }

    fn checar(dw: &IDWriteFactory, tf: &IDWriteTextFormat, s: &str, x: f32, y: f32) {
        let p = Pedido { dw, tf, texto: s, largura: x, altura: y, topo: false };
        let esperado = p.medir().unwrap();
        for _ in 0..3 {
            assert_eq!(medidas(dw, tf, s, x, y), Some(esperado));
        }
        if let Some(chave) = p.chave() {
            assert!(MEDIDAS.with_borrow(|c| c.itens.contains_key(&chave)));
        }
    }

    #[test]
    fn utf16_preserva_zeros_pares_substitutos_e_limites() {
        for s in ["".to_string(), "abc\0文𠮷".to_string(), "a".repeat(MAX_TEXTO), "𠮷".repeat(MAX_TEXTO)] {
            utf16(&s, |u| assert_eq!(u, w(&s)));
        }
    }

    #[test]
    fn medidas_iguais_ao_directwrite_incluindo_espacos_e_texto_misto() {
        let (dw, tf) = fonte();
        for s in ["", "fi  ", "手書き 𠮷野家", "한글", "保存到檔案夾", "أهلاً 123", "a\u{0301} 🎨", "linha\nseguinte"] {
            checar(&dw, &tf, s, 88.0, 40.0);
        }
        assert!(largura(&dw, &tf, "x ") > largura(&dw, &tf, "x"));
    }

    #[test]
    fn mesmo_formato_mutado_nao_recicla_a_medida_antiga() {
        let (dw, tf) = fonte();
        let medir = || checar(&dw, &tf, "texto longo\tcom muitos espaços   ", 84.0, 100.0);
        medir();
        unsafe {
            tf.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).unwrap();
            medir();
            tf.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING).unwrap();
            medir();
            tf.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER).unwrap();
            medir();
            tf.SetIncrementalTabStop(60.0).unwrap();
            medir();
            tf.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT).unwrap();
            medir();
            tf.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, 22.0, 14.0).unwrap();
            medir();
            let corte = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            let reticencias = dw.CreateEllipsisTrimmingSign(&tf).unwrap();
            tf.SetTrimming(&corte, &reticencias).unwrap();
            medir();
        }
    }

    #[test]
    fn largura_altura_e_layouts_editaveis_ficam_isolados() {
        let (dw, tf) = fonte();
        for (x, y) in [(90.0, 40.0), (120.0, 40.0), (90.0, 80.0)] {
            checar(&dw, &tf, "a b c d e f g h i j k l m", x, y);
        }
        let p = Pedido { dw: &dw, tf: &tf, texto: "abc", largura: 90.0, altura: 80.0, topo: false };
        let layout = p.layout().unwrap();
        assert!(Opcoes::ler(&layout).is_none());
        let novo = || reutilizar(&DESENHOS, &p, || p.layout());
        assert!(novo().is_none());
        let l = novo().unwrap();
        assert_eq!(novo().unwrap(), l);
        unsafe { tf.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING).unwrap() };
        assert_ne!(novo().unwrap(), l);
        assert!(std::thread::spawn(|| DESENHOS.with_borrow(|d| d.itens.is_empty())).join().unwrap());
    }

    #[test]
    fn repintura_em_outro_alvo_mantem_pixels_cor_recorte_e_escala() {
        use crate::{col, rf};
        use windows::Win32::Graphics::Direct2D::Common::*;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
        use windows::Win32::Graphics::Imaging::*;
        use windows::Win32::System::Com::*;

        unsafe {
            let ci = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            {
                let (dw, tf) = fonte();
                let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
                let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
                let amostra = "Example 🖌 日本語 نص عربي";
                for (dpi, x) in [(96.0, 5.0), (144.0, 9.5)] {
                    let desenhar_em = |direto: bool| {
                        let bmp = wic.CreateBitmap(320, 100, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).unwrap();
                        let props = D2D1_RENDER_TARGET_PROPERTIES {
                            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                            dpiX: dpi,
                            dpiY: dpi,
                            ..Default::default()
                        };
                        let rt = d2d.CreateWicBitmapRenderTarget(&bmp, &props).unwrap();
                        let cor = if dpi == 96.0 { col(0.1, 0.3, 0.8, 1.0) } else { col(0.8, 0.1, 0.3, 0.8) };
                        let b = rt.CreateSolidColorBrush(&cor, None).unwrap();
                        let r = rf(x, 3.5, x + 121.0, 29.5);
                        let op = D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                        rt.BeginDraw();
                        rt.Clear(Some(&col(1.0, 1.0, 1.0, 1.0)));
                        if direto {
                            rt.DrawText(&w(amostra), &tf, &r, &b, op, DWRITE_MEASURING_MODE_NATURAL);
                        } else {
                            desenhar(&rt, &dw, amostra, &tf, r, &b, op);
                        }
                        rt.EndDraw(None, None).unwrap();
                        let mut pixels = vec![0u8; 320 * 100 * 4];
                        bmp.CopyPixels(std::ptr::null(), 320 * 4, &mut pixels).unwrap();
                        pixels
                    };
                    let esperado = desenhar_em(true);
                    assert!(esperado.iter().any(|&c| c < 255));
                    for _ in 0..3 {
                        let obtido = desenhar_em(false);
                        assert_eq!(esperado.iter().zip(obtido).filter(|(a, b)| **a != *b).count(), 0);
                    }
                }
            }
            if ci.is_ok() {
                CoUninitialize();
            }
        }
    }

    #[test]
    fn admissao_e_limites_nao_guardam_documentos_ou_toda_uma_pasta() {
        let (dw, tf) = fonte();
        let longo = "文".repeat(MAX_TEXTO);
        let mut p = Pedido { dw: &dw, tf: &tf, texto: &longo, largura: 90.0, altura: 80.0, topo: false };
        assert!(p.chave().is_none());
        p.texto = "x";
        for x in 1..=3 * DESENHOS_MAX {
            p.largura = x as f32;
            let _ = reutilizar(&DESENHOS, &p, || p.layout());
        }
        DESENHOS.with_borrow(|d| {
            assert!(d.itens.is_empty());
            assert_eq!(d.vistos.len(), DESENHOS_MAX);
        });
        for x in 1..=2 * DESENHOS_MAX {
            p.largura = x as f32;
            for _ in 0..2 {
                let _ = reutilizar(&DESENHOS, &p, || p.layout());
            }
        }
        DESENHOS.with_borrow(|d| {
            assert_eq!(d.itens.len(), DESENHOS_MAX);
            assert_eq!(d.ordem.len(), DESENHOS_MAX);
        });
    }

    #[test]
    fn desenhar_tam_reutiliza_layout_entre_posicoes_de_rolagem() {
        use crate::col;
        use windows::Win32::Graphics::Direct2D::Common::*;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
        use windows::Win32::Graphics::Imaging::*;
        use windows::Win32::System::Com::*;

        unsafe {
            let ci = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            {
                let (dw, tf) = fonte();
                DESENHOS.with_borrow_mut(|d| {
                    d.itens.clear();
                    d.ordem.clear();
                    d.vistos.fill([0; 2]);
                });
                let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
                let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
                let bmp = wic.CreateBitmap(240, 80, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).unwrap();
                let props = D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                };
                let rt = d2d.CreateWicBitmapRenderTarget(&bmp, &props).unwrap();
                let br = rt.CreateSolidColorBrush(&col(0.1, 0.1, 0.1, 1.0), None).unwrap();
                let op = D2D1_DRAW_TEXT_OPTIONS_CLIP;
                rt.BeginDraw();
                for step in 0..32 {
                    let y = 100.3f32 + step as f32 * 13.7;
                    desenhar_tam(&rt, &dw, "Título da Notificação", &tf, pt(10.0, y), 180.0, 17.0, &br, op);
                }
                rt.EndDraw(None, None).unwrap();
                DESENHOS.with_borrow(|d| {
                    assert_eq!(d.itens.len(), 1);
                });
                DESENHOS.with_borrow_mut(|d| {
                    d.itens.clear();
                    d.ordem.clear();
                });
            }
            if ci.is_ok() {
                CoUninitialize();
            }
        }
    }
}
