//! Porte de src\comum\ajustes_arquivo.h (namespace ajarq): o %APPDATA%\Shell\ajustes.txt.
//!
//! Mesmo formato que o C++ lê e grava: UTF-8 com BOM, uma linha `chave=valor` por ajuste, linhas com `#` no começo
//! ou sem `=` ficam de fora, espaços no fim da linha são cortados. As duas armadilhas do C++ somem sozinhas aqui:
//! - linha de qualquer tamanho: `String` não tem o limite de 512/1024 do fgetws;
//! - gravação atômica: grava num `.tmp` e troca com `std::fs::rename`, que no Windows é MoveFileExW com
//!   MOVEFILE_REPLACE_EXISTING (o mesmo que o C++ faz à mão), com as mesmas 5 tentativas.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

#[path = "../../comum/src/ajustes_texto.rs"]
mod texto;
pub use texto::{caminho_padrao, ler, serializar};
#[cfg(test)]
use texto::interpretar;

/// Gravação atômica (porte do ajarq::Gravar / GravarTexto). Só usada nos testes deste teste: a barra NÃO grava
/// no ajustes.txt de verdade.
#[cfg_attr(not(test), allow(dead_code))]
pub fn gravar(caminho: &Path, m: &BTreeMap<String, String>) -> io::Result<()> {
    let mut tmp = caminho.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, serializar(m))?;
    let mut ultimo = None;
    for _ in 0..5 {
        match std::fs::rename(&tmp, caminho) {
            Ok(()) => return Ok(()),
            Err(e) => {
                ultimo = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(ultimo.unwrap())
}

/// Atalho igual ao shell::Setting(chave, padrão).
pub fn valor<'a>(m: &'a BTreeMap<String, String>, chave: &str, padrao: &'a str) -> &'a str {
    m.get(chave).map(String::as_str).unwrap_or(padrao)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_como_o_cpp() {
        let t = "\u{feff}golden_gate=1\r\n# comentario=x\nsem_igual\nbarra_fundo=0   \nvazio=\napps_ordem=a|b=c\n";
        let m = interpretar(t);
        assert_eq!(m.get("golden_gate").unwrap(), "1");
        assert_eq!(m.get("barra_fundo").unwrap(), "0");
        assert_eq!(m.get("vazio").unwrap(), "");
        assert_eq!(m.get("apps_ordem").unwrap(), "a|b=c"); // só o primeiro = separa
        assert!(!m.contains_key("# comentario"));
        assert!(!m.contains_key("sem_igual"));
        assert_eq!(m.len(), 4);
    }

    #[test]
    fn linha_longa_nao_corta() {
        let lista: Vec<String> = (0..400).map(|i| format!("App número {i}")).collect();
        let t = format!("apps_ordem={}\n", lista.join("|"));
        assert!(t.len() > 4000);
        let m = interpretar(&t);
        assert_eq!(m["apps_ordem"].split('|').count(), 400);
    }

    #[test]
    fn grava_e_rele_numa_pasta_temporaria() {
        let dir = std::env::temp_dir().join(format!("wacos-rust-teste-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ajustes.txt");
        let mut m = BTreeMap::new();
        m.insert("idioma".to_string(), "pt-BR".to_string());
        m.insert("acentuação".to_string(), "ção ã é".to_string());
        gravar(&p, &m).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]); // BOM, como o "w, ccs=UTF-8"
        assert_eq!(ler(&p).unwrap(), m);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
