//! OpenRGB incluso nell'app: la prima volta viene estratto nella cartella dei dati
//! di Emberkeys e poi avviato in background (solo server SDK, senza finestra).
//! Se è già aperto un OpenRGB installato dall'utente, si usa quello.

use parking_lot::Mutex;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

static CHILD: Mutex<Option<Child>> = Mutex::new(None);

/// C'è già un server OpenRGB in ascolto sulla porta standard?
pub fn server_running() -> bool {
    let addr: SocketAddr = "127.0.0.1:6742".parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

fn install_dir() -> PathBuf {
    crate::store::dir().join("openrgb")
}

fn executable(dir: &Path) -> Option<PathBuf> {
    let candidates = if cfg!(target_os = "macos") {
        vec![dir.join("OpenRGB.app/Contents/MacOS/OpenRGB")]
    } else {
        vec![dir.join("OpenRGB.exe"), dir.join("OpenRGB Windows 64-bit/OpenRGB.exe")]
    };
    candidates.into_iter().find(|p| p.exists()).or_else(|| find_exe(dir, 0))
}

fn find_exe(dir: &Path, depth: u32) -> Option<PathBuf> {
    if depth > 2 {
        return None;
    }
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(x) = find_exe(&p, depth + 1) {
                return Some(x);
            }
        } else if p.file_name().map(|n| n.eq_ignore_ascii_case("OpenRGB.exe")).unwrap_or(false) {
            return Some(p);
        }
    }
    None
}

/// Estrae (se serve) l'OpenRGB incluso. `zip` è il pacchetto nelle risorse dell'app.
fn ensure_extracted(zip: &Path) -> Option<PathBuf> {
    let dir = install_dir();
    let stamp = dir.join(".version");
    let want = std::fs::metadata(zip).ok()?.len().to_string();
    if std::fs::read_to_string(&stamp).ok().as_deref() == Some(&want) {
        if let Some(x) = executable(&dir) {
            return Some(x);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).ok()?;
    #[cfg(target_os = "macos")]
    {
        // ditto mantiene i collegamenti simbolici dei framework dentro OpenRGB.app
        let ok = Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(zip).arg(&dir).status().ok()?.success();
        if !ok {
            return None;
        }
        let _ = Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(&dir).status();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let f = std::fs::File::open(zip).ok()?;
        zip::ZipArchive::new(f).ok()?.extract(&dir).ok()?;
    }
    std::fs::write(&stamp, want).ok()?;
    executable(&dir)
}

/// Le tastiere che Emberkeys pilota col proprio driver: OpenRGB non deve toccarle,
/// altrimenti i due programmi si contendono i LED e la tastiera lampeggia.
const OWN_DRIVER_DETECTORS: &[&str] = &[
    "HyperX Alloy Origins 60",
    "HyperX Alloy Origins 60 (HP)",
];

/// Cartella di configurazione riservata all'OpenRGB incluso, con i rilevatori
/// delle tastiere gestite da Emberkeys disattivati. Non tocca la configurazione
/// di un OpenRGB installato dall'utente.
fn own_config() -> Option<PathBuf> {
    let dir = crate::store::dir().join("openrgb-config");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join("OpenRGB.json");
    let mut json: serde_json::Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !json.is_object() {
        json = serde_json::json!({});
    }
    let detectors = json
        .as_object_mut()?
        .entry("Detectors")
        .or_insert_with(|| serde_json::json!({}));
    if !detectors.is_object() {
        *detectors = serde_json::json!({});
    }
    let list = detectors
        .as_object_mut()?
        .entry("detectors")
        .or_insert_with(|| serde_json::json!({}));
    if !list.is_object() {
        *list = serde_json::json!({});
    }
    for name in OWN_DRIVER_DETECTORS {
        list[*name] = serde_json::Value::Bool(false);
    }
    std::fs::write(&file, serde_json::to_string_pretty(&json).ok()?).ok()?;
    Some(dir)
}

/// Avvia l'OpenRGB incluso se nessun OpenRGB è già in ascolto.
pub fn start(zip: Option<PathBuf>) {
    if server_running() || CHILD.lock().is_some() {
        return;
    }
    let Some(zip) = zip.filter(|z| z.exists()) else { return };
    std::thread::spawn(move || {
        let Some(exe) = ensure_extracted(&zip) else { return };
        let config = own_config();
        let mut cmd = Command::new(&exe);
        cmd.args(["--server", "--server-host", "127.0.0.1", "--noautoconnect"]);
        if let Some(c) = &config {
            cmd.arg("--config").arg(c);
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        if let Ok(child) = cmd.spawn() {
            *CHILD.lock() = Some(child);
        }
    });
}

/// Chiude l'OpenRGB avviato da Emberkeys (non tocca un OpenRGB aperto dall'utente).
pub fn stop() {
    if let Some(mut c) = CHILD.lock().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

pub fn is_bundled_running() -> bool {
    CHILD.lock().is_some()
}
