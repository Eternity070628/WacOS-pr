//! Uma consulta para a página Wi-Fi, o contador e a subpágina Redes Conhecidas.
//! Só a construção da página pode pedir atualização. A pintura não chama o WLAN.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use comum::consulta::Consulta;
use comum::wifi::{Cliente, Rede};
use comum::windows::core::GUID;
use comum::windows::Win32::Foundation::ERROR_ACCESS_DENIED;
use comum::windows::Win32::NetworkManagement::WiFi::wlan_interface_state_connected;
use comum::windows::Win32::System::SystemInformation::GetTickCount;

#[derive(Default, PartialEq)]
pub struct Wifi {
    pub placa: Option<GUID>,
    pub atual: String,
    pub redes: Vec<Rede>,
    pub perfis: Option<Vec<String>>,
    vazias: u8,
}

static WIFI: Consulta<Wifi> = Consulta::nova();

pub fn invalidar() {
    WIFI.invalidar();
}

pub fn obter() -> Option<Arc<Wifi>> {
    if crate::indexando_busca() {
        return None;
    }
    if crate::modo_foto() {
        return Some(Arc::new(Wifi { placa: Some(GUID::zeroed()), atual: "Home".into(), perfis: Some(vec!["Home".into()]), ..Default::default() }));
    }
    WIFI.obter(Duration::from_secs(2), ler, crate::rebuild)
}

fn ler(anterior: Option<&Wifi>) -> Option<Wifi> {
    static LAST_SCAN: AtomicU32 = AtomicU32::new(0);
    let Some(wlan) = Cliente::abrir() else {
        return anterior.is_none().then(Wifi::default);
    };
    let Some(info) = wlan.interfaces()?.into_iter().next() else { return Some(Wifi::default()) };
    let g = info.InterfaceGuid;
    let mut w = Wifi { placa: Some(g), perfis: wlan.perfis(&g), ..Default::default() };
    if info.isState == wlan_interface_state_connected {
        w.atual = wlan.conexao(&g).ok().flatten().map(|c| c.0).unwrap_or_default();
    }

    let resultado = wlan.redes(&g, &mut w.redes);
    let now = unsafe { GetTickCount() };
    if now.wrapping_sub(LAST_SCAN.load(Ordering::Relaxed)) > 15000 {
        LAST_SCAN.store(now, Ordering::Relaxed);
        wlan.varrer(&g);
    }
    Rede::unificar(&mut w.redes);
    if resultado != Err(ERROR_ACCESS_DENIED.0) {
        w.estabilizar(anterior);
    }
    w.redes.sort_by_key(|n| std::cmp::Reverse(n.signal));
    Some(w)
}

impl Wifi {
    // Alguns drivers esvaziam a lista durante a varredura. Preserve até três
    // leituras da mesma placa, sem reutilizar o estado antigo da conexão.
    fn estabilizar(&mut self, anterior: Option<&Wifi>) {
        let Some(a) = anterior else { return };
        if self.placa != a.placa || a.vazias >= 3 || self.redes.iter().any(|n| !n.connected) {
            return;
        }
        if a.redes.iter().any(|n| !n.connected) {
            self.vazias = a.vazias + 1;
            if let Some(ativa) = self.redes.first() {
                let atual = ativa.ssid.clone();
                self.redes.extend(a.redes.iter().filter(|n| n.ssid != atual).map(|n| Rede { connected: false, ..n.clone() }));
            } else {
                self.redes.extend(a.redes.iter().map(|n| Rede { connected: n.ssid == self.atual, ..n.clone() }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indice_de_busca_nao_precisa_do_servico_de_wifi() {
        crate::montar_indice(|| {
            assert!(obter().is_none());
            assert_eq!(crate::sistema::radio_state(crate::sistema::RADIO_WIFI), -2);
            let pagina = crate::paginas::wifi();
            assert!(!pagina.groups.is_empty());
        });
    }

    #[test]
    fn lista_vazia_tem_limite_e_nao_mistura_placas() {
        let g = GUID::from_u128(1);
        let mut w = Wifi { placa: Some(g), ..Default::default() };
        w.redes.push(Rede {
            ssid: "Home".into(),
            adapter: g,
            signal: 90,
            secure: true,
            known: true,
            connected: false,
            auth: 0,
            profile: "Home".into(),
        });
        let mut outra = Wifi { placa: Some(GUID::from_u128(2)), ..Default::default() };
        outra.estabilizar(Some(&w));
        assert!(outra.redes.is_empty());
        let mut mudou = Wifi { placa: Some(g), atual: "Home".into(), ..Default::default() };
        mudou.estabilizar(Some(&w));
        assert!(mudou.redes[0].connected);
        for i in 1..=4 {
            let mut nova = Wifi { placa: Some(g), ..Default::default() };
            nova.estabilizar(Some(&w));
            assert_eq!(nova.redes.len(), usize::from(i <= 3));
            w = nova;
        }
    }
}
