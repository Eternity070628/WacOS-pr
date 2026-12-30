//! Galeria do kit de componentes (comum::kit): cada controle no tema atual, com o ponteiro e o clique funcionando.
//! Serve de teste visual (`--foto arquivo.png`) e de exemplo para quem for usar o kit num app novo.
#![windows_subsystem = "windows"]

use comum::app2d::{self, *};
use comum::kit::{self, Botao, Papel};
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::UI::Controls::WM_MOUSELEAVE;
use comum::windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

#[derive(Default)]
struct St {
    ligado: bool,
    caixa: bool,
    seg: usize,
    prog: f32,
    hover: Option<usize>,
    segs: Vec<RectF>,
}
static A: Global<Option<St>> = Global::new(None);
fn a() -> &'static mut St {
    A.get().as_mut().unwrap()
}

const BTNS: [(&str, Papel); 4] = [("Principal", Papel::Principal), ("Normal", Papel::Normal), ("Perigo", Papel::Perigo), ("Cancelar", Papel::Normal)];
fn r_botao(i: usize) -> RectF {
    rf(24.0, 64.0 + i as f32 * 40.0, 164.0, 92.0 + i as f32 * 40.0)
}
fn r_interruptor() -> RectF {
    rf(220.0, 64.0, 258.0, 86.0)
}
fn r_caixa() -> Ponto {
    pt(230.0, 112.0)
}
fn r_seg() -> RectF {
    rf(204.0, 144.0, 404.0, 170.0)
}
fn r_prog() -> RectF {
    rf(204.0, 200.0, 404.0, 205.0)
}

fn paint() {
    if !begin_paint() {
        return;
    }
    let escuro = dark();
    let fundo = if escuro { rgb(30, 30, 32, 1.0) } else { rgb(246, 246, 247, 1.0) };
    let tinta = if escuro { rgb(255, 255, 255, 0.9) } else { rgb(0, 0, 0, 0.85) };
    clear(fundo);
    let t = fmt_wa(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
    let n = fmt_wa(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
    text(tr_ref("Kit de componentes"), &fmt_wa(16.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING), rf(24.0, 18.0, 400.0, 44.0), tinta);
    for (i, (nome, papel)) in BTNS.iter().enumerate() {
        Botao::novo(r_botao(i), tr_ref(nome), *papel).hover(a().hover == Some(i)).ativo(i != 3).desenhar();
    }
    text(tr_ref("Interruptor"), &n, rf(270.0, 62.0, 404.0, 88.0), tinta);
    kit::interruptor(r_interruptor(), a().ligado, true);
    kit::caixa(r_caixa(), a().caixa, true);
    text(tr_ref("Caixa de seleção"), &n, rf(246.0, 100.0, 404.0, 124.0), tinta);
    a().segs = kit::segmentos(1, r_seg(), &["Dia", "Semana", "Mês"], a().seg);
    text(tr_ref("Progresso (clique)"), &t, rf(204.0, 176.0, 404.0, 198.0), tinta);
    kit::progresso(r_prog(), a().prog);
    kit::campo_busca(rf(204.0, 216.0, 404.0, 242.0), "", tr_ref("Buscar"), false);
    kit::cartao(rf(24.0, 250.0, 404.0, 282.0), 10.0);
    // "Animações líquidas": o girador e o medidor do rust-glass dentro do cartão
    if comum::liquido::ligado() {
        kit::girador(pt(44.0, 266.0), 18.0);
        kit::medidor(pt(384.0, 266.0), 26.0, a().prog, "", rgb(52, 199, 89, 1.0));
    }
    end_paint();
}

fn botao_ativo(x: f32, y: f32) -> Option<usize> {
    (0..BTNS.len()).find(|&i| i != 3 && in_rect(&r_botao(i), x, y))
}

impl St {
    fn clicar(&mut self, x: f32, y: f32) -> bool {
        let centro = r_caixa();
        if in_rect(&r_interruptor(), x, y) {
            self.ligado = !self.ligado;
        } else if in_rect(&inflate(rf(centro.x, centro.y, centro.x, centro.y), 9.0), x, y) {
            self.caixa = !self.caixa;
        } else if let Some(i) = self.segs.iter().position(|r| in_rect(r, x, y)) {
            if self.seg == i { return false }
            self.seg = i;
        } else if in_rect(&inflate(r_prog(), 6.0), x, y) {
            let r = r_prog();
            let v = ((x - r.left) / (r.right - r.left)).clamp(0.0, 1.0);
            if self.prog == v { return false }
            self.prog = v;
        } else {
            return false;
        }
        true
    }
}

#[test]
fn so_atualiza_controles_ativos_que_mudaram() {
    let mut s = St { segs: vec![rf(204.0, 144.0, 304.0, 170.0), rf(304.0, 144.0, 404.0, 170.0)], ..Default::default() };
    assert_eq!(botao_ativo(40.0, 74.0), Some(0));
    assert_eq!(botao_ativo(40.0, 192.0), None);
    assert!(!s.clicar(0.0, 0.0));
    assert!(s.clicar(230.0, 112.0) && s.caixa);
    assert!(s.clicar(320.0, 150.0) && s.seg == 1);
    assert!(!s.clicar(320.0, 150.0));
    assert!(s.clicar(408.0, 202.0) && s.prog == 1.0);
    assert!(!s.clicar(408.0, 202.0));
    assert!(s.clicar(202.0, 202.0) && s.prog == 0.0);
}

extern "system" fn proc_(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let s_ = sc();
        match m {
            WM_PAINT => return wm_paint(h, paint),
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => on_size(l),
            WM_DPICHANGED => on_dpi(w_, l),
            WM_SETTINGCHANGE => invalidate(),
            WM_MOUSEMOVE => {
                let hover = botao_ativo(get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_);
                if a().hover != hover {
                    if hover.is_some() && a().hover.is_none() {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                    }
                    a().hover = hover;
                    invalidate();
                }
            }
            WM_MOUSELEAVE => {
                if a().hover.take().is_some() {
                    invalidate();
                }
            }
            WM_LBUTTONDOWN => {
                if a().clicar(get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_) {
                    invalidate();
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, w_, l),
        }
        LRESULT(0)
    }
}

fn main() {
    if !app2d::init() {
        std::process::exit(1);
    }
    *A.get() = Some(St { ligado: true, prog: 0.6, ..Default::default() });
    let Some(h) = create_main("KitGaleriaJanela", &tr("Galeria do kit"), proc_, 430, 330) else { std::process::exit(1) };
    show(h, SW_SHOWNORMAL);
    std::process::exit(app2d::run());
}
