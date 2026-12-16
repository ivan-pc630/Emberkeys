//! "Tasti Mac sempre attivi" (macOS): un servizio di launchd che riapplica le rimappature
//! quando la tastiera viene collegata e all'accesso, anche con Emberkeys chiusa.
//! Non resta in esecuzione: launchd avvia Emberkeys con `--apply-keys` per ~2 secondi.

use crate::store::KeyboardConfigs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const LABEL: &str = "io.github.ivan-pc630.emberkeys.keys";
/// In Impostazioni > Generali > Elementi login i servizi con questo identificativo
/// compaiono sotto Emberkeys, con la sua icona, invece che come voci "exec" separate.
pub const BUNDLE_ID: &str = "io.github.ivan-pc630.emberkeys";

/// Il plugin di avvio automatico scrive ~/Library/LaunchAgents/Emberkeys.plist senza
/// AssociatedBundleIdentifiers: lo completiamo noi, così anche quella voce è attribuita all'app.
pub fn tag_login_item() {
    let Some(path) = dirs::home_dir().map(|h| h.join("Library/LaunchAgents/Emberkeys.plist")) else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    if text.contains(BUNDLE_ID) {
        return;
    }
    let empty = "<key>AssociatedBundleIdentifiers</key>\n  <array></array>";
    let tagged = format!("<key>AssociatedBundleIdentifiers</key>\n  <array><string>{BUNDLE_ID}</string></array>");
    let new = if text.contains(empty) {
        text.replacen(empty, &tagged, 1)
    } else if let Some(i) = text.find("<key>Label</key>") {
        format!("{}<key>AssociatedBundleIdentifiers</key><array><string>{BUNDLE_ID}</string></array>\n  {}", &text[..i], &text[i..])
    } else {
        return;
    };
    if std::fs::write(&path, new).is_err() {
        crate::store::log("avvio automatico: impossibile aggiornare Emberkeys.plist");
    }
}

extern "C" {
    fn ek_listen_events();
}

/// Modalità servizio: applica le rimappature salvate ed esce.
pub fn run_once() {
    unsafe { ek_listen_events() };
    // una tastiera appena collegata impiega un attimo a comparire
    std::thread::sleep(Duration::from_millis(1500));
    let configs = crate::store::load_keyboard_configs();
    let keyboards = crate::devices::scan(&[]);
    super::mac::apply_remaps(&configs, &keyboards);
    std::thread::sleep(Duration::from_millis(500));
}

fn plist_path() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
}

fn domain() -> String {
    let uid = Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "501".into());
    format!("gui/{uid}")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Tastiere con almeno una rimappatura attiva: "vvvv:pppp" esadecimale -> (vid, pid).
fn keyboards(configs: &KeyboardConfigs) -> Vec<(u32, u32)> {
    configs
        .iter()
        .filter(|(_, c)| c.mac_modifiers || c.mac_function_keys || c.iso_key_on_right_control || c.menu_as_option)
        .filter_map(|(id, _)| {
            let (v, p) = id.split_once(':')?;
            Some((u32::from_str_radix(v, 16).ok()?, u32::from_str_radix(p, 16).ok()?))
        })
        .collect()
}

/// Installa (o aggiorna) il servizio e lo avvia subito una volta.
pub fn install(configs: &KeyboardConfigs) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let path = plist_path().ok_or("cartella utente non trovata")?;
    let mut events = String::new();
    for (i, (vid, pid)) in keyboards(configs).into_iter().enumerate() {
        events.push_str(&format!(
            "      <key>keyboard-{i}</key>\n      <dict>\n        <key>IOProviderClass</key><string>IOUSBHostDevice</string>\n        <key>idVendor</key><integer>{vid}</integer>\n        <key>idProduct</key><integer>{pid}</integer>\n        <key>IOMatchLaunchStream</key><true/>\n      </dict>\n"
        ));
    }
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>AssociatedBundleIdentifiers</key>
  <array><string>{BUNDLE_ID}</string></array>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>--apply-keys</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Background</string>
  <key>LaunchEvents</key>
  <dict>
    <key>com.apple.iokit.matching</key>
    <dict>
{events}    </dict>
  </dict>
</dict>
</plist>
"#,
        xml_escape(&exe.to_string_lossy())
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let _ = Command::new("/bin/launchctl").args(["bootout", &format!("{}/{LABEL}", domain())]).stderr(Stdio::null()).status();
    std::fs::write(&path, plist).map_err(|e| e.to_string())?;
    let ok = Command::new("/bin/launchctl")
        .args(["bootstrap", &domain()])
        .arg(&path)
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok { Ok(()) } else { Err("macOS non ha attivato il servizio".into()) }
}

pub fn uninstall() {
    let _ = Command::new("/bin/launchctl").args(["bootout", &format!("{}/{LABEL}", domain())]).stderr(Stdio::null()).status();
    if let Some(p) = plist_path() {
        let _ = std::fs::remove_file(p);
    }
}
