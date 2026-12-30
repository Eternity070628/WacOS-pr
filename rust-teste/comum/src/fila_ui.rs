//! Chamadas de volta para a janela. O Windows transporta apenas um aviso.
//! O processo mantém a posse das tarefas, inclusive se a janela fechar antes do despacho.

use std::collections::VecDeque;
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub type Tarefa = Box<dyn FnOnce() + Send>;

struct Estado {
    janela: isize,
    fila: VecDeque<Tarefa>,
}

pub struct FilaUi {
    mensagem: u32,
    estado: Mutex<Estado>,
}

impl FilaUi {
    pub const fn nova(mensagem: u32) -> Self {
        Self { mensagem, estado: Mutex::new(Estado { janela: 0, fila: VecDeque::new() }) }
    }

    /// HWND nulo desliga o produtor e cancela as tarefas restantes.
    pub fn conectar(&self, janela: HWND) {
        let pendentes = {
            let mut estado = self.estado.lock().unwrap();
            estado.janela = janela.0 as isize;
            std::mem::take(&mut estado.fila)
        };
        // Destrutores de capturas também podem chamar a interface.
        drop(pendentes);
    }

    pub fn postar(&self, tarefa: Tarefa) {
        self.enviar(tarefa, |h| unsafe { PostMessageW(h, self.mensagem, WPARAM(0), LPARAM(0)).is_ok() });
    }

    fn enviar(&self, tarefa: Tarefa, avisar: impl FnOnce(HWND) -> bool) {
        // PostMessage é assíncrono. Mantenha a ordem entre produtores e
        // entre as tarefas e as demais mensagens (inclusive em laços modais).
        let mut estado = self.estado.lock().unwrap();
        if estado.janela != 0 && avisar(HWND(estado.janela as *mut _)) {
            estado.fila.push_back(tarefa);
        }
    }

    pub fn executar_uma(&self) {
        let tarefa = self.estado.lock().unwrap().fila.pop_front();
        if let Some(f) = tarefa {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn respeita_a_ordem_e_aceita_postagem_dentro_da_tarefa() {
        let fila = Arc::new(FilaUi::nova(1));
        fila.conectar(HWND(std::ptr::dangling_mut::<u8>().cast()));
        let saida = Arc::new(Mutex::new(Vec::new()));
        let adicionar = |i| -> Tarefa {
            let saida = saida.clone();
            Box::new(move || saida.lock().unwrap().push(i))
        };
        let (um, tres, outra) = (adicionar(1), adicionar(3), fila.clone());
        fila.enviar(
            Box::new(move || {
                um();
                outra.enviar(tres, |_| true);
            }),
            |_| true,
        );
        fila.enviar(adicionar(2), |_| true);
        fila.executar_uma();
        assert_eq!(*saida.lock().unwrap(), [1]);
        for _ in 0..3 {
            fila.executar_uma();
        }
        assert_eq!(*saida.lock().unwrap(), [1, 2, 3]);
    }

    #[test]
    fn falha_ou_fechamento_libera_todas_as_capturas_sem_executar() {
        let fila = FilaUi::nova(1);
        let vivo = Arc::new(());
        let tarefa = || -> Tarefa {
            let guarda = vivo.clone();
            Box::new(move || {
                drop(guarda);
                panic!("cancelada")
            })
        };
        fila.enviar(tarefa(), |_| unreachable!());
        fila.conectar(HWND(std::ptr::dangling_mut::<u8>().cast()));
        fila.enviar(tarefa(), |_| false);
        assert_eq!(Arc::strong_count(&vivo), 1);
        fila.enviar(tarefa(), |_| true);
        assert_eq!(Arc::strong_count(&vivo), 2);
        fila.conectar(HWND::default());
        assert_eq!(Arc::strong_count(&vivo), 1);
        fila.executar_uma();
    }
}
