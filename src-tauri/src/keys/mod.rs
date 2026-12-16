//! Motore dei tasti (senza Karabiner): rimappatura per tastiera, tasti F come il Mac,
//! macro e segnalazione dei tasti premuti per l'effetto reattivo.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub mod agent;
#[cfg(target_os = "macos")]
use mac as platform;
#[cfg(target_os = "macos")]
pub use mac::keycode_to_hid;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use self::windows as platform;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::*;
    pub fn apply_remaps(_: &KeyboardConfigs, _: &[Keyboard]) {}
    pub fn start_events(_: Arc<KeyShared>, _: Arc<Shared>) {}
    pub fn permissions() -> Permissions { Permissions::default() }
    pub fn open_privacy(_: &str) {}
}

use crate::devices::{self, Keyboard};
use crate::lighting::Shared;
use crate::store::{KeyboardConfigs, Macro, MacroAction};
use parking_lot::RwLock;
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    /// macOS: Accessibilità (serve per le macro). Windows: sempre true.
    pub accessibility: bool,
    /// macOS: Monitoraggio input (serve per l'effetto reattivo). Windows: sempre true.
    pub input_monitoring: bool,
    /// il motore dei tasti è in funzione
    pub listening: bool,
}

pub struct KeyShared {
    pub configs: RwLock<KeyboardConfigs>,
    pub macros: RwLock<Vec<Macro>>,
    pub keyboards: RwLock<Vec<Keyboard>>,
    pub permissions: RwLock<Permissions>,
    pub dirty: RwLock<bool>,
}

impl KeyShared {
    pub fn new(configs: KeyboardConfigs, macros: Vec<Macro>) -> Arc<KeyShared> {
        Arc::new(KeyShared {
            configs: RwLock::new(configs),
            macros: RwLock::new(macros),
            keyboards: RwLock::new(vec![]),
            permissions: RwLock::new(Permissions::default()),
            dirty: RwLock::new(true),
        })
    }
    /// Da chiamare quando cambia la configurazione dei tasti.
    pub fn mark_dirty(&self) {
        *self.dirty.write() = true;
    }
}

pub fn start(keys: Arc<KeyShared>, light: Arc<Shared>) {
    platform::start_events(keys.clone(), light.clone());
    std::thread::Builder::new()
        .name("emberkeys-keyboards".into())
        .spawn(move || loop {
            // tastiere collegate: se cambiano (o cambia la configurazione) si riapplicano le rimappature
            let orgb = light.status.read().openrgb_keyboards.clone();
            let found = devices::scan(&orgb);
            let changed = *keys.keyboards.read() != found;
            if changed {
                *keys.keyboards.write() = found.clone();
            }
            let dirty = std::mem::replace(&mut *keys.dirty.write(), false);
            if changed || dirty {
                platform::apply_remaps(&keys.configs.read(), &found);
            }
            let mut p = platform::permissions();
            p.listening = keys.permissions.read().listening;
            *keys.permissions.write() = p;
            std::thread::sleep(Duration::from_secs(2));
        })
        .expect("thread tastiere");
}

pub fn open_privacy(which: &str) {
    platform::open_privacy(which)
}

/// Trova la macro che corrisponde a un tasto (lettera o cifra) con i modificatori premuti.
pub fn find_macro(macros: &[Macro], key: &str, ctrl: bool, opt: bool, cmd: bool, shift: bool) -> Option<Macro> {
    macros
        .iter()
        .find(|m| {
            m.enabled
                && !m.value.trim().is_empty()
                && m.key.eq_ignore_ascii_case(key)
                && m.control == ctrl
                && m.option == opt
                && m.command == cmd
                && m.shift == shift
        })
        .cloned()
}

/// Indirizzo del sito con https:// se manca.
pub fn site_url(v: &str) -> String {
    // solo indirizzi web: niente file://, schemi di altre app o testo che inizi con "-"
    let v = v.trim();
    let lower = v.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        v.to_string()
    } else {
        let rest = v.split_once("://").map(|(_, r)| r).unwrap_or(v);
        format!("https://{}", rest.trim_start_matches(['-', '/']))
    }
}

pub fn is_text(m: &Macro) -> bool {
    m.action == MacroAction::Testo
}
