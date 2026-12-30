//! Formato de ajustes.txt compartilhado pelo WacOS e a barra de teste sem dependências Win32.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

const BOM: char = '\u{feff}';

pub fn caminho_padrao() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Shell").join("ajustes.txt"))
}

/// Mesma ordem do arquivo: a última ocorrência de uma chave prevalece.
/// Os leitores de poucas opções podem filtrar antes de alocar strings.
pub fn pares(texto: &str) -> impl Iterator<Item = (&str, &str)> {
    texto.strip_prefix(BOM).unwrap_or(texto).lines().filter_map(|linha| {
        let s = linha.trim_end_matches(' ');
        if s.starts_with('#') {
            return None;
        }
        s.split_once('=')
    })
}

pub fn interpretar(texto: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (k, v) in pares(texto) {
        out.insert(k.to_owned(), v.to_owned());
    }
    out
}

/// Bytes inválidos viram U+FFFD, como na leitura do WacOS em C++.
pub fn ler(caminho: &Path) -> io::Result<BTreeMap<String, String>> {
    let bytes = std::fs::read(caminho)?;
    Ok(interpretar(&String::from_utf8_lossy(&bytes)))
}

/// BOM + chave=valor por linha, em ordem de chave como o std::map.
pub fn serializar(m: &BTreeMap<String, String>) -> String {
    let mut s = String::with_capacity(m.len() * 24 + 3);
    s.push(BOM);
    for (k, v) in m {
        s.push_str(k);
        s.push('=');
        s.push_str(v);
        s.push('\n');
    }
    s
}
