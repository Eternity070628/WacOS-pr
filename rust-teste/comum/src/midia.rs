//! Trabalho em segundo plano das bibliotecas de mídia.

use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};

/// Uma visita por diretório para todas as raízes da mesma biblioteca.
/// Não empilhe chamadas nem mantenha uma enumeração aberta por nível.
#[derive(Default)]
pub struct Pastas(HashSet<PathBuf>);

impl Pastas {
    pub fn visitar(&mut self, raiz: &Path, profundidade: usize, mut item: impl FnMut(&Path, &Metadata)) {
        if raiz.as_os_str().is_empty() {
            return;
        }
        let mut pendentes = vec![(raiz.to_owned(), profundidade)];
        while let Some((dir, n)) = pendentes.pop() {
            if self.0.contains(&dir) {
                continue;
            }
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            self.0.insert(dir);
            for e in rd.flatten() {
                let Ok(md) = e.metadata() else { continue };
                let at = md.file_attributes();
                if at & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0 || e.file_name().as_encoded_bytes().first() == Some(&b'.') {
                    continue;
                }
                // DirEntry::metadata não segue links. Não percorra links de
                // diretório, mas mantenha pastas locais de provedores de nuvem.
                if md.file_type().is_symlink() {
                    continue;
                }
                if md.is_dir() {
                    if n > 0 {
                        pendentes.push((e.path(), n - 1));
                    }
                } else if md.is_file() {
                    item(&e.path(), &md);
                }
            }
        }
    }
}

/// As células visíveis mais recentes têm prioridade. Encerrar a janela
/// descarta pedidos que ainda não começaram e acorda todos os consumidores.
#[derive(Clone, Default)]
pub struct Miniaturas(Arc<(Mutex<Estado>, Condvar)>);

#[derive(Default)]
struct Estado {
    pedidos: Vec<String>,
    encerrada: bool,
}

impl Miniaturas {
    pub fn pedir(&self, path: &str) {
        let (m, cv) = &*self.0;
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        if !s.encerrada && !path.is_empty() {
            s.pedidos.push(path.to_owned());
            cv.notify_one();
        }
    }

    pub fn proxima(&self) -> Option<String> {
        let (m, cv) = &*self.0;
        let s = m.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = cv.wait_while(s, |s| !s.encerrada && s.pedidos.is_empty()).unwrap_or_else(|e| e.into_inner());
        s.pedidos.pop()
    }

    pub fn encerrar(&self) {
        let (m, cv) = &*self.0;
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        s.encerrada = true;
        s.pedidos.clear();
        cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raizes_vazias_sobrepostas_e_com_prefixos_iguais() {
        let root = std::env::temp_dir().join(format!("wacos-media-{}", std::process::id()));
        fs::create_dir_all(root.join("Fotos/sub")).unwrap();
        fs::create_dir(root.join("Fotos2")).unwrap();
        for p in ["Fotos/a", "Fotos/sub/b", "Fotos2/c", "Fotos/.ignorar"] {
            fs::write(root.join(p), []).unwrap();
        }
        let mut pastas = Pastas::default();
        let mut v = Vec::new();
        for p in ["", "Fotos", "Fotos/sub", "Fotos2"] {
            let dir = if p.is_empty() { PathBuf::new() } else { root.join(p) };
            pastas.visitar(&dir, 6, |p, _| v.push(p.file_name().unwrap().to_string_lossy().into_owned()));
        }
        v.sort();
        assert_eq!(v, ["a", "b", "c"]);
        let mut count = 0;
        Pastas::default().visitar(&root.join("Fotos"), 0, |_, _| count += 1);
        assert_eq!(count, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn miniaturas_prioridade_e_encerramento() {
        let q = Miniaturas::default();
        q.pedir("a");
        q.pedir("b");
        assert_eq!(q.proxima().as_deref(), Some("b"));
        q.encerrar();
        q.pedir("c");
        assert_eq!(q.proxima(), None);

        let q = Miniaturas::default();
        let joins: Vec<_> = (0..2)
            .map(|_| {
                let worker = q.clone();
                std::thread::spawn(move || worker.proxima())
            })
            .collect();
        q.encerrar();
        for j in joins {
            assert!(j.join().unwrap().is_none());
        }
    }
}
