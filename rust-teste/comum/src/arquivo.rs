//! Gravações locais de um único arquivo. O leitor encontra a versão
//! anterior ou a nova. Para ler, alterar e gravar ajustes em conjunto,
//! use também a trava entre processos de ajustes::atualizar.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Substituição sem espera pelo disco na interface (sessões, notas, caches).
pub fn substituir(destino: &Path, dados: &[u8]) -> io::Result<()> {
    escrever(destino, dados, false)
}

pub(crate) fn sincronizado(destino: &Path, dados: &[u8]) -> io::Result<()> {
    escrever(destino, dados, true)
}

fn escrever(destino: &Path, dados: &[u8], sincronizar: bool) -> io::Result<()> {
    let pasta = destino.parent().unwrap_or(Path::new("."));
    // Um arquivo curto no mesmo volume. create_new evita compartilhar o
    // temporário com outra thread ou truncar um arquivo de uma execução anterior.
    let (tmp, mut f) = loop {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = pasta.join(format!(".wacos-{}-{seq}.tmp", std::process::id()));
        if tmp == destino {
            continue;
        }
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(f) => break (tmp, f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let gravado = f.write_all(dados).and_then(|_| if sincronizar { f.sync_all() } else { Ok(()) });
    drop(f);
    let resultado = gravado.and_then(|_| {
        let mut tentativas = if sincronizar { 5 } else { 1 };
        loop {
            match fs::rename(&tmp, destino) {
                Err(_) if tentativas > 1 => {
                    tentativas -= 1;
                    std::thread::sleep(Duration::from_millis(10));
                }
                resultado => return resultado,
            }
        }
    });
    if resultado.is_err() {
        let _ = fs::remove_file(tmp);
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravacoes_paralelas_nao_misturam_dados_nem_apagam_outros_temporarios() {
        let dir = std::env::temp_dir().join(format!("wacos-arquivo-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let p = dir.join("sessão.txt");
        let antigo = p.with_extension("tmp");
        fs::write(&antigo, "outro").unwrap();
        std::thread::scope(|s| {
            for i in 1..=8 {
                let p = &p;
                s.spawn(move || substituir(p, &vec![i; 32768]).unwrap());
            }
        });
        let dados = fs::read(&p).unwrap();
        assert_eq!(dados.len(), 32768);
        assert!(dados.iter().all(|&v| v == dados[0]));
        assert_eq!(fs::read_to_string(&antigo).unwrap(), "outro");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_file(antigo).unwrap();
        fs::remove_file(p).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
