use std::ops::Range;

use comum::app2d::dw;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::{pt, rf, w, Cor, RectF};

use crate::modelo::Ctx;

use comum::windows::Win32::Globalization::{NormalizationD, NormalizeString};

fn normalizar(texto: &str) -> (String, Vec<Range<usize>>) {
    let mut normal = String::with_capacity(texto.len());
    let mut origem: Vec<Range<usize>> = Vec::with_capacity(texto.len());
    for (i, ch) in texto.char_indices() {
        let fim = i + ch.len_utf8();
        if matches!(ch, '\u{0300}'..='\u{036f}') {
            if let Some(ultimo) = origem.last_mut() {
                let inicio = ultimo.start;
                for r in origem.iter_mut().rev().take_while(|r| r.start == inicio) {
                    r.end = fim;
                }
            }
            continue;
        }
        if !ch.is_alphanumeric() {
            if !normal.is_empty() && !normal.ends_with(' ') {
                normal.push(' ');
                origem.push(i..fim);
            }
            continue;
        }

        let mut base = ch;
        // As versões localizadas com alfabeto latino aceitam buscas sem acentos.
        if matches!(ch, '\u{00c0}'..='\u{024f}' | '\u{1e00}'..='\u{1eff}') {
            let mut input = [0; 2];
            let mut output = [0; 8];
            let n = unsafe {
                NormalizeString(
                    NormalizationD,
                    ch.encode_utf16(&mut input),
                    Some(&mut output),
                )
            };
            if n > 1
                && output[..n as usize]
                    .iter()
                    .skip(1)
                    .all(|c| (0x0300..=0x036f).contains(c))
            {
                base = char::from_u32(output[0].into()).unwrap_or(ch);
            }
        }
        for ch in base.to_lowercase() {
            normal.push(if ch == 'ς' { 'σ' } else { ch });
            origem.resize(origem.len() + ch.len_utf8(), i..fim);
        }
    }
    if normal.ends_with(' ') {
        normal.pop();
        origem.pop();
    }
    (normal, origem)
}

pub struct Consulta {
    pub frase: String,
    termos: Vec<String>,
}

impl Consulta {
    pub fn new(texto: &str) -> Self {
        let (frase, _) = normalizar(texto);
        let mut termos = Vec::new();
        for palavra in frase.split_whitespace() {
            if !termos.iter().any(|t| t == palavra) {
                termos.push(palavra.to_owned());
            }
        }
        Self { frase, termos }
    }

    pub fn aceita_correcao(&self) -> bool {
        self.termos.iter().any(|t| t.chars().count() >= 5)
    }
}

#[derive(Clone)]
struct Termo {
    pontos: i32,
    faixa: Range<usize>,
}

pub struct TextoBusca {
    original: String,
    normal: String,
    origem: Vec<Range<usize>>,
}

impl TextoBusca {
    pub fn new(original: String) -> Self {
        let (normal, origem) = normalizar(&original);
        Self {
            original,
            normal,
            origem,
        }
    }

    fn casar(&self, termo: &str, corrigir: bool) -> Option<Termo> {
        let mut melhor = None;
        let palavras = self.normal.split(' ').scan(0, |fim, palavra| {
            let inicio = *fim;
            *fim += palavra.len() + 1;
            Some((inicio, palavra))
        });
        for (inicio, palavra) in palavras {
            let (pontos, faixa) = if palavra == termo {
                return Some(Termo {
                    pontos: 3,
                    faixa: inicio..inicio + palavra.len(),
                });
            } else if let Some(pos) = palavra.find(termo) {
                (
                    if pos == 0 { 2 } else { 1 },
                    inicio + pos..inicio + pos + termo.len(),
                )
            } else if corrigir && uma_edicao(termo, palavra) {
                (0, inicio..inicio + palavra.len())
            } else {
                continue;
            };
            if melhor.as_ref().is_none_or(|m: &Termo| m.pontos < pontos) {
                melhor = Some(Termo { pontos, faixa });
            }
        }
        melhor
    }

    fn original(&self, r: Range<usize>) -> Range<usize> {
        self.origem[r.start].start..self.origem[r.end - 1].end
    }

    fn marcar(
        &self,
        consulta: &Consulta,
        termos: &[Option<Termo>],
        trecho: bool,
    ) -> Option<TextoMarcado> {
        let mut principais = Vec::new();
        let mut faixas = Vec::new();
        for (q, t) in consulta.termos.iter().zip(termos) {
            let Some(t) = t else { continue };
            principais.push(self.original(t.faixa.clone()));
            if t.pontos == 0 {
                faixas.push(self.original(t.faixa.clone()));
            } else {
                faixas.extend(
                    self.normal
                        .match_indices(q)
                        .map(|(i, _)| self.original(i..i + q.len())),
                );
            }
        }
        faixas.sort_unstable_by_key(|r| r.start);
        let primeiro = faixas.first()?.start;
        let mut unidas: Vec<Range<usize>> = Vec::new();
        for r in faixas {
            if let Some(ultima) = unidas.last_mut().filter(|u| u.end > r.start) {
                ultima.end = ultima.end.max(r.end);
            } else {
                unidas.push(r);
            }
        }

        // Quando as palavras estão longe, mostra cada ocorrência relevante no espaço de uma linha.
        principais.sort_unstable_by_key(|r| r.start);
        if trecho
            && principais.len() > 1
            && self.original[principais[0].start..principais.last().unwrap().end]
                .chars()
                .count()
                > 28
        {
            let mut texto = String::new();
            let mut realces = Vec::new();
            let mut fim = 0;
            let mut pos = 0;
            for r in principais {
                if r.start < fim {
                    continue;
                }
                if !texto.is_empty() {
                    texto.push_str(" … ");
                    pos += 3;
                }
                fim = r.end;
                let trecho = &self.original[r];
                texto.push_str(trecho);
                let inicio = pos;
                pos += trecho.encode_utf16().count() as u32;
                realces.push(inicio..pos);
            }
            return Some(TextoMarcado {
                texto,
                realces,
                trecho,
            });
        }

        let antes = &self.original[..primeiro];
        let inicio_palavra = antes.trim_end_matches(char::is_alphanumeric).len();
        let inicio = if !trecho {
            0
        } else if antes[inicio_palavra..].chars().count() <= 8 {
            inicio_palavra
        } else {
            primeiro
        };
        let prefixo = if inicio > 0 { "…" } else { "" };
        // As faixas já estão em ordem e não se sobrepõem. Converta cada
        // trecho uma vez, sem recontar todo o prefixo em UTF-16 a cada match.
        let mut pos = prefixo.encode_utf16().count() as u32;
        let mut cursor = inicio;
        let realces = unidas
            .into_iter()
            .map(|r| {
                pos += self.original[cursor..r.start].encode_utf16().count() as u32;
                let start = pos;
                cursor = r.end;
                pos += self.original[r].encode_utf16().count() as u32;
                start..pos
            })
            .collect();
        Some(TextoMarcado {
            texto: format!("{prefixo}{}", &self.original[inicio..]),
            realces,
            trecho,
        })
    }
}

// Uma inserção, remoção, substituição ou troca de duas letras adjacentes.
fn uma_edicao(termo: &str, palavra: &str) -> bool {
    if termo.len().abs_diff(palavra.len()) > 4 || termo.chars().nth(4).is_none() {
        return false;
    }
    let mut q = termo.chars();
    let mut w = palavra.chars();
    loop {
        match (q.next(), w.next()) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => {
                let (a, b) = (q.as_str(), w.as_str());
                return a == b
                    || a.strip_prefix(y) == Some(b)
                    || b.strip_prefix(x) == Some(a)
                    || matches!((a.strip_prefix(y), b.strip_prefix(x)), (Some(u), Some(v)) if u == v);
            }
            (Some(_), None) => return q.as_str().is_empty(),
            (None, Some(_)) => return w.as_str().is_empty(),
            (None, None) => return false,
        }
    }
}

pub struct IndicePainel {
    titulo: TextoBusca,
    contexto: Option<TextoBusca>,
    campos: Vec<(TextoBusca, i32, Option<Alvo>)>,
    rotulos: Vec<(Alvo, TextoBusca)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Alvo {
    pub grupo: usize,
    pub linha: Option<usize>,
}

impl IndicePainel {
    pub fn new(titulo: String) -> Self {
        Self {
            titulo: TextoBusca::new(titulo),
            contexto: None,
            campos: Vec::new(),
            rotulos: Vec::new(),
        }
    }

    pub fn com_contexto(mut self, contexto: String) -> Self {
        self.contexto = Some(TextoBusca::new(contexto));
        self
    }

    pub fn adicionar(&mut self, campo: String, prioridade: i32, alvo: Option<Alvo>) {
        if !campo.is_empty() {
            self.campos.push((TextoBusca::new(campo), prioridade, alvo));
        }
    }

    pub fn rotular(&mut self, alvo: Alvo, rotulo: String) {
        if !rotulo.is_empty() {
            self.rotulos.push((alvo, TextoBusca::new(rotulo)));
        }
    }

    pub fn buscar(&self, q: &Consulta, corrigir: bool) -> Option<(i32, Resultado)> {
        if q.termos.is_empty() {
            return None;
        }

        let casar = |texto: &TextoBusca| {
            q.termos
                .iter()
                .map(|t| texto.casar(t, corrigir))
                .collect::<Vec<_>>()
        };
        let titulo = casar(&self.titulo);
        let qualificado = titulo.iter().zip(&q.termos).map(|(t, palavra)| {
            t.as_ref().map(|t| t.pontos).or_else(|| {
                self.contexto.as_ref()?.casar(palavra, corrigir).map(|t| t.pontos)
            })
        }).collect::<Vec<_>>();
        let frase_no_titulo = self.titulo.normal == q.frase;
        let mut melhor = None;
        if let Some(pontos) = pontuar(titulo.iter().map(|t| t.as_ref().map(|t| t.pontos))) {
            melhor = Some((pontos + if frase_no_titulo { 120 } else { 55 }, None));
        } else if titulo.iter().any(Option::is_some) {
            melhor = pontuar(qualificado.iter().copied()).map(|pontos| (pontos + 40, None));
        }

        let mut termos = Vec::new();
        for (campo, prioridade, alvo) in &self.campos {
            // O caso comum é uma só palavra. Evita alocações e a varredura
            // palavra por palavra dos campos que não contêm o termo.
            if !corrigir && q.termos.len() == 1 && !campo.normal.contains(&q.termos[0]) {
                continue;
            }
            termos.clear();
            termos.extend(q.termos.iter().map(|t| campo.casar(t, corrigir)));
            if termos.iter().all(Option::is_none) {
                continue;
            }
            // Um nome de painel pode qualificar a busca, como em "dock genie".
            let juntos = qualificado.iter().zip(&termos)
                .map(|(&t, c)| t.max(c.as_ref().map(|c| c.pontos)));
            let Some(pontos) = pontuar(juntos) else {
                continue;
            };
            let frase = if campo.normal == q.frase {
                38
            } else if q.termos.len() > 1 && campo.normal.contains(&q.frase) {
                18
            } else {
                0
            };
            let pontos = pontos + prioridade + frase;
            if melhor.as_ref().is_none_or(|(atual, _)| pontos > *atual) {
                melhor = Some((pontos, Some((campo, std::mem::take(&mut termos), *alvo))));
            }
        }
        melhor.map(|(pontos, campo)| {
            let alvo = campo.as_ref().and_then(|(_, _, alvo)| *alvo);
            let rotulo = self
                .rotulos
                .iter()
                .find(|(id, _)| Some(*id) == alvo)
                .map(|(_, r)| r);
            let (rotulo, termos_titulo) = match rotulo {
                Some(rotulo) => (rotulo, casar(rotulo)),
                None => (&self.titulo, titulo),
            };
            let trecho = campo.and_then(|(campo, mut termos, _)| {
                // Mostra abaixo do caminho só o que explica um match fora do título.
                for (campo, titulo) in termos.iter_mut().zip(&termos_titulo) {
                    if campo
                        .as_ref()
                        .zip(titulo.as_ref())
                        .is_some_and(|(c, t)| t.pontos >= c.pontos)
                    {
                        *campo = None;
                    }
                }
                campo.marcar(q, &termos, true)
            });
            let titulo = rotulo
                .marcar(q, &termos_titulo, false)
                .unwrap_or_else(|| TextoMarcado {
                    texto: rotulo.original.clone(),
                    realces: Vec::new(),
                    trecho: false,
                });
            (
                pontos,
                Resultado {
                    titulo,
                    trecho,
                    alvo,
                },
            )
        })
    }
}

fn pontuar(termos: impl Iterator<Item = Option<i32>>) -> Option<i32> {
    let mut pontos = 0;
    let mut corrigidos = 0;
    for termo in termos {
        let qualidade = termo?;
        pontos += qualidade * 12;
        corrigidos += i32::from(qualidade == 0);
    }
    (corrigidos <= 1).then_some(pontos)
}

pub struct TextoMarcado {
    texto: String,
    realces: Vec<Range<u32>>,
    trecho: bool,
}

impl TextoMarcado {
    pub fn texto(&self) -> &str {
        &self.texto
    }
}

pub struct Resultado {
    pub titulo: TextoMarcado,
    pub trecho: Option<TextoMarcado>,
    pub alvo: Option<Alvo>,
}

pub const SEPARADOR_CAMINHO: &str = "\u{00a0}› ";

pub fn desenhar_caminho(
    c: &Ctx,
    caminho: &str,
    r: RectF,
    fonte: &IDWriteTextFormat,
    pais: Cor,
    destino: Cor,
) {
    let Some((ancestrais, ultima)) = caminho.rsplit_once(SEPARADOR_CAMINHO) else {
        crate::text_raw(c, caminho, r, fonte, pais);
        return;
    };
    unsafe {
        let s = w(caminho);
        let Ok(layout) = dw().CreateTextLayout(&s, fonte, r.right - r.left, r.bottom - r.top)
        else {
            crate::text_raw(c, caminho, r, fonte, pais);
            return;
        };
        if let Ok(pincel) = c.rt.CreateSolidColorBrush(&destino, None) {
            let inicio =
                ancestrais.encode_utf16().count() + SEPARADOR_CAMINHO.encode_utf16().count();
            let faixa = DWRITE_TEXT_RANGE {
                startPosition: inicio as u32,
                length: ultima.encode_utf16().count() as u32,
            };
            let _ = layout.SetDrawingEffect(&pincel, faixa);
        }
        let separador = Cor {
            a: pais.a * 0.67,
            ..pais
        };
        if let Ok(pincel) = c.rt.CreateSolidColorBrush(&separador, None) {
            for (i, _) in caminho.match_indices(SEPARADOR_CAMINHO) {
                let faixa = DWRITE_TEXT_RANGE {
                    startPosition: caminho[..i].encode_utf16().count() as u32 + 1,
                    length: 1,
                };
                let _ = layout.SetDrawingEffect(&pincel, faixa);
            }
        }
        c.br.SetColor(&pais);
        c.rt.DrawTextLayout(
            pt(r.left, r.top),
            &layout,
            &c.br,
            D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
        );
    }
}

pub fn desenhar(c: &Ctx, texto: &TextoMarcado, r: RectF, fonte: &IDWriteTextFormat, cor: Cor) {
    if texto.realces.is_empty() {
        crate::text_raw(c, &texto.texto, r, fonte, cor);
        return;
    }
    unsafe {
        let s = w(&texto.texto);
        let Ok(layout) = dw().CreateTextLayout(&s, fonte, r.right - r.left, r.bottom - r.top)
        else {
            crate::text_raw(c, &texto.texto, r, fonte, cor);
            return;
        };
        if texto.trecho {
            let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(reticencias) = dw().CreateEllipsisTrimmingSign(fonte) {
                let corte = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                };
                let _ = layout.SetTrimming(&corte, &reticencias);
            }
        }
        let opts = D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        c.rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
        c.br.SetColor(&c.accent);
        for faixa in &texto.realces {
            let pos = faixa.start;
            let len = faixa.end - pos;
            let mut n = 0;
            let _ = layout.HitTestTextRange(pos, len, r.left, r.top, None, &mut n);
            let mut areas = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
            if layout
                .HitTestTextRange(pos, len, r.left, r.top, Some(&mut areas), &mut n)
                .is_ok()
            {
                for area in areas
                    .iter()
                    .take(n as usize)
                    .filter(|a| !a.isTrimmed.as_bool())
                {
                    let base = area.top + area.height - 0.5;
                    c.rt.FillRectangle(
                        &rf(area.left, base - 1.25, area.left + area.width, base),
                        &c.br,
                    );
                }
            }
        }
        c.rt.PopAxisAlignedClip();
        c.br.SetColor(&cor);
        c.rt.DrawTextLayout(pt(r.left, r.top), &layout, &c.br, opts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trecho(texto: &str, q: &str, recorte: bool) -> Option<TextoMarcado> {
        let texto = TextoBusca::new(texto.into());
        let q = Consulta::new(q);
        let termos = q
            .termos
            .iter()
            .map(|t| texto.casar(t, false))
            .collect::<Vec<_>>();
        texto.marcar(&q, &termos, recorte)
    }

    #[test]
    fn correcao_com_caracteres_de_varios_bytes_e_limite_de_uma_edicao() {
        let t = "café🌲中";
        for p in ["café🌲", "café中🌲", "caféx中", "café☃🌲中", "caf🌲中", "café🌲中!"] {
            assert!(uma_edicao(t, p), "{p}");
            assert!(uma_edicao(p, t), "{p}");
        }
        for p in ["ca🌲中", "caf🌲中!", "café🌲中", "caf❄🌲西", "café🌲中!!"] {
            assert!(!uma_edicao(t, p), "{p}");
        }
        assert!(!uma_edicao("中文测试", "中文測试"));
    }

    #[test]
    fn marca_todas_as_ocorrencias_em_utf16() {
        let marcado = trecho("🔊 Áudio e A\u{301}UDIO", "audio", false).unwrap();
        assert_eq!(marcado.texto, "🔊 Áudio e A\u{301}UDIO");
        assert_eq!(marcado.realces, [3..8, 11..17]);
        assert!(trecho("Áudio", "vídeo", false).is_none());
        assert!(trecho("Áudio", "", false).is_none());
    }

    #[test]
    fn trecho_comeca_na_palavra_encontrada() {
        let descricao = "Efeito de minimização: Gênio ou Escala";
        let marcado = trecho(descricao, "genio", true).unwrap();
        assert_eq!(marcado.texto, "…Gênio ou Escala");
        assert_eq!(marcado.realces, [1..6]);
        let marcado = trecho(descricao, "mização", true).unwrap();
        assert_eq!(marcado.texto, "…minimização: Gênio ou Escala");
        assert_eq!(marcado.realces, [5..12]);
        assert_eq!(trecho("İ e İ", "i", false).unwrap().realces, [0..1, 4..5]);
    }

    #[test]
    fn combina_termos_do_painel_e_da_opcao_em_qualquer_ordem() {
        let mut dock = IndicePainel::new("Desktop & Dock".into());
        let alvo = Alvo {
            grupo: 1,
            linha: Some(8),
        };
        dock.rotular(alvo, "Minimize windows using".into());
        dock.adicionar(
            "Minimize windows using · Genie Effect".into(),
            30,
            Some(alvo),
        );
        let q = Consulta::new("  Genie--Dock minimize ");
        let result = dock.buscar(&q, false).unwrap().1;
        assert_eq!(result.alvo, Some(alvo));
        assert_eq!(result.titulo.texto(), "Minimize windows using");
        assert_eq!(result.titulo.realces, [0..8]);
        let snippet = result.trecho.unwrap();
        assert_eq!(snippet.texto, "…Genie Effect");
        assert_eq!(snippet.realces, [1..6]);
        assert!(dock
            .buscar(&Consulta::new("dock genie clock"), false)
            .is_none());
    }

    #[test]
    fn contexto_qualifica_um_controle_sem_duplicar_a_busca_pelo_painel() {
        let alvo = Alvo {
            grupo: 0,
            linha: Some(1),
        };
        let mut pagina = IndicePainel::new("Update History".into())
            .com_contexto("General Windows Update".into());
        pagina.rotular(alvo, "Uninstall updates".into());
        pagina.adicionar("Uninstall updates".into(), 38, Some(alvo));
        let resultado = pagina
            .buscar(&Consulta::new("windows uninstall updates"), false)
            .unwrap()
            .1;
        assert_eq!(resultado.alvo, Some(alvo));
        assert_eq!(resultado.titulo.texto(), "Uninstall updates");
        assert_eq!(resultado.titulo.realces, [0..9, 10..17]);
        assert!(resultado.trecho.is_none());
        assert!(pagina.buscar(&Consulta::new("windows"), false).is_none());
        let pagina = pagina
            .buscar(&Consulta::new("update history"), false)
            .unwrap()
            .1;
        assert_eq!(pagina.titulo.texto(), "Update History");
        assert!(pagina.alvo.is_none());
    }

    #[test]
    fn prefere_rotulo_exato_a_substring_em_descricao() {
        let mut teclado = IndicePainel::new("Keyboard".into());
        teclado.adicionar("Keyboard shortcuts".into(), 38, None);
        let mut geral = IndicePainel::new("General".into());
        geral.adicionar("A note about supershortcuts".into(), 12, None);
        let q = Consulta::new("shortcuts");
        assert!(teclado.buscar(&q, false).unwrap().0 > geral.buscar(&q, false).unwrap().0);
    }

    #[test]
    fn sugere_uma_correcao_de_palavra_longa_e_marca_o_texto_encontrado() {
        let mut dock = IndicePainel::new("Desktop & Dock".into());
        dock.adicionar("Genie Effect".into(), 34, None);
        let q = Consulta::new("geine dock");
        assert!(dock.buscar(&q, false).is_none());
        assert_eq!(
            dock.buscar(&q, true).unwrap().1.trecho.unwrap().realces,
            [0..5]
        );
        assert!(dock.buscar(&Consulta::new("genle efect"), true).is_none());
        assert!(!Consulta::new("dck").aceita_correcao());
        assert!(uma_edicao("effct", "effect"));
        assert!(uma_edicao("effectt", "effect"));
        assert!(!uma_edicao("eggecs", "effect"));
    }
}
