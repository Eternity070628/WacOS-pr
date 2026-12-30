//! Cortes nos limites dos grupos de glifos do DirectWrite. Para uma cadeia
//! comprida, cada candidato é medido já com o sufixo, em busca binária.

use super::*;

fn cortes(dw: &IDWriteFactory, tf: &IDWriteTextFormat, s: &str) -> Vec<usize> {
    let p = Pedido { dw, tf, texto: s, largura: 10000.0, altura: 100.0, topo: false };
    let grupos = || -> Option<Vec<usize>> {
        let layout = reutilizar(&DESENHOS, &p, || p.layout()).or_else(|| p.layout())?;
        let mut n = 0;
        let mut grupos = vec![DWRITE_CLUSTER_METRICS::default(); s.encode_utf16().count()];
        unsafe { layout.GetClusterMetrics(Some(&mut grupos), &mut n).ok()? };
        let mut indices = Vec::with_capacity(n as usize + 1);
        indices.push(0);
        let mut resto = s.chars();
        for g in &grupos[..n as usize] {
            let mut unidades = g.length as usize;
            while unidades > 0 {
                unidades = unidades.checked_sub(resto.next()?.len_utf16())?;
            }
            indices.push(s.len() - resto.as_str().len());
        }
        resto.as_str().is_empty().then_some(indices)
    };
    grupos().unwrap_or_else(|| s.char_indices().map(|(i, _)| i).chain([s.len()]).collect())
}

fn maior(mut n: usize, mut cabe: impl FnMut(usize) -> bool) -> usize {
    let mut inicio = 0;
    while inicio < n {
        let meio = inicio + (n - inicio).div_ceil(2);
        if cabe(meio) {
            inicio = meio;
        } else {
            n = meio - 1;
        }
    }
    inicio
}

pub fn abreviar(dw: &IDWriteFactory, tf: &IDWriteTextFormat, s: &str, max: f32) -> String {
    if largura(dw, tf, s) <= max {
        return s.to_owned();
    }
    com_sufixo(dw, tf, s, "…", max)
}

pub fn com_sufixo(dw: &IDWriteFactory, tf: &IDWriteTextFormat, s: &str, fim: &str, max: f32) -> String {
    if max <= 0.0 || largura(dw, tf, fim) > max {
        return String::new();
    }
    let indices = cortes(dw, tf, s);
    let mut t = String::new();
    let montar = |n: usize, t: &mut String| {
        t.clear();
        t.push_str(s[..indices[n]].trim_end());
        t.push_str(fim);
    };
    let n = maior(indices.len() - 1, |n| {
        montar(n, &mut t);
        largura(dw, tf, &t) <= max
    });
    montar(n, &mut t);
    t
}

/// Campos que mantêm o cursor no fim do texto digitado.
pub fn fim_visivel<'a>(dw: &IDWriteFactory, tf: &IDWriteTextFormat, s: &'a str, max: f32) -> &'a str {
    if largura(dw, tf, s) <= max {
        return s;
    }
    let indices = cortes(dw, tf, s);
    let ultimo = indices.len() - 1;
    let fim = |n| &s[indices[ultimo - n]..];
    fim(maior(ultimo, |n| largura(dw, tf, fim(n)) <= max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milhares_de_letras_nao_exigem_milhares_de_medidas() {
        let mut chamadas = 0;
        let n = maior(100_000, |n| {
            chamadas += 1;
            n <= 123
        });
        assert_eq!(n, 123);
        assert!(chamadas <= 17);
    }

    #[test]
    fn cortes_respeitam_utf16_acentos_e_largura_final() {
        let (dw, tf) = super::super::tests::fonte();
        let cortar = |s, max| abreviar(&dw, &tf, s, max);
        let medir = |s: &str| largura(&dw, &tf, s);
        assert_eq!(cortar("", 0.0), "");
        assert_eq!(cortar("abc", 1.0), "");
        assert_eq!(cortar("文", medir("文")), "文");
        let s = "a\u{301}𠮷野家 — Documento muito longo";
        let indices = cortes(&dw, &tf, s);
        assert_eq!(indices.last(), Some(&s.len()));
        assert!(!indices.contains(&1));
        for max in [14.0, 40.0, 50.0, 120.0] {
            let t = cortar(s, max);
            assert!(medir(&t) <= max && (t.is_empty() || t.ends_with('…')));
            let fim = fim_visivel(&dw, &tf, s, max);
            assert!(s.ends_with(fim) && medir(fim) <= max);
        }
        let t = com_sufixo(&dw, &tf, s, "….pdf", 90.0);
        assert!(t.ends_with("….pdf") && medir(&t) <= 90.0);
    }
}
