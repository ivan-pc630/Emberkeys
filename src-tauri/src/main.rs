// Emberkeys: luci, rimappatura e macro per le tastiere, su macOS e Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod devices;
mod keys;
mod lighting;
mod model;
mod mouse;
mod store;

use keys::KeyShared;
use lighting::{LightStatus, Shared};
use model::LightSettings;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use store::{KeyboardConfig, KeyboardConfigs, Macro};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, State, WindowEvent};

struct App {
    light: Arc<Shared>,
    keys: Arc<KeyShared>,
    mouse: Arc<mouse::MouseShared>,
    profiles: Mutex<BTreeMap<String, LightSettings>>,
    general: Mutex<store::General>,
    openrgb_zip: Mutex<Option<std::path::PathBuf>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    platform: &'static str,
    settings: LightSettings,
    profiles: Vec<String>,
    macros: Vec<Macro>,
    keyboards: Vec<devices::Keyboard>,
    configs: KeyboardConfigs,
    light: LightStatus,
    permissions: keys::Permissions,
    general: store::General,
    mouse: mouse::MouseStatus,
    mouse_settings: Option<mouse::MouseSettings>,
}

#[tauri::command]
fn get_state(app: State<App>) -> Snapshot {
    Snapshot {
        platform: if cfg!(target_os = "macos") { "macos" } else if cfg!(windows) { "windows" } else { "linux" },
        settings: app.light.settings.read().clone(),
        profiles: app.profiles.lock().keys().cloned().collect(),
        macros: app.keys.macros.read().clone(),
        keyboards: app.keys.keyboards.read().clone(),
        configs: app.keys.configs.read().clone(),
        light: {
            let mut l = app.light.status.read().clone();
            l.openrgb_bundled = lighting::openrgb_host::is_bundled_running();
            l
        },
        permissions: app.keys.permissions.read().clone(),
        general: app.general.lock().clone(),
        mouse: app.mouse.status.read().clone(),
        mouse_settings: app.mouse.settings.read().clone(),
    }
}

#[tauri::command]
fn set_mouse(app: State<App>, settings: mouse::MouseSettings) {
    store::save("mouse.json", &settings);
    app.mouse.set(settings);
}

#[tauri::command]
fn get_mouse_actions() -> Vec<mouse::Action> {
    mouse::actions()
}

#[tauri::command]
fn set_mouse_buttons(app: State<App>, buttons: Vec<(usize, String)>) -> Result<(), String> {
    app.mouse.set_buttons(buttons)
}

#[tauri::command]
fn set_openrgb_builtin(app: State<App>, enabled: bool) {
    let mut g = app.general.lock();
    g.openrgb_builtin = enabled;
    store::save("general.json", &*g);
    if enabled {
        lighting::openrgb_host::start(app.openrgb_zip.lock().clone());
    } else {
        lighting::openrgb_host::stop();
    }
}

#[tauri::command]
fn save_to_keyboard(app: State<App>, profile: u8) -> Result<(), String> {
    if !(1..=3).contains(&profile) {
        return Err("profilo non valido".into());
    }
    let mut st = app.light.status.write();
    if st.onboard_busy {
        return Err("salvataggio già in corso".into());
    }
    st.onboard_busy = true;
    st.onboard_ok = None;
    st.onboard_message = None;
    drop(st);
    *app.light.onboard_request.lock() = Some(profile);
    Ok(())
}

#[tauri::command]
fn get_preview(app: State<App>) -> Vec<Vec<[u8; 3]>> {
    app.light.preview.read().clone()
}

#[tauri::command]
fn set_settings(app: State<App>, settings: LightSettings) {
    *app.light.settings.write() = settings.clone();
    std::thread::spawn(move || store::save("current.json", &settings));
}

#[tauri::command]
fn save_profile(app: State<App>, name: String) -> Vec<String> {
    let name = name.trim().to_string();
    let mut p = app.profiles.lock();
    if !name.is_empty() {
        let mut s = app.light.settings.read().clone();
        s.enabled = true;
        s.mouse = app.mouse.settings.read().clone();
        p.insert(name, s);
        store::save("profiles.json", &*p);
    }
    p.keys().cloned().collect()
}

#[tauri::command]
fn load_profile(app: State<App>, name: String) -> Option<LightSettings> {
    let mut s = app.profiles.lock().get(&name).cloned()?;
    // i profili salvati prima del supporto al mouse non lo toccano
    if let Some(m) = s.mouse.take() {
        store::save("mouse.json", &m);
        app.mouse.set(m);
    }
    *app.light.settings.write() = s.clone();
    store::save("current.json", &s);
    Some(s)
}

#[tauri::command]
fn delete_profile(app: State<App>, name: String) -> Vec<String> {
    let mut p = app.profiles.lock();
    p.remove(&name);
    store::save("profiles.json", &*p);
    p.keys().cloned().collect()
}

#[tauri::command]
fn set_macros(app: State<App>, macros: Vec<Macro>) {
    *app.keys.macros.write() = macros.clone();
    store::save("macros.json", &macros);
}

#[tauri::command]
fn set_keyboard_config(app: State<App>, id: String, config: KeyboardConfig) {
    let mut c = app.keys.configs.write();
    c.insert(id, config);
    store::save("keyboards.json", &*c);
    #[cfg(target_os = "macos")]
    if app.general.lock().keep_mac_keys {
        let _ = keys::agent::install(&c);
    }
    drop(c);
    app.keys.mark_dirty();
}

#[tauri::command]
fn set_keep_mac_keys(app: State<App>, enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if enabled {
            keys::agent::install(&app.keys.configs.read())?;
        } else {
            keys::agent::uninstall();
        }
    }
    let mut g = app.general.lock();
    g.keep_mac_keys = enabled;
    store::save("general.json", &*g);
    Ok(())
}

#[tauri::command]
fn open_privacy(which: String) {
    keys::open_privacy(&which);
}

#[tauri::command]
fn open_url(url: String) {
    // l'interfaccia apre solo pagine web e le pagine delle Impostazioni di macOS
    let lower = url.to_ascii_lowercase();
    let allowed = lower.starts_with("https://")
        || (cfg!(target_os = "macos") && lower.starts_with("x-apple.systempreferences:"));
    if !allowed {
        return;
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&url).spawn();
    // senza passare da cmd.exe, che interpreterebbe & e | nell'indirizzo
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn();
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    // avviata da launchd solo per riapplicare i tasti: nessuna finestra, esce subito
    #[cfg(target_os = "macos")]
    if std::env::args().any(|a| a == "--apply-keys") {
        keys::agent::run_once();
        return;
    }
    let settings = store::load_settings();
    let light = Shared::new(settings);
    let keys = KeyShared::new(store::load_keyboard_configs(), store::load_macros());
    lighting::start(light.clone());
    keys::start(keys.clone(), light.clone());
    let mouse = mouse::MouseShared::new(store::load("mouse.json"));
    mouse::start(mouse.clone(), light.clone());

    let start_hidden = std::env::args().any(|a| a == "--hidden");

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .manage(App {
            light: light.clone(),
            keys,
            mouse,
            profiles: Mutex::new(store::load_profiles()),
            general: Mutex::new(store::load_general()),
            openrgb_zip: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_preview,
            set_settings,
            set_mouse,
            get_mouse_actions,
            set_mouse_buttons,
            save_profile,
            load_profile,
            delete_profile,
            set_macros,
            set_keyboard_config,
            open_privacy,
            open_url,
            set_openrgb_builtin,
            set_keep_mac_keys,
            save_to_keyboard
        ])
        .setup(move |app| {
            // servizio "tasti Mac sempre attivi": aggiornato a ogni avvio (percorso dell'app)
            #[cfg(target_os = "macos")]
            {
                let state = app.state::<App>();
                if state.general.lock().keep_mac_keys {
                    let _ = keys::agent::install(&state.keys.configs.read());
                }
            }
            // avvio automatico all'accesso (nascosta, solo icona nella barra dei menu)
            {
                use tauri_plugin_autostart::ManagerExt;
                let al = app.autolaunch();
                if !al.is_enabled().unwrap_or(false) {
                    if let Err(e) = al.enable() {
                        store::log(&format!("avvio automatico non attivato: {e}"));
                    }
                }
                #[cfg(target_os = "macos")]
                keys::agent::tag_login_item();
            }
            // OpenRGB incluso: per le tastiere RGB di altre marche
            let zip = app.path().resolve("openrgb.zip", tauri::path::BaseDirectory::Resource).ok();
            let state = app.state::<App>();
            *state.openrgb_zip.lock() = zip.clone();
            if state.general.lock().openrgb_builtin {
                lighting::openrgb_host::start(zip);
            }
            // icona nella barra dei menu / area di notifica
            let open = MenuItem::with_id(app, "open", "Apri Emberkeys", true, None::<&str>)?;
            let enabled = light.settings.read().enabled;
            let toggle = CheckMenuItem::with_id(app, "toggle", "Luci personalizzate", true, enabled, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Esci da Emberkeys", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &sep, &quit])?;
            let l2 = light.clone();
            let toggle2 = toggle.clone();
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Emberkeys")
                .menu(&menu)
                .on_menu_event(move |app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "toggle" => {
                        let mut s = l2.settings.write();
                        s.enabled = !s.enabled;
                        let _ = toggle2.set_checked(s.enabled);
                        store::save("current.json", &*s);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            if start_hidden {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|w, ev| {
            // chiudere la finestra non ferma le luci: Emberkeys resta nella barra dei menu
            if let WindowEvent::CloseRequested { api, .. } = ev {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("avvio di Emberkeys")
        .run(|app, ev| {
            if let tauri::RunEvent::Exit = ev {
                lighting::openrgb_host::stop();
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = ev {
                show_main(app);
            }
            let _ = (app, ev);
        });
}
