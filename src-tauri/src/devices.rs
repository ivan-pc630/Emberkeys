//! Riconoscimento delle tastiere collegate (Mac e Windows) tramite hidapi.

use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Keyboard {
    /// "vid:pid" in esadecimale; "builtin" per la tastiera integrata
    pub id: String,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub built_in: bool,
    pub connection: String,
    /// "interno" (driver di Emberkeys), "openrgb" oppure "" se le luci non sono gestibili
    pub lighting: String,
}

/// Tastiere i cui LED Emberkeys comanda con il proprio driver.
pub struct InternalModel {
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
}

pub const INTERNAL: &[InternalModel] = &[
    InternalModel { name: "HyperX Alloy Origins 60", vid: 0x03F0, pid: 0x0C8E }, // versione HP
    InternalModel { name: "HyperX Alloy Origins 60", vid: 0x0951, pid: 0x1734 }, // versione Kingston
];

pub fn internal_model(vid: u16, pid: u16) -> Option<&'static InternalModel> {
    INTERNAL.iter().find(|m| m.vid == vid && m.pid == pid)
}

pub fn id_for(vid: u16, pid: u16) -> String {
    format!("{vid:04x}:{pid:04x}")
}

pub fn scan(openrgb_names: &[String]) -> Vec<Keyboard> {
    let Ok(api) = hidapi::HidApi::new() else {
        return vec![];
    };
    let mut found: BTreeMap<String, Keyboard> = BTreeMap::new();
    for d in api.device_list() {
        if d.usage_page() != 1 || d.usage() != 6 {
            continue; // non è una tastiera
        }
        let name = d.product_string().unwrap_or("Tastiera").trim().to_string();
        if name.to_lowercase().contains("karabiner") {
            continue; // tastiera virtuale
        }
        let (vid, pid) = (d.vendor_id(), d.product_id());
        if crate::mouse::is_mouse(vid, pid) {
            continue; // i tasti laterali del mouse si presentano come una tastiera
        }
        let built_in = (vid == 0x05AC && name.to_lowercase().contains("internal")) || vid == 0;
        let connection = if built_in {
            "Integrata".to_string()
        } else {
            match d.bus_type() {
                hidapi::BusType::Usb => "USB".into(),
                hidapi::BusType::Bluetooth => "Bluetooth".into(),
                _ => "Esterna".into(),
            }
        };
        let lighting = if internal_model(vid, pid).is_some() {
            "interno"
        } else if openrgb_names.iter().any(|n| names_match(n, &name)) {
            "openrgb"
        } else {
            ""
        };
        let id = if built_in { "builtin".to_string() } else { id_for(vid, pid) };
        found.entry(id.clone()).or_insert(Keyboard {
            id,
            name: if built_in { "Tastiera integrata".into() } else { name },
            vid,
            pid,
            built_in,
            connection,
            lighting: lighting.into(),
        });
    }
    let mut v: Vec<Keyboard> = found.into_values().collect();
    v.sort_by_key(|k| (k.built_in, k.lighting.is_empty(), k.name.clone()));
    v
}

fn names_match(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}
