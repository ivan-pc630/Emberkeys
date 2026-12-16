//! Luci del mouse Trust GXT 164 Sikanda (21726).
//! Protocollo: docs/trust-gxt164-protocol.md.
//!
//! Ogni scrittura finisce nella memoria permanente del mouse (~100 ms, contro 0,4 ms di una
//! lettura). Per questo il mouse non riceve mai fotogrammi: si scrive solo quando la scelta
//! cambia davvero, dopo averla lasciata assestare, e l'animazione la fa il mouse da solo.
//! È anche il motivo per cui le luci restano con Emberkeys chiusa.

use crate::lighting::Shared;
use crate::model::{Effect, LightSettings, Rgb};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const NAME: &str = "Trust GXT 164 Sikanda";
const VID: u16 = 0x145F;
const PID: u16 = 0x020D;
/// Il programma Trust accetta solo questa famiglia di firmware: facciamo lo stesso.
const FIRMWARE: &str = "SST-ZMA-V1.0.3.";

pub fn is_mouse(vid: u16, pid: u16) -> bool {
    (vid, pid) == (VID, PID)
}

// ---------- impostazioni ----------

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MouseEffect {
    Fisso,
    Respiro,
    CambioColore,
    Spento,
}

/// Con due colori sulla tastiera, quello che prende il mouse (che ne mostra uno alla volta).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LinkColor {
    #[default]
    Primo,
    Secondo,
    Intermedio,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouseSettings {
    /// segue colori ed effetto della tastiera
    pub linked: bool,
    #[serde(default)]
    pub link_color: LinkColor,
    pub effect: MouseEffect,
    pub color: Rgb,
    /// 1 = bassa, 2 = media, 3 = alta
    pub level: u8,
    /// 1 = lenta, 2 = media, 3 = veloce
    pub speed: u8,
}

/// Le luci come le conserva il mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Light {
    rgb: [u8; 3],
    effect: MouseEffect,
    level: u8,
    speed: u8,
}

impl Light {
    fn to_bytes(self) -> [u8; 10] {
        let mode = match self.effect {
            MouseEffect::Spento => 0,
            MouseEffect::Fisso => 1,
            MouseEffect::Respiro => 2,
            MouseEffect::CambioColore => 3,
        };
        // velocità al contrario: 5 = lenta, 3 = media, 1 = veloce
        let speed = 7 - 2 * self.speed.clamp(1, 3);
        [self.rgb[0], self.rgb[1], self.rgb[2], mode, 0, self.level.clamp(1, 3), speed, 0, 0, 0]
    }
    fn from_bytes(b: &[u8]) -> Option<Light> {
        if b.len() < 7 {
            return None;
        }
        Some(Light {
            rgb: [b[0], b[1], b[2]],
            effect: match b[3] {
                0 => MouseEffect::Spento,
                1 => MouseEffect::Fisso,
                2 => MouseEffect::Respiro,
                3 => MouseEffect::CambioColore,
                _ => return None,
            },
            level: b[5].clamp(1, 3),
            speed: match b[6] {
                0..=1 => 3,
                2..=3 => 2,
                _ => 1,
            },
        })
    }
    fn settings(self, linked: bool, link_color: LinkColor) -> MouseSettings {
        let [r, g, b] = self.rgb;
        let color = Rgb::hex((r as u32) << 16 | (g as u32) << 8 | b as u32);
        MouseSettings { linked, link_color, effect: self.effect, color, level: self.level, speed: self.speed }
    }
}

impl MouseSettings {
    fn light(&self) -> Light {
        Light { rgb: self.color.bytes(), effect: self.effect, level: self.level.clamp(1, 3), speed: self.speed.clamp(1, 3) }
    }
}

/// Le luci del mouse più vicine a quelle della tastiera. Il mouse ha un solo colore per volta
/// e tre effetti suoi: gradiente e pulsazione diventano un respiro con il colore scelto.
/// None = luci personalizzate spente, il mouse resta com'è.
fn mirror(s: &LightSettings, pick: LinkColor) -> Option<Light> {
    if !s.enabled {
        return None;
    }
    let two = match pick {
        LinkColor::Primo => s.color1,
        LinkColor::Secondo => s.color2,
        LinkColor::Intermedio => s.color1.mix(s.color2, 0.5),
    };
    let (effect, color) = match s.effect {
        Effect::Statico => (MouseEffect::Fisso, s.color1),
        Effect::PerTasto => (MouseEffect::Fisso, per_key_color(s)),
        Effect::Gradiente if !s.animated_gradient => (MouseEffect::Fisso, two),
        Effect::Respiro => (MouseEffect::Respiro, s.color1),
        Effect::Gradiente | Effect::Pulsazione => (MouseEffect::Respiro, two),
        Effect::Onda | Effect::Spettro => (MouseEffect::CambioColore, s.color1),
        Effect::Spento => (MouseEffect::Spento, s.color1),
    };
    Some(Light {
        rgb: color.bytes(),
        effect: if s.brightness < 0.02 { MouseEffect::Spento } else { effect },
        level: if s.brightness <= 0.4 { 1 } else if s.brightness <= 0.75 { 2 } else { 3 },
        // senza animazione la velocità non conta: un valore fisso evita scritture inutili
        speed: if matches!(effect, MouseEffect::Fisso | MouseEffect::Spento) { 2 }
            else if s.speed < 0.7 { 1 } else if s.speed < 1.6 { 2 } else { 3 },
    })
}

/// Colore più usato tra i tasti dipinti (una media di colori diversi darebbe un grigio).
fn per_key_color(s: &LightSettings) -> Rgb {
    let mut count: std::collections::BTreeMap<[u8; 3], usize> = Default::default();
    for c in s.per_key.values() {
        *count.entry(c.bytes()).or_default() += 1;
    }
    count.remove(&[0, 0, 0]);
    match count.into_iter().max_by_key(|(_, n)| *n) {
        Some(([r, g, b], _)) => Rgb::hex((r as u32) << 16 | (g as u32) << 8 | b as u32),
        None => s.per_key_base,
    }
}

// ---------- stato condiviso ----------

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouseStatus {
    pub connected: bool,
    pub name: &'static str,
    pub firmware: String,
    /// quello che il mouse sta mostrando (o mostrerà appena finita la scrittura)
    pub shown: Option<MouseSettings>,
    pub busy: bool,
    pub error: Option<String>,
    /// azione di ogni tasto di BUTTONS ("" = impostazione che Emberkeys non conosce)
    pub buttons: Vec<String>,
    /// tasti ancora da scrivere
    pub buttons_pending: usize,
    pub buttons_error: Option<String>,
}

pub struct MouseShared {
    /// None finché non si sceglie qualcosa: un mouse appena collegato non viene toccato
    pub settings: RwLock<Option<MouseSettings>>,
    pub status: RwLock<MouseStatus>,
    /// riprova dopo un errore anche se la scelta non è cambiata
    pub retry: Mutex<bool>,
    /// tasti da scrivere nel mouse: (indice in BUTTONS, azione)
    queue: Mutex<VecDeque<(usize, String)>>,
}

impl MouseShared {
    pub fn new(settings: Option<MouseSettings>) -> Arc<MouseShared> {
        Arc::new(MouseShared {
            settings: RwLock::new(settings),
            status: RwLock::new(MouseStatus { name: NAME, ..Default::default() }),
            retry: Mutex::new(false),
            queue: Mutex::new(VecDeque::new()),
        })
    }
    pub fn set(&self, s: MouseSettings) {
        *self.settings.write() = Some(s);
        *self.retry.lock() = true;
    }
    pub fn set_buttons(&self, list: Vec<(usize, String)>) -> Result<(), String> {
        let known = actions();
        for (i, id) in &list {
            if *i >= BUTTONS.len() {
                return Err("tasto non valido".into());
            }
            let a = known.iter().find(|a| a.id == id).ok_or("azione sconosciuta")?;
            if a.code(*i).is_none() {
                return Err(format!("“{}” è disattivata in Impostazioni di Sistema → Tastiera → Abbreviazioni", a.name));
            }
        }
        let mut q = self.queue.lock();
        for (i, id) in list {
            q.retain(|(j, _)| *j != i); // conta solo l'ultima scelta per ogni tasto
            q.push_back((i, id));
        }
        self.status.write().buttons_pending = q.len();
        Ok(())
    }
    fn target(&self, light: &Shared) -> Option<Light> {
        let s = self.settings.read().clone()?;
        if s.linked { mirror(&light.settings.read(), s.link_color) } else { Some(s.light()) }
    }
}

/// Attesa dopo l'ultima modifica e distanza minima tra due scritture.
const SETTLE: Duration = Duration::from_millis(700);
const WRITE_GAP: Duration = Duration::from_secs(2);

pub fn start(mouse: Arc<MouseShared>, light: Arc<Shared>) {
    std::thread::Builder::new().name("emberkeys-mouse".into()).spawn(move || run(mouse, light)).expect("thread mouse");
}

fn run(mouse: Arc<MouseShared>, light: Arc<Shared>) {
    let mut current: Option<Light> = None; // luci nel mouse, se collegato
    let mut wanted: Option<Light> = None;
    let mut changed = Instant::now();
    let mut last_write: Option<Instant> = None;
    let mut last_poll: Option<Instant> = None;
    let mut failed = false;
    loop {
        std::thread::sleep(Duration::from_millis(150));

        // collegamento: solo letture
        if last_poll.map_or(true, |t| t.elapsed() > Duration::from_secs(2)) {
            last_poll = Some(Instant::now());
            let was = mouse.status.read().connected;
            match if was { read_light() } else { identify().and_then(|fw| {
                mouse.status.write().firmware = fw;
                read_light()
            }) } {
                Ok(l) => {
                    current = Some(l);
                    if !was {
                        failed = false;
                        let b = read_buttons();
                        let mut st = mouse.status.write();
                        st.buttons_error = b.as_ref().err().cloned();
                        st.buttons = b.unwrap_or_default();
                    }
                    mouse.status.write().connected = true;
                }
                Err(e) => {
                    current = None;
                    let mut st = mouse.status.write();
                    st.connected = false;
                    st.error = (e != NOT_FOUND).then_some(e);
                }
            }
        }

        // tasti: una scrittura alla volta, solo su richiesta
        let next = if current.is_some() { mouse.queue.lock().pop_front() } else { None };
        if let Some((i, id)) = next {
            let r = write_button(i, &id);
            let mut q = mouse.queue.lock();
            if let Err(e) = &r {
                crate::store::log(&format!("tasto {} del mouse: {e}", BUTTONS[i].1));
                q.clear();
            }
            let mut st = mouse.status.write();
            if r.is_ok() && i < st.buttons.len() {
                st.buttons[i] = id;
            }
            st.buttons_error = r.err();
            st.buttons_pending = q.len();
            continue;
        }

        let target = mouse.target(&light);
        if target != wanted {
            wanted = target;
            changed = Instant::now();
            failed = false;
        }
        if std::mem::take(&mut *mouse.retry.lock()) {
            failed = false;
        }
        let (linked, pick) = mouse.settings.read().as_ref().map_or_else(Default::default, |s| (s.linked, s.link_color));
        let pending = matches!((current, wanted), (Some(c), Some(w)) if c.to_bytes() != w.to_bytes());
        {
            let mut st = mouse.status.write();
            st.busy = pending && !failed;
            st.shown = current.map(|c| if failed { c } else { wanted.unwrap_or(c) }.settings(linked, pick));
        }
        if !pending || failed || changed.elapsed() < SETTLE || last_write.map_or(false, |t| t.elapsed() < WRITE_GAP) {
            continue;
        }
        let w = wanted.unwrap();
        last_write = Some(Instant::now());
        let result = write_light(w);
        failed = result.is_err(); // niente tentativi a raffica: si riprova alla prossima modifica
        if result.is_ok() {
            current = Some(w);
        } else if let Err(e) = &result {
            crate::store::log(&format!("mouse: {e}"));
        }
        mouse.status.write().error = result.err();
    }
}

// ---------- tasti ----------

/// Tasti programmabili: (proprietà del profilo, nome). Clic sinistro e destro restano come sono.
pub const BUTTONS: [(u16, &str); 11] = [
    (67, "1"), (68, "2"), (69, "3"), (70, "4"), (71, "5"), (72, "6"), (73, "7"), (74, "8"), (65, "DPI +"), (66, "DPI −"),
    (64, "rotella"),
];

const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;
const CMD: u8 = 8; // Windows su PC

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// quello che il tasto fa di fabbrica (numero 1-8, DPI, clic centrale)
    Factory,
    Off,
    /// modificatori e tasto HID
    Keys(u8, u8),
    /// scorciatoia di sistema di macOS: numero, modificatori e tasto predefiniti
    System(u32, u8, u8),
    Media(u16),
    /// funzione del mouse
    Mouse(u8),
}

#[derive(Clone, Debug, Serialize)]
pub struct Action {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    /// false se la scorciatoia è disattivata nelle impostazioni di macOS
    pub available: bool,
    #[serde(skip)]
    kind: Kind,
}

impl Action {
    /// Gli 8 byte da scrivere per il tasto `i` di BUTTONS.
    fn code(&self, i: usize) -> Option<[u8; 8]> {
        let keys = |m: u8, k: u8| [0x02, m, k, 0, 0, 0, 0, 0];
        Some(match self.kind {
            Kind::Factory => match BUTTONS[i].0 {
                64 => [0x01, 0x04, 0, 0, 0, 0, 0, 0],
                65 => [0x01, 0x21, 0, 0, 0, 0, 0, 0],
                66 => [0x01, 0x22, 0, 0, 0, 0, 0, 0],
                p => keys(0, 0x1E + (p - 67) as u8),
            },
            Kind::Off => [0; 8],
            Kind::Mouse(f) => [0x01, f, 0, 0, 0, 0, 0, 0],
            Kind::Keys(m, k) => keys(m, k),
            Kind::System(id, m, k) => {
                let (m, k) = system_shortcut(id, (m, k))?;
                keys(m, k)
            }
            Kind::Media(u) => [0x03, 0x00, u as u8, (u >> 8) as u8, 0, 0, 0, 0],
        })
    }
}

/// Le azioni che un tasto del mouse può fare. Il mouse le esegue da solo, come una tastiera:
/// funzionano anche con Emberkeys chiusa e senza permessi.
pub fn actions() -> Vec<Action> {
    use Kind::*;
    let win = cfg!(windows);
    let k = |mac: Kind, pc: Kind| if win { pc } else { mac };
    let list: Vec<(&str, &str, &str, Kind)> = vec![
        ("fabbrica", "Originale", "", Factory),
        ("nessuna", "Nessuna azione", "", Off),
        ("clicCentrale", "Clic centrale", "", Mouse(0x04)),
        ("schermataPrec", "Schermata precedente", "Trackpad", k(System(79, CTRL, 0x50), Keys(CTRL | CMD, 0x50))),
        ("schermataSucc", "Schermata successiva", "Trackpad", k(System(81, CTRL, 0x4F), Keys(CTRL | CMD, 0x4F))),
        ("missionControl", if win { "Visualizzazione attività" } else { "Mission Control" }, "Trackpad", k(System(32, CTRL, 0x52), Keys(CMD, 0x2B))),
        ("expose", if win { "Cambia finestra" } else { "Finestre dell'app (Exposé)" }, "Trackpad", k(System(33, CTRL, 0x51), Keys(ALT, 0x2B))),
        ("scrivania", "Mostra scrivania", "Trackpad", k(System(36, 0, 0x44), Keys(CMD, 0x07))),
        ("indietro", "Pagina indietro", "Trackpad", k(Keys(CMD, 0x50), Keys(ALT, 0x50))),
        ("avanti", "Pagina avanti", "Trackpad", k(Keys(CMD, 0x4F), Keys(ALT, 0x4F))),
        // + e - del tastierino: uguali con ogni disposizione della tastiera
        ("ingrandisci", "Ingrandisci", "Trackpad", k(Keys(CMD, 0x57), Keys(CTRL, 0x57))),
        ("riduci", "Riduci", "Trackpad", k(Keys(CMD, 0x56), Keys(CTRL, 0x56))),
        ("cerca", if win { "Cerca" } else { "Spotlight" }, "Sistema", k(System(64, CMD, 0x2C), Keys(CMD, 0x16))),
        ("schermo", "Cattura parte dello schermo", "Sistema", k(Keys(CMD | SHIFT, 0x21), Keys(CMD | SHIFT, 0x16))),
        ("blocca", "Blocca lo schermo", "Sistema", k(Keys(CTRL | CMD, 0x14), Keys(CMD, 0x0F))),
        ("copia", "Copia", "Modifica", k(Keys(CMD, 0x06), Keys(CTRL, 0x06))),
        ("incolla", "Incolla", "Modifica", k(Keys(CMD, 0x19), Keys(CTRL, 0x19))),
        ("annulla", "Annulla", "Modifica", k(Keys(CMD, 0x1D), Keys(CTRL, 0x1D))),
        ("schedaPrec", "Scheda precedente", "Finestre e schede", Keys(CTRL | SHIFT, 0x2B)),
        ("schedaSucc", "Scheda successiva", "Finestre e schede", Keys(CTRL, 0x2B)),
        ("nuovaScheda", "Nuova scheda", "Finestre e schede", k(Keys(CMD, 0x17), Keys(CTRL, 0x17))),
        ("chiudi", "Chiudi scheda o finestra", "Finestre e schede", k(Keys(CMD, 0x1A), Keys(CTRL, 0x1A))),
        ("play", "Play / pausa", "Musica", Media(0xCD)),
        ("branoPrec", "Brano precedente", "Musica", Media(0xB6)),
        ("branoSucc", "Brano successivo", "Musica", Media(0xB5)),
        ("volumePiu", "Volume +", "Musica", Media(0xE9)),
        ("volumeMeno", "Volume −", "Musica", Media(0xEA)),
        ("muto", "Muto", "Musica", Media(0xE2)),
    ];
    list.into_iter()
        .map(|(id, name, group, kind)| {
            let mut a = Action { id, name, group, available: true, kind };
            a.available = a.code(0).is_some();
            a
        })
        .collect()
}

/// Scorciatoia scelta in Impostazioni di Sistema → Tastiera → Abbreviazioni.
/// None = disattivata. Se non è mai stata cambiata vale quella predefinita.
#[cfg(target_os = "macos")]
fn system_shortcut(id: u32, default: (u8, u8)) -> Option<(u8, u8)> {
    let read = || -> Option<serde_json::Value> {
        let file = dirs::home_dir()?.join("Library/Preferences/com.apple.symbolichotkeys.plist");
        let out = std::process::Command::new("/usr/bin/plutil")
            .args(["-extract", &format!("AppleSymbolicHotKeys.{id}"), "json", "-o", "-"])
            .arg(file)
            .output()
            .ok()?;
        out.status.success().then(|| serde_json::from_slice(&out.stdout).ok()).flatten()
    };
    match read() {
        Some(v) => parse_shortcut(&v, default),
        None => Some(default),
    }
}

#[cfg(not(target_os = "macos"))]
fn system_shortcut(_: u32, default: (u8, u8)) -> Option<(u8, u8)> {
    Some(default)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_shortcut(v: &serde_json::Value, default: (u8, u8)) -> Option<(u8, u8)> {
    let on = &v["enabled"];
    if on.as_bool() == Some(false) || on.as_i64() == Some(0) {
        return None;
    }
    let p = &v["value"]["parameters"];
    let (Some(code), Some(flags)) = (p[1].as_i64(), p[2].as_i64()) else {
        return Some(default);
    };
    let key = key_from_macos(code)?;
    let mut m = 0;
    for (bit, value) in [(1 << 17, SHIFT), (1 << 18, CTRL), (1 << 19, ALT), (1 << 20, CMD)] {
        if flags & bit != 0 {
            m |= value;
        }
    }
    Some((m, key))
}

/// Codice tasto di macOS -> codice HID, per i tasti usati nelle scorciatoie di sistema.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn key_from_macos(code: i64) -> Option<u8> {
    Some(match code {
        123 => 0x50, 124 => 0x4F, 125 => 0x51, 126 => 0x52, // frecce
        122 => 0x3A, 120 => 0x3B, 99 => 0x3C, 118 => 0x3D, 96 => 0x3E, 97 => 0x3F, // F1-F6
        98 => 0x40, 100 => 0x41, 101 => 0x42, 109 => 0x43, 103 => 0x44, 111 => 0x45, // F7-F12
        105 => 0x68, 107 => 0x69, 113 => 0x6A, 106 => 0x6B, 64 => 0x6C, 79 => 0x6D, 80 => 0x6E, 90 => 0x6F, // F13-F20
        49 => 0x2C, 48 => 0x2B, 53 => 0x29, 36 => 0x28, // spazio, Tab, Esc, Invio
        #[cfg(target_os = "macos")]
        c => match crate::keys::keycode_to_hid(c) {
            0 => return None,
            h => h as u8,
        },
        #[cfg(not(target_os = "macos"))]
        _ => return None,
    })
}

fn read_buttons() -> Result<Vec<String>, String> {
    let known = actions();
    (0..BUTTONS.len())
        .map(|i| {
            let b = read(CMD_READ_PROP, BUTTONS[i].0, 8)?;
            let a = known.iter().find(|a| a.code(i).map_or(false, |c| c[..] == b[..]));
            Ok(a.map_or(String::new(), |a| a.id.to_string()))
        })
        .collect()
}

fn write_button(i: usize, id: &str) -> Result<(), String> {
    let code = actions().iter().find(|a| a.id == id).and_then(|a| a.code(i)).ok_or("scorciatoia disattivata")?;
    let prop = BUTTONS[i].0;
    if read(CMD_READ_PROP, prop, 8)? == code {
        return Ok(()); // già così: niente scrittura
    }
    imp::set(&packet(CMD_WRITE_PROP, prop, 8, &code))?;
    std::thread::sleep(Duration::from_millis(50));
    if read(CMD_READ_PROP, prop, 8)? == code { Ok(()) } else { Err("il mouse non ha salvato il tasto".into()) }
}

// ---------- protocollo ----------

const CMD_INFO: u8 = 0x01;
const CMD_WRITE_PROP: u8 = 0x06;
const CMD_READ_PROP: u8 = 0x07;
/// proprietà 42: luci del profilo attivo (R, G, B, effetto, 0, luminosità, velocità, 0, 0, 0)
const PROP_LIGHT: u16 = 42;
const NOT_FOUND: &str = "mouse non collegato";

/// Report più piccolo che contiene `n` byte (compreso il report ID) e la sua misura.
fn report(n: usize) -> (u8, usize) {
    match n {
        0..=16 => (2, 16),
        17..=64 => (3, 64),
        _ => (4, 256),
    }
}

fn packet(cmd: u8, prop: u16, len: u16, data: &[u8]) -> Vec<u8> {
    let (id, size) = report(8 + data.len());
    let mut b = vec![0u8; size];
    b[0] = id;
    b[1] = cmd;
    if cmd == CMD_INFO {
        b[2..4].copy_from_slice(&len.to_le_bytes());
    } else {
        b[2] = 0xBB;
        b[3] = 0xAA;
        b[4..6].copy_from_slice(&prop.to_le_bytes());
        b[6..8].copy_from_slice(&len.to_le_bytes());
    }
    b[8..8 + data.len()].copy_from_slice(data);
    b
}

fn read(cmd: u8, prop: u16, len: u16) -> Result<Vec<u8>, String> {
    imp::set(&packet(cmd, prop, len, &[]))?;
    std::thread::sleep(Duration::from_millis(30));
    let (id, size) = report(8 + len as usize);
    let mut b = vec![0u8; size];
    b[0] = id;
    imp::get(&mut b)?;
    // risposta: ID, 03, indirizzo (2 byte), lunghezza (2 byte), FA FA, dati
    if b[0] != id || b[1] != 0x03 || b[4..6] != len.to_le_bytes() {
        return Err("risposta inattesa dal mouse".into());
    }
    Ok(b[8..8 + len as usize].to_vec())
}

/// Versione del firmware, solo se è quella che conosciamo.
fn identify() -> Result<String, String> {
    let d = read(CMD_INFO, 0, 73)?;
    let text: String = d.iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { ' ' }).collect();
    let fw = text.split_whitespace().find(|w| w.starts_with(FIRMWARE));
    fw.map(str::to_string).ok_or_else(|| "versione del mouse non riconosciuta: non viene modificato".into())
}

fn read_light() -> Result<Light, String> {
    Light::from_bytes(&read(CMD_READ_PROP, PROP_LIGHT, 10)?).ok_or_else(|| "luci del mouse non riconosciute".into())
}

/// Scrive le luci e le rilegge.
fn write_light(l: Light) -> Result<(), String> {
    let want = l.to_bytes();
    imp::set(&packet(CMD_WRITE_PROP, PROP_LIGHT, 10, &want))?;
    std::thread::sleep(Duration::from_millis(50));
    let got = read(CMD_READ_PROP, PROP_LIGHT, 10)?;
    if got == want { Ok(()) } else { Err("il mouse non ha salvato le luci".into()) }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{NOT_FOUND, PID, VID};
    extern "C" {
        fn usb_feature(vid: i32, pid: i32, interface: i32, read: i32, buf: *mut u8, len: i32) -> i32;
    }
    fn call(read: i32, b: &mut [u8]) -> Result<(), String> {
        match unsafe { usb_feature(VID as i32, PID as i32, 1, read, b.as_mut_ptr(), b.len() as i32) } {
            -1 => Err(NOT_FOUND.into()),
            n if n == b.len() as i32 => Ok(()),
            _ => Err("il mouse non risponde".into()),
        }
    }
    pub fn set(b: &[u8]) -> Result<(), String> {
        call(0, &mut b.to_vec())
    }
    pub fn get(b: &mut [u8]) -> Result<(), String> {
        call(1, b)
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::{NOT_FOUND, PID, VID};
    fn open() -> Result<hidapi::HidDevice, String> {
        let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
        // la configurazione sta nella raccolta "vendor" (FFA0) dell'interfaccia 1
        let info = api
            .device_list()
            .filter(|d| d.vendor_id() == VID && d.product_id() == PID && d.interface_number() == 1)
            .min_by_key(|d| d.usage_page() != 0xFFA0)
            .ok_or(NOT_FOUND)?;
        info.open_device(&api).map_err(|e| e.to_string())
    }
    pub fn set(b: &[u8]) -> Result<(), String> {
        open()?.send_feature_report(b).map_err(|e| e.to_string())
    }
    pub fn get(b: &mut [u8]) -> Result<(), String> {
        open()?.get_feature_report(b).map(|_| ()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrittura_uguale_a_quella_provata_sul_mouse() {
        let l = Light { rgb: [0xFF, 0x5A, 0x1F], effect: MouseEffect::Fisso, level: 3, speed: 2 };
        let p = packet(CMD_WRITE_PROP, PROP_LIGHT, 10, &l.to_bytes());
        assert_eq!(p.len(), 64);
        assert_eq!(p[..18], [3, 6, 0xBB, 0xAA, 42, 0, 10, 0, 0xFF, 0x5A, 0x1F, 1, 0, 3, 3, 0, 0, 0]);
        assert!(p[18..].iter().all(|&b| b == 0));
    }

    #[test]
    fn letture_uguali_a_quelle_provate() {
        assert_eq!(packet(CMD_READ_PROP, PROP_LIGHT, 10, &[]), [2, 7, 0xBB, 0xAA, 42, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(packet(CMD_INFO, 0, 73, &[]), [2, 1, 73, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn valori_di_fabbrica() {
        let l = Light::from_bytes(&[0xFF, 0, 0, 3, 0, 3, 3, 0, 0, 0xFF]).unwrap();
        assert_eq!(l, Light { rgb: [0xFF, 0, 0], effect: MouseEffect::CambioColore, level: 3, speed: 2 });
    }

    #[test]
    fn andata_e_ritorno() {
        for effect in [MouseEffect::Fisso, MouseEffect::Respiro, MouseEffect::CambioColore, MouseEffect::Spento] {
            for level in 1..=3 {
                for speed in 1..=3 {
                    let l = Light { rgb: [1, 2, 3], effect, level, speed };
                    assert_eq!(Light::from_bytes(&l.to_bytes()), Some(l));
                }
            }
        }
    }

    #[test]
    fn segue_la_tastiera() {
        let mut s = LightSettings { effect: Effect::Statico, color1: Rgb::hex(0x2E5BFF), ..Default::default() };
        let m = mirror(&s, LinkColor::Secondo).unwrap();
        assert_eq!((m.effect, m.rgb, m.level), (MouseEffect::Fisso, [0x2E, 0x5B, 0xFF], 3));
        s.effect = Effect::Gradiente;
        s.color1 = Rgb::hex(0xFF0000);
        s.color2 = Rgb::hex(0x0000FF);
        let rgb = |s: &LightSettings, p| mirror(s, p).unwrap().rgb;
        assert_eq!(mirror(&s, LinkColor::Primo).unwrap().effect, MouseEffect::Respiro);
        assert_eq!(rgb(&s, LinkColor::Primo), [255, 0, 0]);
        assert_eq!(rgb(&s, LinkColor::Secondo), [0, 0, 255]);
        assert_eq!(rgb(&s, LinkColor::Intermedio), [128, 0, 128]);
        s.animated_gradient = false;
        let fermo = mirror(&s, LinkColor::Primo);
        assert_eq!(fermo.unwrap().effect, MouseEffect::Fisso);
        s.speed = 3.0;
        assert_eq!(mirror(&s, LinkColor::Primo), fermo); // niente scritture per una velocità che non si vede
        s.brightness = 0.0;
        assert_eq!(mirror(&s, LinkColor::Primo).unwrap().effect, MouseEffect::Spento);
        s.enabled = false;
        assert!(mirror(&s, LinkColor::Primo).is_none());
    }

    #[test]
    fn per_tasto_prende_il_colore_piu_usato() {
        let mut s = LightSettings { effect: Effect::PerTasto, per_key_base: Rgb::hex(0x00FF00), ..Default::default() };
        assert_eq!(mirror(&s, LinkColor::Primo).unwrap().rgb, [0, 255, 0]);
        s.per_key.insert("Q".into(), Rgb::hex(0xFF0000));
        s.per_key.insert("W".into(), Rgb::hex(0xFF0000));
        s.per_key.insert("E".into(), Rgb::hex(0x0000FF));
        assert_eq!(mirror(&s, LinkColor::Primo).unwrap().rgb, [255, 0, 0]);
    }

    #[test]
    fn tasti_di_fabbrica_come_letti_dal_mouse() {
        let f = actions().into_iter().find(|a| a.id == "fabbrica").unwrap();
        assert_eq!(f.code(0), Some([2, 0, 0x1E, 0, 0, 0, 0, 0]));
        assert_eq!(f.code(7), Some([2, 0, 0x25, 0, 0, 0, 0, 0]));
        assert_eq!(f.code(8), Some([1, 0x21, 0, 0, 0, 0, 0, 0]));
        assert_eq!(f.code(9), Some([1, 0x22, 0, 0, 0, 0, 0, 0]));
        assert_eq!(f.code(10), Some([1, 0x04, 0, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn scorciatoie_di_sistema() {
        let v = |on: bool, code: i64, flags: i64| serde_json::json!({"enabled": on, "value": {"parameters": [65535, code, flags], "type": "standard"}});
        let d = (CTRL, 0x52);
        assert_eq!(parse_shortcut(&v(true, 101, 0), d), Some((0, 0x42))); // F9
        assert_eq!(parse_shortcut(&v(true, 123, 262144), d), Some((CTRL, 0x50)));
        assert_eq!(parse_shortcut(&v(true, 126, 262144 | 8388608), d), Some((CTRL, 0x52)));
        assert_eq!(parse_shortcut(&v(false, 101, 0), d), None);
        assert_eq!(parse_shortcut(&serde_json::json!({"enabled": true}), d), Some(d));
    }

    #[test]
    fn azioni_tutte_diverse() {
        let list = actions();
        for (i, a) in list.iter().enumerate() {
            for b in &list[i + 1..] {
                assert_ne!(a.id, b.id);
                assert_ne!(a.code(0), b.code(0), "{} e {}", a.id, b.id);
            }
        }
    }
}
