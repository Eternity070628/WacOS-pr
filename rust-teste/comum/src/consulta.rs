//! Leituras lentas para páginas e painéis que já têm um temporizador.
//! A interface leva uma referência ao último resultado, sem esperar o produtor.
//! Não há fila nem thread residente por página.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Consulta<T>(Mutex<Estado<T>>);

struct Estado<T> {
    valor: Option<Arc<T>>,
    fim: Option<Instant>,
    lendo: bool,
    descartar: bool,
}

impl<T> Consulta<T> {
    pub const fn nova() -> Self {
        Self(Mutex::new(Estado { valor: None, fim: None, lendo: false, descartar: false }))
    }

    /// Uma resposta iniciada antes da mudança não deve desfazer a ação do usuário.
    pub fn invalidar(&self) {
        let mut e = self.0.lock().unwrap();
        e.fim = None;
        e.descartar = e.lendo;
    }
}

impl<T: PartialEq + Send + Sync + 'static> Consulta<T> {
    /// None do produtor indica falha temporária. Até a próxima tentativa,
    /// mantenha o último valor válido. A notificação roda fora da trava.
    pub fn obter(
        &'static self,
        prazo: Duration,
        ler: impl FnOnce(Option<&T>) -> Option<T> + Send + 'static,
        avisar: impl FnOnce() + Send + 'static,
    ) -> Option<Arc<T>> {
        let anterior = {
            let mut e = self.0.lock().unwrap();
            if e.lendo || e.fim.is_some_and(|t| t.elapsed() < prazo) {
                return e.valor.clone();
            }
            e.lendo = true;
            e.valor.clone()
        };
        let base = anterior.clone();
        let mut tarefa = Tarefa { consulta: self, concluida: false };
        let _ = std::thread::Builder::new().spawn(move || {
            let novo = ler(base.as_deref());
            let mudou = novo.as_ref().is_some_and(|v| Some(v) != base.as_deref());
            if tarefa.publicar(novo, mudou) {
                avisar();
            }
        });
        anterior
    }
}

// Libera a próxima tentativa também se o SO não conseguir criar a thread.
struct Tarefa<T: 'static> {
    consulta: &'static Consulta<T>,
    concluida: bool,
}

impl<T> Tarefa<T> {
    fn publicar(&mut self, novo: Option<T>, mudou: bool) -> bool {
        let mut e = self.consulta.0.lock().unwrap();
        self.concluida = true;
        e.lendo = false;
        if std::mem::take(&mut e.descartar) {
            return true;
        }
        e.fim = Some(Instant::now());
        if mudou {
            e.valor = novo.map(Arc::new);
        }
        mudou
    }
}

impl<T> Drop for Tarefa<T> {
    fn drop(&mut self) {
        if !self.concluida {
            self.publicar(None, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    const PRAZO: Duration = Duration::from_secs(10);

    #[test]
    fn resultado_igual_ou_falha_nao_refaz_a_pagina() {
        static C: Consulta<i32> = Consulta::nova();
        let (tx, rx) = channel();
        C.obter(PRAZO, |_| Some(10), move || tx.send(()).unwrap());
        rx.recv_timeout(PRAZO).unwrap();
        for resultado in [Some(10), None] {
            C.invalidar();
            let (tx, rx) = channel();
            C.obter(PRAZO, move |_| resultado, move || tx.send(()).unwrap());
            assert_eq!(rx.recv_timeout(PRAZO), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
            assert_eq!(*C.obter(PRAZO, |_| panic!("não deve consultar"), || {}).unwrap(), 10);
        }
    }

    #[test]
    fn leitura_bloqueada_nao_enfileira_outra_nem_bloqueia_a_pintura() {
        static C: Consulta<i32> = Consulta::nova();
        let (tx, rx) = channel();
        let (fim, pronto) = channel();
        assert!(C.obter(PRAZO, move |_| rx.recv_timeout(PRAZO).ok(), move || fim.send(()).unwrap()).is_none());
        for _ in 0..50 {
            assert!(C.obter(PRAZO, |_| panic!("duplicada"), || {}).is_none());
        }
        tx.send(7).unwrap();
        pronto.recv_timeout(PRAZO).unwrap();
        let v = C.obter(PRAZO, |_| panic!("ainda válido"), || {}).unwrap();
        assert_eq!(*v, 7);
        let (tx, rx) = channel();
        let (fim, pronto) = channel();
        C.invalidar();
        let antigo = C.obter(PRAZO, move |_| rx.recv_timeout(PRAZO).ok(), move || fim.send(()).unwrap()).unwrap();
        assert!(Arc::ptr_eq(&v, &antigo));
        C.invalidar();
        tx.send(9).unwrap();
        pronto.recv_timeout(PRAZO).unwrap();
        let (fim, pronto) = channel();
        let v = C.obter(PRAZO, |v| v.map(|n| n + 1), move || fim.send(()).unwrap()).unwrap();
        assert_eq!(*v, 7);
        pronto.recv_timeout(PRAZO).unwrap();
        assert_eq!(*C.obter(PRAZO, |_| None, || {}).unwrap(), 8);
    }
}
