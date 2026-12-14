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
}

pub struct Shared {
    pub settings: RwLock<LightSettings>,
    pub presses: Mutex<Vec<Press>>,
    pub status: RwLock<LightStatus>,
    /// colori attuali di ogni tasto di LAYOUT (la barra spaziatrice ha 3 valori)
    pub preview: RwLock<Vec<Vec<[u8; 3]>>>,
    pub start: Instant,
}

impl Shared {
    pub fn new(settings: LightSettings) -> Arc<Shared> {
        Arc::new(Shared {
            settings: RwLock::new(settings),
            presses: Mutex::new(vec![]),
            status: RwLock::new(LightStatus::default()),
            preview: RwLock::new(LAYOUT.iter().map(|k| vec![[0, 0, 0]; k.hyperx.len().max(1)]).collect()),
            start: Instant::now(),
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
