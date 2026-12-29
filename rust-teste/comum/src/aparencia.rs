//! Uma leitura dos ajustes visuais por processo. Menus, cores e botões passam a
//! ver a mesma versão, mesmo quando o arquivo é trocado entre duas pinturas.
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::{Mutex, RwLock, TryLockError};
use std::time::SystemTime;

use crate::{ajustes, semaforo::Estado};
use windows::Win32::System::SystemInformation::GetTickCount64;

#[derive(Clone, Copy, Default)]
pub(crate) struct Aparencia {
    pub tema: Estado,
    pub direita: bool,
    pub destaque: &'static str,
    pub sem_tinta: bool,
}

impl Aparencia {
    fn ler(m: &BTreeMap<String, String>) -> Self {
        let ativo = |k| ajustes::valor(m, k, "").starts_with('1');
        let liquid = ativo("liquid_glass");
        let system1 = !liquid && ativo("system1");
        let nome = ajustes::valor(m, "destaque", "azul");
        Self {
            tema: Estado {
                grafite: nome.starts_with("grafite"),
                aqua: liquid && ativo("golden_gate"),
                liquid,
                leopard: !liquid && !system1 && ativo("leopard"),
                system1,
            },
            direita: ativo("semaforos_direita"),
            destaque: ajustes::DESTAQUES.iter().find(|d| d.0 == nome).map_or("azul", |d| d.0),
            sem_tinta: ajustes::valor(m, "tingir_janelas", "1") == "0",
        }
    }
}

type Versao = (SystemTime, u64);

#[derive(Clone, Copy, Default)]
struct Leitura {
    dados: Aparencia,
    versao: Option<Versao>,
    verificado: Option<u64>,
}

impl Leitura {
    fn recente(self, agora: u64) -> bool {
        // Zero e os tiques pares são válidos. Arredondar para cima fazia o
        // wrapping_sub estourar a cada consulta dentro do mesmo tique.
        self.verificado.is_some_and(|t| agora.saturating_sub(t) < 500)
    }

    fn atualizar(&mut self, caminho: &Path, forcar: bool) -> io::Result<()> {
        let meta = std::fs::metadata(caminho)?;
        let versao = meta.modified().ok().map(|t| (t, meta.len()));
        if !forcar && versao.is_some() && versao == self.versao {
            return Ok(());
        }
        // Só confirmar a versão depois de conseguir ler. Uma falha transitória
        // não deve apagar o tema nem impedir uma nova tentativa no próximo ciclo.
        self.dados = Aparencia::ler(&ajustes::ler(caminho)?);
        self.versao = versao;
        Ok(())
    }
}

#[derive(Default)]
struct Cache {
    atual: RwLock<Leitura>,
    leitura: Mutex<()>,
}

impl Cache {
    fn obter(&self, agora: u64, forcar: bool, caminho: impl FnOnce() -> Option<std::path::PathBuf>) -> Aparencia {
        let ler = || *self.atual.read().unwrap_or_else(|e| e.into_inner());
        let anterior = ler();
        if !forcar && anterior.recente(agora) {
            return anterior.dados;
        }
        // Não prender outras pinturas em E/S. Só a primeira leitura ou o
        // aviso explícito de troca precisam esperar uma recarga em curso.
        let _vez = if forcar || anterior.verificado.is_none() {
            self.leitura.lock().unwrap_or_else(|e| e.into_inner())
        } else {
            match self.leitura.try_lock() {
                Ok(g) => g,
                Err(TryLockError::WouldBlock) => return anterior.dados,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
            }
        };
        let mut nova = ler();
        if !forcar && nova.recente(agora) {
            return nova.dados;
        }
        if let Some(p) = caminho() {
            let _ = nova.atualizar(&p, forcar);
        }
        nova.verificado = Some(agora);
        *self.atual.write().unwrap_or_else(|e| e.into_inner()) = nova;
        nova.dados
    }
}

pub(crate) fn atual(forcar: bool) -> Aparencia {
    static CACHE: std::sync::LazyLock<Cache> = std::sync::LazyLock::new(Cache::default);
    CACHE.obter(unsafe { GetTickCount64() }, forcar, ajustes::caminho_padrao)
}

pub(crate) fn do_arquivo() -> Estado {
    Aparencia::ler(&ajustes::ler_padrao()).tema
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_even_ticks_and_expiry() {
        for t in [0, 1, 128, u32::MAX as u64] {
            let cache = Cache::default();
            cache.obter(t, false, || None);
            for dt in [0, 1, 499] {
                cache.obter(t + dt, false, || panic!("leitura repetida"));
            }
            let mut n = 0;
            cache.obter(t + 500, false, || { n += 1; None });
            cache.obter(t + 500, true, || { n += 1; None });
            assert_eq!(n, 2);
        }
    }

    #[test]
    fn one_snapshot_resolves_conflicting_flags_and_missing_keys() {
        let ler = |s: &str| Aparencia::ler(&ajustes::interpretar(s));
        let a = ler("liquid_glass=1\ngolden_gate=1\nleopard=1\nsystem1=1\ndestaque=grafite\nsemaforos_direita=1\ntingir_janelas=0");
        assert!(a.tema.liquid && a.tema.aqua && a.tema.grafite && a.direita && a.sem_tinta);
        assert!(!a.tema.system1 && !a.tema.leopard);
        assert_eq!(a.destaque, "grafite");
        let b = ler("system1=1\nleopard=1\ngolden_gate=1");
        assert!(b.tema.system1 && !b.tema.leopard && !b.tema.aqua && !b.direita && !b.sem_tinta);
        assert_eq!(b.destaque, "azul");
        assert!(ler("leopard=1").tema.leopard);
    }

    #[test]
    fn failed_read_keeps_last_good_snapshot_and_retries() {
        let dir = std::env::temp_dir().join(format!("wacos-aparencia-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ajustes.txt");
        let cache = Cache::default();
        let get = |t, force| cache.obter(t, force, || Some(p.clone()));
        std::fs::write(&p, "leopard=1").unwrap();
        assert!(get(0, false).tema.leopard);
        std::fs::remove_file(&p).unwrap();
        assert!(get(501, false).tema.leopard);
        std::fs::write(&p, "liquid_glass=1").unwrap();
        assert!(get(1001, false).tema.liquid);
        std::fs::write(&p, "semaforos_direita=1").unwrap();
        let novo = get(1001, true);
        assert!(novo.direita && !novo.tema.liquid);
        std::fs::remove_file(p).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn concurrent_paint_can_use_previous_snapshot_during_refresh() {
        let cache = Cache::default();
        cache.obter(0, false, || None);
        cache.obter(500, false, || {
            cache.obter(500, false, || panic!("duas leituras simultâneas"));
            None
        });
    }
}
