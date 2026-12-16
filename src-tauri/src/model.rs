//! Modello condiviso: colori, effetti, impostazioni e disposizione dei tasti.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0.0, g: 0.0, b: 0.0 };
    pub const WHITE: Rgb = Rgb { r: 1.0, g: 1.0, b: 1.0 };

    pub fn hex(h: u32) -> Rgb {
        Rgb {
            r: ((h >> 16) & 0xFF) as f64 / 255.0,
            g: ((h >> 8) & 0xFF) as f64 / 255.0,
            b: (h & 0xFF) as f64 / 255.0,
        }
    }
    pub fn hsv(h: f64, s: f64, v: f64) -> Rgb {
        let hh = (h - h.floor()) * 6.0;
        let i = hh.floor() as i32 % 6;
        let f = hh - hh.floor();
        let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
        let (r, g, b) = match i {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Rgb { r, g, b }
    }
    pub fn mix(self, o: Rgb, k: f64) -> Rgb {
        Rgb { r: self.r + (o.r - self.r) * k, g: self.g + (o.g - self.g) * k, b: self.b + (o.b - self.b) * k }
    }
    pub fn scaled(self, k: f64) -> Rgb {
        Rgb { r: self.r * k, g: self.g * k, b: self.b * k }
    }
    pub fn bytes(self) -> [u8; 3] {
        let c = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        [c(self.r), c(self.g), c(self.b)]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    Statico,
    PerTasto,
    Onda,
    Spettro,
    Respiro,
    Gradiente,
    Pulsazione,
    Spento,
}

impl Effect {
    pub fn is_animated(self) -> bool {
        matches!(self, Effect::Onda | Effect::Spettro | Effect::Respiro | Effect::Pulsazione)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Destra,
    Sinistra,
    Giu,
    Su,
    Centro,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReactiveStyle {
    Tasto,
    Increspatura,
    Riga,
}

/// Una pressione di tasto per l'effetto reattivo (posizione normalizzata 0..1).
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub x: f64,
    pub y: f64,
    pub key: usize, // indice in LAYOUT
    pub time: f64,
}

fn d_true() -> bool { true }
fn d_effect() -> Effect { Effect::Onda }
fn d_c1() -> Rgb { Rgb::hex(0xFF5A1F) }
fn d_c2() -> Rgb { Rgb::hex(0x7A2CFF) }
fn d_one() -> f64 { 1.0 }
fn d_dir() -> Direction { Direction::Destra }
fn d_style() -> ReactiveStyle { ReactiveStyle::Tasto }
fn d_white() -> Rgb { Rgb::WHITE }
fn d_dur() -> f64 { 0.8 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LightSettings {
    #[serde(default = "d_true")]
    pub enabled: bool,
    #[serde(default = "d_effect")]
    pub effect: Effect,
    #[serde(default = "d_c1")]
    pub color1: Rgb,
    #[serde(default = "d_c2")]
    pub color2: Rgb,
    #[serde(default = "d_one")]
    pub speed: f64,
    #[serde(default = "d_one")]
    pub brightness: f64,
    #[serde(default = "d_dir")]
    pub direction: Direction,
    #[serde(default = "d_true")]
    pub animated_gradient: bool,
    /// colore per tasto: chiave = id del tasto (es. "Q", "Esc")
    #[serde(default)]
    pub per_key: HashMap<String, Rgb>,
    #[serde(default)]
    pub per_key_base: Rgb,
    #[serde(default)]
    pub reactive: bool,
    #[serde(default = "d_style")]
    pub reactive_style: ReactiveStyle,
    #[serde(default = "d_white")]
    pub reactive_color: Rgb,
    #[serde(default)]
    pub reactive_rainbow: bool,
    #[serde(default = "d_dur")]
    pub reactive_duration: f64,
    /// solo nei profili: le luci del mouse salvate insieme a quelle della tastiera
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<crate::mouse::MouseSettings>,
}

impl Default for LightSettings {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

impl LightSettings {
    /// Durata in secondi di un ciclo completo dell'effetto (None se l'effetto è fermo).
    pub fn loop_period(&self) -> Option<f64> {
        if !self.needs_animation() {
            return None;
        }
        let s = self.speed.max(0.05);
        Some(match self.effect {
            Effect::Onda => 4.0 / s,
            Effect::Spettro => 1.0 / (0.06 * s),
            Effect::Respiro => 3.2 / s,
            Effect::Gradiente => 1.0 / (0.15 * s),
            Effect::Pulsazione => 2.4 / s,
            _ => return None,
        })
    }

    pub fn needs_animation(&self) -> bool {
        self.effect.is_animated() || (self.effect == Effect::Gradiente && self.animated_gradient)
    }

    /// Colore dell'effetto per un punto (x, y normalizzati 0..1) e un tasto (id opzionale).
    pub fn base_color(&self, x: f64, y: f64, key_id: Option<&str>, t: f64) -> Rgb {
        let s = self.speed;
        let axis = || match self.direction {
            Direction::Destra => x,
            Direction::Sinistra => 1.0 - x,
            Direction::Giu => y,
            Direction::Su => 1.0 - y,
            Direction::Centro => {
                let (dx, dy) = ((x - 0.5) * 3.0, y - 0.5);
                ((dx * dx + dy * dy).sqrt() / 1.6).min(1.0)
            }
        };
        match self.effect {
            Effect::Statico => self.color1,
            Effect::PerTasto => key_id.and_then(|k| self.per_key.get(k).copied()).unwrap_or(self.per_key_base),
            Effect::Onda => Rgb::hsv(axis() * 0.9 - t * s * 0.25, 1.0, 1.0),
            Effect::Spettro => Rgb::hsv(t * s * 0.06, 1.0, 1.0),
            Effect::Respiro => {
                let k = 0.5 - 0.5 * (2.0 * PI * t * s / 3.2).cos();
                self.color1.scaled(0.08 + 0.92 * k * k)
            }
            Effect::Gradiente => {
                let mut a = axis();
                if self.animated_gradient {
                    a = 0.5 - 0.5 * (2.0 * PI * (a - t * s * 0.15)).cos();
                }
                self.color1.mix(self.color2, a)
            }
            Effect::Pulsazione => {
                let k = 0.5 - 0.5 * (2.0 * PI * t * s / 2.4).cos();
                self.color1.mix(self.color2, k)
            }
            Effect::Spento => Rgb::BLACK,
        }
    }

    pub fn reaction(&self, x: f64, y: f64, key: Option<usize>, t: f64, presses: &[Press]) -> (f64, Rgb) {
        if !self.reactive {
            return (0.0, Rgb::BLACK);
        }
        let dur = self.reactive_duration.max(0.15);
        let (mut best, mut color) = (0.0, self.reactive_color);
        for p in presses {
            let age = t - p.time;
            if age < 0.0 || age > dur * 2.5 {
                continue;
            }
            let same = key.is_some() && key == Some(p.key);
            let mut k = 0.0;
            match self.reactive_style {
                ReactiveStyle::Tasto => {
                    if same {
                        k = (1.0 - age / dur).max(0.0)
                    }
                }
                ReactiveStyle::Increspatura | ReactiveStyle::Riga => {
                    let (dx, dy) = ((x - p.x) * 3.0, y - p.y);
                    let d = if self.reactive_style == ReactiveStyle::Riga {
                        if dy.abs() < 0.05 { dx.abs() } else { 99.0 }
                    } else {
                        (dx * dx + dy * dy).sqrt()
                    };
                    let front = age / dur * 1.6;
                    k = (-((d - front) / 0.22).powi(2)).exp() * (1.0 - age / (dur * 2.5)).max(0.0);
                    if same {
                        k = k.max((1.0 - age / dur).max(0.0));
                    }
                }
            }
            if k > best {
                best = k;
                color = if self.reactive_rainbow {
                    Rgb::hsv(p.key as f64 * 0.137 + p.time * 0.05, 1.0, 1.0)
                } else {
                    self.reactive_color
                };
            }
        }
        (best.min(1.0), color)
    }

    pub fn color_at(&self, x: f64, y: f64, key: Option<usize>, t: f64, presses: &[Press]) -> Rgb {
        if !self.enabled {
            return Rgb::BLACK;
        }
        let id = key.map(|k| LAYOUT[k].id);
        let mut c = self.base_color(x, y, id, t);
        let (k, rc) = self.reaction(x, y, key, t, presses);
        if k > 0.0 {
            c = c.mix(rc, k);
        }
        c.scaled(self.brightness)
    }
}

/// Un tasto della disposizione di riferimento (60%, US).
pub struct KeyDef {
    pub id: &'static str,
    /// legenda principale (testo o "sf:" / "i:" per icone)
    pub x: f64,
    pub y: f64,
    pub w: f64,
    /// LED della HyperX Alloy Origins 60 (la barra spaziatrice ne ha tre)
    pub hyperx: &'static [usize],
    /// codice HID (pagina 7) del tasto, per l'effetto reattivo
    pub hid: u32,
}

macro_rules! k {
    ($id:expr, $x:expr, $y:expr, $w:expr, [$($l:expr),*], $hid:expr) => {
        KeyDef { id: $id, x: $x, y: $y, w: $w, hyperx: &[$($l),*], hid: $hid }
    };
}

pub const LAYOUT_W: f64 = 15.0;
pub const LAYOUT_H: f64 = 5.0;

pub static LAYOUT: &[KeyDef] = &[
    k!("Esc", 0.0, 0.0, 1.0, [1], 0x29), k!("1", 1.0, 0.0, 1.0, [2], 0x1E), k!("2", 2.0, 0.0, 1.0, [3], 0x1F),
    k!("3", 3.0, 0.0, 1.0, [4], 0x20), k!("4", 4.0, 0.0, 1.0, [5], 0x21), k!("5", 5.0, 0.0, 1.0, [6], 0x22),
    k!("6", 6.0, 0.0, 1.0, [7], 0x23), k!("7", 7.0, 0.0, 1.0, [8], 0x24), k!("8", 8.0, 0.0, 1.0, [9], 0x25),
    k!("9", 9.0, 0.0, 1.0, [10], 0x26), k!("0", 10.0, 0.0, 1.0, [11], 0x27), k!("-", 11.0, 0.0, 1.0, [12], 0x2D),
    k!("=", 12.0, 0.0, 1.0, [13], 0x2E), k!("Backspace", 13.0, 0.0, 2.0, [15], 0x2A),
    k!("Tab", 0.0, 1.0, 1.5, [16], 0x2B), k!("Q", 1.5, 1.0, 1.0, [17], 0x14), k!("W", 2.5, 1.0, 1.0, [18], 0x1A),
    k!("E", 3.5, 1.0, 1.0, [19], 0x08), k!("R", 4.5, 1.0, 1.0, [20], 0x15), k!("T", 5.5, 1.0, 1.0, [21], 0x17),
    k!("Y", 6.5, 1.0, 1.0, [22], 0x1C), k!("U", 7.5, 1.0, 1.0, [23], 0x18), k!("I", 8.5, 1.0, 1.0, [24], 0x0C),
    k!("O", 9.5, 1.0, 1.0, [25], 0x12), k!("P", 10.5, 1.0, 1.0, [26], 0x13), k!("[", 11.5, 1.0, 1.0, [27], 0x2F),
    k!("]", 12.5, 1.0, 1.0, [28], 0x30), k!("\\", 13.5, 1.0, 1.5, [29], 0x31),
    k!("Caps Lock", 0.0, 2.0, 1.75, [30], 0x39), k!("A", 1.75, 2.0, 1.0, [31], 0x04), k!("S", 2.75, 2.0, 1.0, [32], 0x16),
    k!("D", 3.75, 2.0, 1.0, [33], 0x07), k!("F", 4.75, 2.0, 1.0, [34], 0x09), k!("G", 5.75, 2.0, 1.0, [35], 0x0A),
    k!("H", 6.75, 2.0, 1.0, [36], 0x0B), k!("J", 7.75, 2.0, 1.0, [37], 0x0D), k!("K", 8.75, 2.0, 1.0, [38], 0x0E),
    k!("L", 9.75, 2.0, 1.0, [39], 0x0F), k!(";", 10.75, 2.0, 1.0, [40], 0x33), k!("'", 11.75, 2.0, 1.0, [41], 0x34),
    k!("Enter", 12.75, 2.0, 2.25, [43], 0x28),
    k!("Left Shift", 0.0, 3.0, 2.25, [44], 0xE1), k!("Z", 2.25, 3.0, 1.0, [46], 0x1D), k!("X", 3.25, 3.0, 1.0, [47], 0x1B),
    k!("C", 4.25, 3.0, 1.0, [48], 0x06), k!("V", 5.25, 3.0, 1.0, [49], 0x19), k!("B", 6.25, 3.0, 1.0, [50], 0x05),
    k!("N", 7.25, 3.0, 1.0, [51], 0x11), k!("M", 8.25, 3.0, 1.0, [52], 0x10), k!(",", 9.25, 3.0, 1.0, [53], 0x36),
    k!(".", 10.25, 3.0, 1.0, [54], 0x37), k!("/", 11.25, 3.0, 1.0, [55], 0x38), k!("Right Shift", 12.25, 3.0, 2.75, [57], 0xE5),
    k!("Left Control", 0.0, 4.0, 1.25, [58], 0xE0), k!("Left Windows", 1.25, 4.0, 1.25, [59], 0xE3),
    k!("Left Alt", 2.5, 4.0, 1.25, [60], 0xE2), k!("Space", 3.75, 4.0, 6.25, [61, 62, 63], 0x2C),
    k!("Right Alt", 10.0, 4.0, 1.25, [64], 0xE6), k!("Right Fn", 11.25, 4.0, 1.25, [70], 0),
    k!("Menu", 12.5, 4.0, 1.25, [65], 0x65), k!("Right Control", 13.75, 4.0, 1.25, [66], 0xE4),
];

pub fn key_center(i: usize) -> (f64, f64) {
    let k = &LAYOUT[i];
    ((k.x + k.w / 2.0) / LAYOUT_W, (k.y + 0.5) / LAYOUT_H)
}

/// Trova un tasto dal nome LED usato da OpenRGB (es. "Key: A", "Key: Left Shift").
pub fn key_by_openrgb_name(name: &str) -> Option<usize> {
    let n = name.trim_start_matches("Key:").trim().to_lowercase();
    fn alias(s: &str) -> &str {
        match s {
            "escape" => "esc",
            "caps lock" | "capslock" => "caps lock",
            "left ctrl" | "left control" => "left control",
            "right ctrl" | "right control" => "right control",
            "left win" | "left windows" | "left super" => "left windows",
            "menu" | "context" => "menu",
            "right fn" | "fn" | "right function" => "right fn",
            "enter" | "ansi enter" | "iso enter" | "return" => "enter",
            "backspace" => "backspace",
            "\\ (ansi)" | "\\ (iso)" | "ansi \\" => "\\",
            other => other,
        }
    }
    let n = alias(&n).to_string();
    LAYOUT.iter().position(|k| k.id.to_lowercase() == n)
}
