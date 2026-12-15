//! Motore delle luci: calcola gli effetti ~30 volte al secondo e li manda
//! alla HyperX (driver interno) e alle tastiere gestite da OpenRGB.

pub mod hyperx;
pub mod openrgb;
pub mod openrgb_host;

use crate::devices::INTERNAL;
use crate::model::{key_center, LightSettings, Press, LAYOUT, LAYOUT_H, LAYOUT_W};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LightStatus {
    /// tastiera comandata dal driver interno, se collegata
    pub internal_device: Option<String>,
    pub openrgb_running: bool,
    /// tastiere comandate tramite OpenRGB
    pub openrgb_keyboards: Vec<String>,
    /// OpenRGB è quello incluso in Emberkeys (non uno installato a parte)
    pub openrgb_bundled: bool,
    /// salvataggio nella memoria interna della tastiera in corso
    pub onboard_busy: bool,
    /// esito dell'ultimo salvataggio nella memoria interna
    pub onboard_ok: Option<bool>,
    pub onboard_message: Option<String>,
}

pub struct Shared {
    pub settings: RwLock<LightSettings>,
    pub presses: Mutex<Vec<Press>>,
    pub status: RwLock<LightStatus>,
    /// colori attuali di ogni tasto di LAYOUT (la barra spaziatrice ha 3 valori)
    pub preview: RwLock<Vec<Vec<[u8; 3]>>>,
    pub start: Instant,
    /// profilo interno (1..=3) in cui salvare le luci attuali, chiesto dall'interfaccia
    pub onboard_request: Mutex<Option<u8>>,
}

impl Shared {
    pub fn new(settings: LightSettings) -> Arc<Shared> {
        Arc::new(Shared {
            settings: RwLock::new(settings),
            presses: Mutex::new(vec![]),
            status: RwLock::new(LightStatus::default()),
            preview: RwLock::new(LAYOUT.iter().map(|k| vec![[0, 0, 0]; k.hyperx.len().max(1)]).collect()),
            start: Instant::now(),
            onboard_request: Mutex::new(None),
        })
    }
    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
    /// Registra un tasto premuto (per l'effetto reattivo), dal codice HID.
    pub fn key_pressed(&self, hid: u32) {
        if let Some(i) = LAYOUT.iter().position(|k| k.hid == hid && hid != 0) {
            let (x, y) = key_center(i);
            let t = self.now();
            self.presses.lock().push(Press { x, y, key: i, time: t });
        }
    }
    /// Pressioni ancora visibili (le vecchie vengono scartate).
    pub fn live_presses(&self, s: &LightSettings) -> Vec<Press> {
        let t = self.now();
        let keep = s.reactive_duration.max(0.15) * 2.5;
        let mut p = self.presses.lock();
        p.retain(|x| t - x.time <= keep);
        p.clone()
    }
}

/// Posizioni (x, y normalizzati) dei LED di un tasto: la barra spaziatrice ne ha più d'uno.
pub fn led_positions(i: usize) -> Vec<(f64, f64)> {
    let k = &LAYOUT[i];
    let n = k.hyperx.len().max(1);
    (0..n)
        .map(|j| ((k.x + k.w * (j as f64 + 0.5) / n as f64) / LAYOUT_W, (k.y + 0.5) / LAYOUT_H))
        .collect()
}

pub fn start(shared: Arc<Shared>) {
    openrgb::spawn(shared.clone());
    std::thread::Builder::new()
        .name("emberkeys-lighting".into())
        .spawn(move || run(shared))
        .expect("thread luci");
}

/// Fotogrammi da salvare nella tastiera per le impostazioni attuali: uno solo per gli
/// effetti fermi, altrimenti un ciclo completo dell'effetto (che la tastiera ripete in loop).
/// Restituisce anche il valore che regola la durata di ogni fotogramma.
fn onboard_frames(s: &LightSettings, t0: f64) -> (Vec<[[u8; 3]; hyperx::LED_COUNT]>, u8) {
    use hyperx::onboard::{frame_seconds, MAX_FRAMES};
    let render = |t: f64| {
        let mut f = [[0u8; 3]; hyperx::LED_COUNT];
        for (i, k) in LAYOUT.iter().enumerate() {
            for (j, (x, y)) in led_positions(i).into_iter().enumerate() {
                if let Some(&led) = k.hyperx.get(j) {
                    f[led] = s.color_at(x, y, Some(i), t, &[]).bytes();
                }
            }
        }
        f
    };
    let Some(period) = s.loop_period() else {
        return (vec![render(t0)], 0x22);
    };
    // fotogrammi da ~50 ms come NGENUITY; per i cicli lunghi si allungano i fotogrammi
    // per stare nei 204 che la memoria contiene
    let wanted = (period / MAX_FRAMES as f64 * 1000.0 - 16.5).ceil().max(34.0).min(255.0) as u8;
    let n = ((period / frame_seconds(wanted)).round() as usize).clamp(2, MAX_FRAMES);
    let frames = (0..n).map(|i| render(t0 + period * i as f64 / n as f64)).collect();
    (frames, wanted)
}

/// Tasti che si illuminano alla pressione: nella memoria interna diventano uno degli
/// effetti a pressione della tastiera, con lo stesso colore e una durata simile.
fn onboard_trigger(s: &LightSettings) -> Option<hyperx::onboard::Trigger> {
    use crate::model::ReactiveStyle;
    if !s.reactive {
        return None;
    }
    let kind = match s.reactive_style {
        ReactiveStyle::Tasto => 0x04,        // Fade
        ReactiveStyle::Increspatura => 0x05, // Explosion
        ReactiveStyle::Riga => 0x06,         // Flame
    };
    // misurato: 0x00 ≈ 0,4 s, 0x3F ≈ 3 s
    let speed = ((s.reactive_duration - 0.4) / 0.041).round().clamp(0.0, 255.0) as u8;
    Some(hyperx::onboard::Trigger {
        kind,
        color: s.reactive_color.scaled(s.brightness).bytes(),
        random: s.reactive_rainbow,
        speed,
    })
}

/// Salva nella memoria interna della HyperX usando il collegamento già aperto,
/// oppure aprendone uno solo per il salvataggio.
fn save_onboard(
    device: &mut Option<(hyperx::Device, &'static str)>,
    profile: u8,
    frames: &[[[u8; 3]; hyperx::LED_COUNT]],
    value: u8,
    trigger: Option<hyperx::onboard::Trigger>,
) -> Result<(), String> {
    if let Some((dev, _)) = device.as_mut() {
        return hyperx::onboard::save(dev, profile, frames, value, trigger);
    }
    for m in INTERNAL {
        if let Some(mut d) = hyperx::Device::open(m.vid, m.pid) {
            return hyperx::onboard::save(&mut d, profile, frames, value, trigger);
        }
    }
    Err("HyperX Alloy Origins 60 non collegata".into())
}

fn run(shared: Arc<Shared>) {
    let mut device: Option<(hyperx::Device, &'static str)> = None;
    let mut last_try = Instant::now() - Duration::from_secs(10);
    let mut last_send = Instant::now() - Duration::from_secs(10);
    loop {
        std::thread::sleep(Duration::from_millis(11));
        let s = shared.settings.read().clone();
        let presses = shared.live_presses(&s);
        let t = shared.now();

        // anteprima per l'interfaccia (sempre aggiornata)
        let mut frame = [[0u8; 3]; hyperx::LED_COUNT];
        let mut preview = Vec::with_capacity(LAYOUT.len());
        for (i, k) in LAYOUT.iter().enumerate() {
            let mut cols = vec![];
            for (j, (x, y)) in led_positions(i).into_iter().enumerate() {
                let c = s.color_at(x, y, Some(i), t, &presses).bytes();
                cols.push(c);
                if let Some(&led) = k.hyperx.get(j) {
                    frame[led] = c;
                }
            }
            preview.push(cols);
        }
        *shared.preview.write() = preview;

        // salvataggio nella memoria interna: colori dell'effetto in questo istante,
        // senza i tasti premuti; il motore si ferma finché non ha finito
        if let Some(profile) = shared.onboard_request.lock().take() {
            let (frames, value) = onboard_frames(&s, t);
            let trigger = onboard_trigger(&s);
            let result = save_onboard(&mut device, profile, &frames, value, trigger);
            let mut st = shared.status.write();
            st.onboard_busy = false;
            st.onboard_ok = Some(result.is_ok());
            st.onboard_message = Some(match &result {
                Ok(()) if frames.len() > 1 => format!(
                    "Salvato nel profilo {profile} della tastiera: animazione di {} fotogrammi.",
                    frames.len()
                ),
                Ok(()) => format!("Salvato nel profilo {profile} della tastiera."),
                Err(e) => format!("Salvataggio non riuscito: {e}."),
            });
            if let Err(e) = &result {
                crate::store::log(&format!("salvataggio memoria interna: {e}"));
            }
            continue;
        }

        if !s.enabled {
            // luci personalizzate spente: la tastiera torna al suo effetto di fabbrica
            if device.take().is_some() {
                shared.status.write().internal_device = None;
            }
            continue;
        }
        let interval = if s.needs_animation() || !presses.is_empty() { 33 } else { 250 };
        if last_send.elapsed() < Duration::from_millis(interval) {
            continue;
        }
        last_send = Instant::now();

        if let Some((dev, _)) = device.as_mut() {
            if !dev.send(&frame) {
                device = None;
                shared.status.write().internal_device = None;
            }
        } else if last_try.elapsed() > Duration::from_secs(2) {
            last_try = Instant::now();
            for m in INTERNAL {
                if let Some(mut d) = hyperx::Device::open(m.vid, m.pid) {
                    if d.send(&frame) {
                        shared.status.write().internal_device = Some(m.name.to_string());
                        device = Some((d, m.name));
                        break;
                    }
                }
            }
        }
    }
}
