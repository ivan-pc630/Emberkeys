//! Salvataggio su disco: impostazioni, profili, macro e configurazione dei tasti.
//! macOS: ~/Library/Application Support/Emberkeys   Windows: %APPDATA%\Emberkeys

use crate::model::{LightSettings, Rgb, LAYOUT};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("Emberkeys");
    // l'app prima si chiamava Keylight: si riprendono impostazioni, profili e macro
    let old = base.join("Keylight");
    if !d.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &d);
    }
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    let s = std::fs::read_to_string(dir().join(name)).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn save<T: Serialize>(name: &str, v: &T) {
    if let Ok(s) = serde_json::to_string_pretty(v) {
        let tmp = dir().join(format!("{name}.tmp"));
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, dir().join(name));
        }
    }
}

/// Le versioni precedenti salvavano i colori "per tasto" con il numero del LED:
/// li converte nel nome del tasto.
pub fn migrate(mut s: LightSettings) -> LightSettings {
    let mut out: HashMap<String, Rgb> = HashMap::new();
    for (k, v) in s.per_key.drain() {
        if let Ok(led) = k.parse::<usize>() {
            if let Some(key) = LAYOUT.iter().find(|d| d.hyperx.contains(&led)) {
                out.insert(key.id.to_string(), v);
            }
        } else {
            out.insert(k, v);
        }
    }
    s.per_key = out;
    s
}

pub fn load_settings() -> LightSettings {
    load::<LightSettings>("current.json").map(migrate).unwrap_or_default()
}

pub fn load_profiles() -> BTreeMap<String, LightSettings> {
    if let Some(p) = load::<BTreeMap<String, LightSettings>>("profiles.json") {
        return p.into_iter().map(|(k, v)| (k, migrate(v))).collect();
    }
    let mut p = BTreeMap::new();
    let mut a = LightSettings::default();
    a.effect = crate::model::Effect::Onda;
    p.insert("Arcobaleno".into(), a);
    let mut t = LightSettings::default();
    t.effect = crate::model::Effect::Gradiente;
    t.color1 = Rgb::hex(0xFF3D00);
    t.color2 = Rgb::hex(0xC51DFF);
    p.insert("Tramonto".into(), t);
    let mut n = LightSettings::default();
    n.effect = crate::model::Effect::Respiro;
    n.color1 = Rgb::hex(0x2E5BFF);
    n.speed = 0.6;
    n.brightness = 0.5;
    p.insert("Notte".into(), n);
    save("profiles.json", &p);
    p
}

// ---------- macro ----------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum MacroAction {
    Testo,
    App,
    Sito,
}

fn d_true() -> bool { true }
fn d_name() -> String { "Nuova macro".into() }
fn d_key() -> String { "1".into() }
fn d_action() -> MacroAction { MacroAction::Testo }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Macro {
    #[serde(default = "new_id")]
    pub id: String,
    #[serde(default = "d_name")]
    pub name: String,
    #[serde(default = "d_true")]
    pub control: bool,
    #[serde(default = "d_true")]
    pub option: bool,
    #[serde(default)]
    pub command: bool,
    #[serde(default)]
    pub shift: bool,
    /// tasto: "a".."z", "0".."9"
    #[serde(default = "d_key")]
    pub key: String,
    #[serde(default = "d_action")]
    pub action: MacroAction,
    #[serde(default)]
    pub value: String,
    #[serde(default = "d_true")]
    pub enabled: bool,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn load_macros() -> Vec<Macro> {
    load("macros.json").unwrap_or_default()
}

// ---------- configurazione dei tasti per ogni tastiera ----------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardConfig {
    /// Alt e Windows si scambiano, così ⌘ sta accanto allo spazio come sul Mac
    #[serde(default)]
    pub mac_modifiers: bool,
    /// FN+1…= diventano luminosità, Mission Control, Spotlight, musica e volume
    #[serde(default)]
    pub mac_function_keys: bool,
    /// Ctrl destro diventa il tasto < > delle tastiere europee
    #[serde(default)]
    pub iso_key_on_right_control: bool,
    /// il tasto Menu diventa Opzione destro (Alt Gr su Windows)
    #[serde(default)]
    pub menu_as_option: bool,
}

/// chiave: "vid:pid" in esadecimale, es. "03f0:0c8e"
pub type KeyboardConfigs = BTreeMap<String, KeyboardConfig>;

pub fn load_keyboard_configs() -> KeyboardConfigs {
    if let Some(c) = load::<KeyboardConfigs>("keyboards.json") {
        return c;
    }
    // la HyperX era già configurata come il Mac (prima con Karabiner)
    let mut c = KeyboardConfigs::new();
    c.insert(
        "03f0:0c8e".into(),
        KeyboardConfig { mac_modifiers: true, mac_function_keys: true, iso_key_on_right_control: true, menu_as_option: true },
    );
    c
}

// ---------- impostazioni generali ----------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct General {
    /// avvia l'OpenRGB incluso per le tastiere RGB di altre marche
    #[serde(default = "d_true")]
    pub openrgb_builtin: bool,
    /// macOS: servizio che riapplica i tasti Mac anche con Emberkeys chiusa
    #[serde(default)]
    pub keep_mac_keys: bool,
}

impl Default for General {
    fn default() -> Self {
        General { openrgb_builtin: true, keep_mac_keys: false }
    }
}

pub fn load_general() -> General {
    load("general.json").unwrap_or_default()
}

/// Registro diagnostico (Emberkeys.log nella cartella dei dati), utile per segnalare problemi.
pub fn log(msg: &str) {
    use std::io::Write;
    let p = dir().join("emberkeys.log");
    if std::fs::metadata(&p).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{t}] {msg}");
    }
}
