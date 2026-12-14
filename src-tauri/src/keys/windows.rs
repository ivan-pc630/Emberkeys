//! Windows: hook di tastiera a basso livello per rimappatura, tasti F multimediali,
//! macro ed effetto reattivo. Le rimappature valgono per tutte le tastiere quando
//! almeno una tastiera collegata le ha attive (Windows non dice da quale tastiera
//! arriva un tasto in questo tipo di hook).
//! NOTA: questa parte non è ancora stata provata su un PC Windows reale.

use super::{find_macro, site_url, KeyShared, Permissions};
use crate::devices::Keyboard;
use crate::lighting::Shared;
use crate::store::{KeyboardConfigs, Macro, MacroAction};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug)]
enum Out {
    Key(u16),
    Combo(Vec<u16>),
}

struct Ctx {
    keys: Arc<KeyShared>,
    light: Arc<Shared>,
}

static CTX: OnceLock<Ctx> = OnceLock::new();
static REMAP: OnceLock<RwLock<HashMap<u16, Out>>> = OnceLock::new();

fn remap() -> &'static RwLock<HashMap<u16, Out>> {
    REMAP.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn permissions() -> Permissions {
    Permissions { accessibility: true, input_monitoring: true, listening: false }
}

pub fn open_privacy(_: &str) {}

pub fn apply_remaps(configs: &KeyboardConfigs, keyboards: &[Keyboard]) {
    let mut m: HashMap<u16, Out> = HashMap::new();
    for k in keyboards.iter().filter(|k| !k.built_in) {
        let Some(c) = configs.get(&k.id) else { continue };
        if c.mac_modifiers {
            m.insert(VK_LWIN.0, Out::Key(VK_LMENU.0));
            m.insert(VK_LMENU.0, Out::Key(VK_LWIN.0));
            m.insert(VK_RMENU.0, Out::Key(VK_RWIN.0));
            m.insert(VK_RWIN.0, Out::Key(VK_RMENU.0));
        }
        if c.menu_as_option {
            m.insert(VK_APPS.0, Out::Key(VK_RMENU.0));
        }
        if c.iso_key_on_right_control {
            m.insert(VK_RCONTROL.0, Out::Key(VK_OEM_102.0));
        }
        if c.mac_function_keys {
            m.insert(VK_F3.0, Out::Combo(vec![VK_LWIN.0, VK_TAB.0])); // visualizzazione attività
            m.insert(VK_F4.0, Out::Combo(vec![VK_LWIN.0, b'S' as u16])); // ricerca
            m.insert(VK_F5.0, Out::Combo(vec![VK_LWIN.0, b'H' as u16])); // dettatura
            m.insert(VK_F7.0, Out::Key(VK_MEDIA_PREV_TRACK.0));
            m.insert(VK_F8.0, Out::Key(VK_MEDIA_PLAY_PAUSE.0));
            m.insert(VK_F9.0, Out::Key(VK_MEDIA_NEXT_TRACK.0));
            m.insert(VK_F10.0, Out::Key(VK_VOLUME_MUTE.0));
            m.insert(VK_F11.0, Out::Key(VK_VOLUME_DOWN.0));
            m.insert(VK_F12.0, Out::Key(VK_VOLUME_UP.0));
        }
    }
    *remap().write() = m;
}

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
}

fn down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Codice tasto virtuale -> codice HID (per l'effetto reattivo).
fn vk_to_hid(vk: u16) -> u32 {
    match vk {
        0x41..=0x5A => {
            // A..Z in ordine alfabetico: HID 0x04..0x1D
            0x04 + (vk - 0x41) as u32
        }
        0x31..=0x39 => 0x1E + (vk - 0x31) as u32,
        0x30 => 0x27,
        v if v == VK_RETURN.0 => 0x28,
        v if v == VK_ESCAPE.0 => 0x29,
        v if v == VK_BACK.0 => 0x2A,
        v if v == VK_TAB.0 => 0x2B,
        v if v == VK_SPACE.0 => 0x2C,
        v if v == VK_OEM_MINUS.0 => 0x2D,
        v if v == VK_OEM_PLUS.0 => 0x2E,
        v if v == VK_OEM_4.0 => 0x2F,
        v if v == VK_OEM_6.0 => 0x30,
        v if v == VK_OEM_5.0 => 0x31,
        v if v == VK_OEM_1.0 => 0x33,
        v if v == VK_OEM_7.0 => 0x34,
        v if v == VK_OEM_COMMA.0 => 0x36,
        v if v == VK_OEM_PERIOD.0 => 0x37,
        v if v == VK_OEM_2.0 => 0x38,
        v if v == VK_CAPITAL.0 => 0x39,
        v if v == VK_LCONTROL.0 => 0xE0,
        v if v == VK_LSHIFT.0 => 0xE1,
        v if v == VK_LMENU.0 => 0xE2,
        v if v == VK_LWIN.0 => 0xE3,
        v if v == VK_RCONTROL.0 => 0xE4,
        v if v == VK_RSHIFT.0 => 0xE5,
        v if v == VK_RMENU.0 => 0xE6,
        v if v == VK_APPS.0 => 0x65,
        _ => 0,
    }
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
    if info.flags.0 & LLKHF_INJECTED.0 != 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }
    let vk = info.vkCode as u16;
    let msg = wparam.0 as u32;
    let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let Some(ctx) = CTX.get() else { return CallNextHookEx(None, code, wparam, lparam) };

    if is_down {
        if ctx.light.settings.read().reactive {
            ctx.light.key_pressed(vk_to_hid(vk));
        }
        // macro
        let name = match vk {
            0x41..=0x5A => Some(((vk as u8) as char).to_ascii_lowercase().to_string()),
            0x30..=0x39 => Some(((vk as u8) as char).to_string()),
            _ => None,
        };
        if let Some(name) = name {
            let m = find_macro(
                &ctx.keys.macros.read(),
                &name,
                down(VK_CONTROL.0),
                down(VK_MENU.0),
                down(VK_LWIN.0) || down(VK_RWIN.0),
                down(VK_SHIFT.0),
            );
            if let Some(m) = m {
                std::thread::spawn(move || run_macro(&m));
                return LRESULT(1);
            }
        }
    }

    // rimappatura
    if let Some(out) = remap().read().get(&vk).cloned() {
        match out {
            Out::Key(k) => send(&[key_input(k, !is_down)]),
            Out::Combo(keys) => {
                if is_down {
                    let mut v: Vec<INPUT> = keys.iter().map(|&k| key_input(k, false)).collect();
                    v.extend(keys.iter().rev().map(|&k| key_input(k, true)));
                    send(&v);
                }
            }
        }
        return LRESULT(1);
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub fn start_events(keys: Arc<KeyShared>, light: Arc<Shared>) {
    let _ = CTX.set(Ctx { keys: keys.clone(), light });
    std::thread::Builder::new()
        .name("emberkeys-hook".into())
        .spawn(move || unsafe {
            let Ok(h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) else { return };
            keys.permissions.write().listening = true;
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnhookWindowsHookEx(h);
        })
        .expect("thread hook");
}

fn set_clipboard(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = (|| {
            let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok()?;
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(13 /* CF_UNICODETEXT */, HANDLE(h.0)).ok()
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

fn shell_open(target: &str) {
    unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

fn run_macro(m: &Macro) {
    match m.action {
        MacroAction::App => shell_open(&m.value),
        MacroAction::Sito => shell_open(&site_url(&m.value)),
        MacroAction::Testo => {
            if set_clipboard(&m.value) {
                std::thread::sleep(Duration::from_millis(60));
                send(&[
                    key_input(VK_CONTROL.0, false),
                    key_input(b'V' as u16, false),
                    key_input(b'V' as u16, true),
                    key_input(VK_CONTROL.0, true),
                ]);
            }
        }
    }
}
