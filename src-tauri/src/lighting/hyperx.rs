//! Driver LED della HyperX Alloy Origins 60.
//! Protocollo (da OpenRGB e hyperrust): un pacchetto di inizio e 5 pacchetti da 16 LED,
//! inviati come "feature report" da 64 byte. Va ripetuto spesso, altrimenti la
//! tastiera torna al suo effetto interno.

pub const LED_COUNT: usize = 71;

fn packets(colors: &[[u8; 3]; LED_COUNT]) -> Vec<[u8; 64]> {
    let mut out = Vec::with_capacity(6);
    let mut init = [0u8; 64];
    init[0] = 0x04;
    init[1] = 0xF2;
    init[8] = 0x05;
    out.push(init);
    for p in 0..5 {
        let mut b = [0u8; 64];
        for k in 0..16 {
            let led = p * 16 + k;
            b[k * 4] = 0x81;
            if led < LED_COUNT {
                b[k * 4 + 1..k * 4 + 4].copy_from_slice(&colors[led]);
            }
        }
        out.push(b);
    }
    out
}

// ---------- macOS: richieste di controllo USB tramite IOKit (native/hxusb.c) ----------
#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    extern "C" {
        fn hx_open(vid: i32, pid: i32) -> i32;
        fn hx_send_frame(rgb: *const u8) -> i32;
        fn hx_close();
    }
    pub struct Device;
    impl Device {
        pub fn open(vid: u16, pid: u16) -> Option<Device> {
            (unsafe { hx_open(vid as i32, pid as i32) } == 1).then_some(Device)
        }
        pub fn send(&mut self, colors: &[[u8; 3]; LED_COUNT]) -> bool {
            let _ = packets; // il driver C costruisce gli stessi pacchetti
            let flat: Vec<u8> = colors.iter().flatten().copied().collect();
            unsafe { hx_send_frame(flat.as_ptr()) == 0 }
        }
    }
    impl Drop for Device {
        fn drop(&mut self) {
            unsafe { hx_close() }
        }
    }
}

// ---------- Windows (e altri): feature report tramite hidapi ----------
#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    pub struct Device {
        dev: hidapi::HidDevice,
    }
    impl Device {
        pub fn open(vid: u16, pid: u16) -> Option<Device> {
            let api = hidapi::HidApi::new().ok()?;
            let mut list: Vec<_> = api.device_list().filter(|d| d.vendor_id() == vid && d.product_id() == pid).collect();
            // OpenRGB usa l'interfaccia 3 su Windows; poi le collezioni "vendor", poi le altre
            list.sort_by_key(|d| match (d.interface_number(), d.usage_page()) {
                (3, _) => 0,
                (_, p) if p >= 0xFF00 => 1,
                (0, _) => 2,
                _ => 3,
            });
            for info in list {
                if let Ok(dev) = info.open_device(&api) {
                    let mut d = Device { dev };
                    if d.send(&[[0, 0, 0]; LED_COUNT]) {
                        return Some(d);
                    }
                }
            }
            None
        }
        pub fn send(&mut self, colors: &[[u8; 3]; LED_COUNT]) -> bool {
            for p in packets(colors) {
                let mut buf = [0u8; 65]; // byte 0 = report ID 0
                buf[1..].copy_from_slice(&p);
                if self.dev.send_feature_report(&buf).is_err() {
                    return false;
                }
            }
            true
        }
    }
}

pub use imp::Device;
