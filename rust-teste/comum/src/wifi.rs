//! Leitura do Native Wi-Fi compartilhada pela barra, pela Central e pelos Ajustes.
//! Abra um cliente por leitura, fora da interface. Nenhum ponteiro do serviço
//! nem handle da thread de trabalho vai para o desenho de uma página.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows::core::GUID;
use windows::Win32::Foundation::{ERROR_INVALID_DATA, HANDLE};
use windows::Win32::NetworkManagement::WiFi::*;

pub struct Cliente(HANDLE);

impl Drop for Cliente {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

struct Memoria(*mut c_void);

impl Drop for Memoria {
    fn drop(&mut self) {
        unsafe { WlanFreeMemory(self.0) };
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rede {
    pub ssid: String,
    pub adapter: GUID,
    pub signal: u32,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
    pub auth: i32,
    pub profile: String,
}

fn nome(s: &DOT11_SSID) -> String {
    let n = (s.uSSIDLength as usize).min(s.ucSSID.len());
    String::from_utf8_lossy(&s.ucSSID[..n]).into_owned()
}

impl Rede {
    fn ler(adapter: GUID, nw: &WLAN_AVAILABLE_NETWORK) -> Option<Self> {
        let ssid = nome(&nw.dot11Ssid);
        if ssid.is_empty() {
            return None;
        }
        let known = nw.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
        Some(Self {
            ssid,
            adapter,
            signal: nw.wlanSignalQuality,
            secure: nw.bSecurityEnabled.as_bool(),
            known,
            connected: nw.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
            auth: nw.dot11DefaultAuthAlgorithm.0,
            profile: if known { crate::from_w(&nw.strProfileName) } else { String::new() },
        })
    }

    /// Não misture o perfil, a segurança e a placa de entradas distintas
    /// quando o mesmo nome aparece mais de uma vez.
    pub fn unificar(lista: &mut Vec<Rede>) {
        let prioridade = |r: &Rede| (r.connected, r.known, r.secure, r.signal);
        lista.sort_by(|a, b| a.ssid.cmp(&b.ssid).then_with(|| prioridade(b).cmp(&prioridade(a))));
        lista.dedup_by(|a, b| a.ssid == b.ssid);
    }
}

impl Cliente {
    pub fn abrir() -> Option<Self> {
        let (mut ver, mut h) = (0, HANDLE::default());
        let rc = unsafe { WlanOpenHandle(2, None, &mut ver, &mut h) };
        (rc == 0).then(|| Self(h))
    }

    pub fn interfaces(&self) -> Option<Vec<WLAN_INTERFACE_INFO>> {
        unsafe {
            let mut list = null_mut();
            if WlanEnumInterfaces(self.0, None, &mut list) != 0 || list.is_null() {
                return None;
            }
            let _mem = Memoria(list.cast());
            let base = std::ptr::addr_of!((*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
            Some(std::slice::from_raw_parts(base, (*list).dwNumberOfItems as usize).to_vec())
        }
    }

    // SAFETY: tipo e opcode devem corresponder na tabela de WlanQueryInterface.
    unsafe fn consultar<T: Copy>(&self, g: &GUID, op: WLAN_INTF_OPCODE) -> Result<T, u32> {
        let (mut n, mut p) = (0, null_mut());
        let rc = WlanQueryInterface(self.0, g, op, None, &mut n, &mut p, None);
        if rc != 0 {
            return Err(rc);
        }
        if p.is_null() {
            return Err(ERROR_INVALID_DATA.0);
        }
        let _mem = Memoria(p);
        if (n as usize) < std::mem::size_of::<T>() {
            return Err(ERROR_INVALID_DATA.0);
        }
        Ok(p.cast::<T>().read())
    }

    pub fn radio(&self, g: &GUID) -> Option<bool> {
        let r: WLAN_RADIO_STATE = unsafe { self.consultar(g, wlan_intf_opcode_radio_state).ok()? };
        let n = (r.dwNumberOfPhys as usize).min(r.PhyRadioState.len());
        (n > 0).then(|| {
            r.PhyRadioState[..n]
                .iter()
                .any(|p| p.dot11SoftwareRadioState == dot11_radio_state_on && p.dot11HardwareRadioState == dot11_radio_state_on)
        })
    }

    pub fn conexao(&self, g: &GUID) -> Result<Option<(String, u32)>, u32> {
        let c: WLAN_CONNECTION_ATTRIBUTES = unsafe { self.consultar(g, wlan_intf_opcode_current_connection)? };
        let a = c.wlanAssociationAttributes;
        Ok((c.isState == wlan_interface_state_connected).then(|| (nome(&a.dot11Ssid), a.wlanSignalQuality)))
    }

    pub fn perfis(&self, g: &GUID) -> Option<Vec<String>> {
        unsafe {
            let mut list = null_mut();
            if WlanGetProfileList(self.0, g, None, &mut list) != 0 || list.is_null() {
                return None;
            }
            let _mem = Memoria(list.cast());
            let base = std::ptr::addr_of!((*list).ProfileInfo).cast::<WLAN_PROFILE_INFO>();
            let perfis = std::slice::from_raw_parts(base, (*list).dwNumberOfItems as usize);
            Some(perfis.iter().map(|p| crate::from_w(&p.strProfileName)).collect())
        }
    }

    pub fn redes(&self, g: &GUID, lista: &mut Vec<Rede>) -> Result<(), u32> {
        unsafe {
            let mut p = null_mut();
            let rc = WlanGetAvailableNetworkList(self.0, g, 0, None, &mut p);
            if rc != 0 {
                return Err(rc);
            }
            if p.is_null() {
                return Err(ERROR_INVALID_DATA.0);
            }
            let _mem = Memoria(p.cast());
            let base = std::ptr::addr_of!((*p).Network).cast::<WLAN_AVAILABLE_NETWORK>();
            let redes = std::slice::from_raw_parts(base, (*p).dwNumberOfItems as usize);
            lista.extend(redes.iter().filter_map(|nw| Rede::ler(*g, nw)));
            Ok(())
        }
    }

    /// Leia primeiro o cache do driver. Durante uma varredura ele pode vir vazio.
    pub fn varrer(&self, g: &GUID) {
        unsafe { WlanScan(self.0, g, None, None, None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssid_vazio_invalido_ou_com_tamanho_excessivo() {
        let mut nw = WLAN_AVAILABLE_NETWORK::default();
        assert!(Rede::ler(GUID::zeroed(), &nw).is_none());
        nw.dot11Ssid = DOT11_SSID { uSSIDLength: 1000, ucSSID: [b'a'; 32] };
        assert_eq!(nome(&nw.dot11Ssid), "a".repeat(32));
        nw.dot11Ssid.ucSSID[0] = 0xff;
        nw.dot11Ssid.uSSIDLength = 2;
        assert_eq!(nome(&nw.dot11Ssid), "�a");
    }

    #[test]
    fn rede_escolhida_mantem_perfil_e_placa_da_mesma_entrada() {
        let mut nw = WLAN_AVAILABLE_NETWORK::default();
        nw.dot11Ssid = DOT11_SSID { uSSIDLength: 4, ucSSID: [b'w'; 32] };
        nw.wlanSignalQuality = 90;
        let forte = Rede::ler(GUID::zeroed(), &nw).unwrap();
        nw.dwFlags = WLAN_AVAILABLE_NETWORK_HAS_PROFILE;
        nw.wlanSignalQuality = 10;
        nw.strProfileName[0] = b'A' as u16;
        let salva = Rede::ler(GUID::from_u128(1), &nw).unwrap();
        assert_eq!(salva.profile, "A");
        for par in [[forte.clone(), salva.clone()], [salva.clone(), forte.clone()]] {
            let mut lista = Vec::from(par);
            Rede::unificar(&mut lista);
            assert_eq!(lista, [salva.clone()]);
            let ligada = Rede { connected: true, ..forte.clone() };
            lista.push(ligada.clone());
            Rede::unificar(&mut lista);
            assert_eq!(lista, [ligada]);
        }
    }
}
