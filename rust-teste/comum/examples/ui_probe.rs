//! Comparação local no Windows, sem abrir janelas. Execute em rust-teste:
//!     cargo run --release --locked -p wacos-comum --example ui_probe
//! Para comparar outro commit, copie só este exemplo e use o mesmo idioma,
//! fontes e ajustes. Cada linha traz a mediana e as nove amostras em ns/op.
//! labels/distinct medem um texto. draw/draw_distinct pintam 16 por operação
//! (incluindo Clear e EndDraw). O primeiro argumento opcional salva o último PNG.
//! Não há um limite de tempo fixo para aprovar um teste em máquinas diferentes.

use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use comum::windows::Win32::Graphics::Imaging::*;
use comum::windows::Win32::System::Com::*;
use comum::{app2d::*, col, idioma, rf, semaforo};
use std::{hint::black_box, time::Instant};

fn bench<T>(label: &str, n: usize, mut f: impl FnMut(usize) -> T) {
    for i in 0..64 {
        black_box(f(i));
    }
    let mut samples = Vec::new();
    for _ in 0..9 {
        let start = Instant::now();
        for i in 0..n {
            black_box(f(i));
        }
        samples.push(start.elapsed().as_nanos() as u64 / n as u64);
    }
    samples.sort();
    println!("{label} {} {:?}", samples[4], samples);
}

fn main() -> comum::windows::core::Result<()> {
    assert!(init());
    let labels = [
        "Finder",
        " Settings",
        "Arquivo",
        "Editar",
        "Visualizar",
        "Compartilhar",
        "新建文件夹",
        "顯示方式",
        "문서",
        "ファイル",
        "🗂 Workspace",
        "حفظ باسم",
        "Системные настройки",
        "Downloads",
        "Notes   ",
        "29 Dec 2026 21:00",
    ];
    let font = fmt(14.0);
    let varied: Vec<_> = (0..10_000).map(|i| format!("report-{i:05}.pdf")).collect();
    println!("widths {:?}", labels.map(|t| text_w(&font, t)));
    bench("theme", 20_000, |_| semaforo::ler(false));
    bench("side", 10_000, |_| semaforo::direita());
    bench("translations", 40_000, |_| idioma::lookup(black_box("Editar")));
    bench("labels", 16_000, |i| text_w(&font, labels[i % labels.len()]));
    bench("distinct", 10_000, |i| text_w(&font, &varied[i]));
    bench("font", 1000, |_| fmt(14.0));
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bmp = wic.CreateBitmap(640, 480, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = d2d().CreateWicBitmapRenderTarget(&bmp, &props)?;
        let ink = col(0.2, 0.2, 0.2, 1.0);
        s().br = Some(target.CreateSolidColorBrush(&ink, None)?);
        s().rt = Some(target.clone());
        for (name, items) in [("draw", labels.into_iter().map(str::to_owned).collect::<Vec<_>>()), ("draw_distinct", varied)] {
            bench(name, 600, |i| {
                target.BeginDraw();
                target.Clear(Some(&col(1.0, 1.0, 1.0, 1.0)));
                for j in 0..16 {
                    let y = 25.0 * j as f32;
                    text(&items[(i * 16 + j) % items.len()], &font, rf(8.0, y, 400.0, y + 24.0), ink);
                }
                target.EndDraw(None, None).unwrap();
            });
        }
        if let Some(path) = std::env::args().nth(1) {
            salvar_png(&bmp, &path)?;
        }
    }
    Ok(())
}
