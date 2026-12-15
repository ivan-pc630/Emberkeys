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
        fn hx_set_report(buf: *const u8, windex: i32) -> i32;
        fn hx_get_report(out: *mut u8, windex: i32) -> i32;
    }
    pub struct Device {
        /// interfaccia a cui mandare i comandi della memoria interna (scelta al primo salvataggio)
        windex: Option<i32>,
    }
    impl Device {
        pub fn open(vid: u16, pid: u16) -> Option<Device> {
            (unsafe { hx_open(vid as i32, pid as i32) } == 1).then_some(Device { windex: None })
        }
        pub fn send(&mut self, colors: &[[u8; 3]; LED_COUNT]) -> bool {
            let _ = packets; // il driver C costruisce gli stessi pacchetti
            let flat: Vec<u8> = colors.iter().flatten().copied().collect();
            unsafe { hx_send_frame(flat.as_ptr()) == 0 }
        }
        /// Su Windows NGENUITY usa l'interfaccia 3; le luci dal vivo funzionano anche con la 0.
        /// Si prova la 3 e poi la 0 con un comando di sola lettura (info dispositivo).
        fn pick(&mut self) -> Option<i32> {
            if self.windex.is_none() {
                for w in [3, 0] {
                    self.windex = Some(w);
                    if super::onboard::probe(self) {
                        return Some(w);
                    }
                }
                self.windex = None;
            }
            self.windex
        }
        pub fn set_report(&mut self, p: &[u8; 64]) -> bool {
            match self.windex {
                Some(w) => unsafe { hx_set_report(p.as_ptr(), w) == 0 },
                None => self.pick().is_some() && unsafe { hx_set_report(p.as_ptr(), self.windex.unwrap()) == 0 },
            }
        }
        pub fn get_report(&mut self) -> Option<[u8; 64]> {
            let w = self.windex?;
            let mut out = [0u8; 64];
            (unsafe { hx_get_report(out.as_mut_ptr(), w) } == 64).then_some(out)
        }
        pub fn prepare_onboard(&mut self) -> bool {
            self.pick().is_some()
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
        pub fn set_report(&mut self, p: &[u8; 64]) -> bool {
            let mut buf = [0u8; 65];
            buf[1..].copy_from_slice(p);
            self.dev.send_feature_report(&buf).is_ok()
        }
        pub fn get_report(&mut self) -> Option<[u8; 64]> {
            let mut buf = [0u8; 65]; // byte 0 = report ID 0
            let n = self.dev.get_feature_report(&mut buf).ok()?;
            let mut out = [0u8; 64];
            // hidapi su Windows restituisce anche il report ID in testa
            match n {
                65 => out.copy_from_slice(&buf[1..65]),
                64 => out.copy_from_slice(&buf[..64]),
                _ => return None,
            }
            Some(out)
        }
        pub fn prepare_onboard(&mut self) -> bool {
            super::onboard::probe(self)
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

/// Salvataggio delle luci nella memoria interna (3 profili), come fa HyperX NGENUITY.
/// Protocollo ricavato da una cattura USB di NGENUITY: vedi docs/hyperx-onboard-protocol.md.
pub mod onboard {
    use super::{Device, LED_COUNT};
    use std::time::{Duration, Instant};

    const COMMIT: u8 = 0x02;
    const INFO: u8 = 0x05;

    /// Fotogrammi massimi di un'animazione: la memoria tiene 1024 pacchetti (64 KB),
    /// cioè 204 fotogrammi da 5 pacchetti (provato sulla tastiera: 205 viene rifiutato).
    pub const MAX_FRAMES: usize = 204;

    /// Durata in secondi di un fotogramma salvato con il valore `v` (misurata: v ms + ~16,5 ms).
    pub fn frame_seconds(v: u8) -> f64 {
        (v as f64 + 16.5) / 1000.0
    }

    /// Effetto "a pressione" calcolato dalla tastiera stessa (il solo tipo di effetto
    /// interattivo che la memoria interna conserva).
    #[derive(Clone, Copy, Debug)]
    pub struct Trigger {
        /// 0x04 = Fade (solo il tasto premuto), 0x05 = Explosion (si allarga), 0x06 = Flame
        pub kind: u8,
        pub color: [u8; 3],
        /// colore casuale a ogni pressione
        pub random: bool,
        /// velocità invertita: 0x00 = più veloce, 0xFF = più lento (0x3F ≈ 3 s per Fade)
        pub speed: u8,
    }

    fn header(cmd: u8, npkt: u16) -> [u8; 64] {
        let mut h = [0u8; 64];
        h[0] = 0x04;
        h[1] = cmd;
        h[8..10].copy_from_slice(&npkt.to_le_bytes());
        h
    }

    /// Attende la risposta del dispositivo a un comando: eco con byte 3 = 01.
    fn wait_echo(dev: &mut Device, cmd: u8) -> Option<[u8; 64]> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(8));
            if let Some(r) = dev.get_report() {
                if r[0] == 0x04 && r[1] == cmd && r[3] == 0x01 {
                    return Some(r);
                }
            }
        }
        None
    }

    /// Comando di sola lettura (info dispositivo): controlla che la tastiera parli
    /// questo protocollo prima di scriverci qualcosa.
    pub fn probe(dev: &mut Device) -> bool {
        if !dev.set_report(&header(INFO, 1)) || wait_echo(dev, INFO).is_none() {
            return false;
        }
        match dev.get_report() {
            // contiene vendor 03F0 e product 0C8E (little-endian) nella versione HP
            Some(r) => r[0] == 0x40,
            None => false,
        }
    }

    /// Una scrittura: intestazione, pacchetti dati, conferma con somma di controllo.
    fn write_block(dev: &mut Device, cmd: u8, data: &[[u8; 64]]) -> Result<(), String> {
        if !dev.set_report(&header(cmd, data.len() as u16)) {
            return Err(format!("comando {cmd:02X} non inviato"));
        }
        // la tastiera prepara la memoria (cancellazione) dopo l'intestazione: NGENUITY aspetta
        // la sua notifica, che su macOS non leggiamo; i dati inviati prima andrebbero persi
        std::thread::sleep(Duration::from_millis(600));
        wait_echo(dev, cmd).ok_or_else(|| format!("la tastiera non ha confermato il comando {cmd:02X}"))?;
        let mut sum: u32 = 0;
        for p in data {
            if !dev.set_report(p) {
                return Err(format!("dati del comando {cmd:02X} non inviati"));
            }
            sum = p.iter().fold(sum, |a, &b| a.wrapping_add(b as u32));
            std::thread::sleep(Duration::from_millis(4));
        }
        if !dev.set_report(&header(COMMIT, 0)) {
            return Err("conferma non inviata".into());
        }
        std::thread::sleep(Duration::from_millis(50));
        let r = wait_echo(dev, COMMIT).ok_or("la tastiera non ha confermato il salvataggio")?;
        // somma a 32 bit di tutti i byte dei pacchetti dati
        let got = u32::from_le_bytes([r[4], r[5], r[6], r[7]]);
        if got != sum {
            return Err(format!("somma di controllo diversa per {cmd:02X}: {got:08X} invece di {sum:08X}"));
        }
        std::thread::sleep(Duration::from_millis(15));
        Ok(())
    }

    fn signed(mut p: [u8; 64]) -> [u8; 64] {
        p[62] = 0xAA;
        p[63] = 0x55;
        p
    }

    /// Pacchetto "impostazioni" usato da NGENUITY (indice, luminosità piena, attivo).
    fn settings(index: u8) -> [u8; 64] {
        let mut p = [0u8; 64];
        p[0] = index;
        p[12] = 0xFF;
        p[16] = 0x01;
        signed(p)
    }

    /// Identificatore del tipo di profilo che scrive NGENUITY (sempre lo stesso).
    const LAYOUT_ID: [u8; 16] = [
        0xFE, 0xB5, 0x48, 0x6A, 0x7B, 0x44, 0xF0, 0x44, 0xA0, 0x64, 0xF3, 0x69, 0xBE, 0x67, 0xD0, 0x75,
    ];

    /// Salva nel profilo interno `profile` (1..=3) una sequenza di fotogrammi che la tastiera
    /// ripete in loop (1 fotogramma = colori fissi). `frame_value` regola la durata di ogni
    /// fotogramma (vedi `frame_seconds`).
    pub fn save(
        dev: &mut Device,
        profile: u8,
        frames: &[[[u8; 3]; LED_COUNT]],
        frame_value: u8,
        trigger: Option<Trigger>,
    ) -> Result<(), String> {
        if !(1..=3).contains(&profile) {
            return Err("profilo non valido".into());
        }
        if frames.is_empty() || frames.len() > MAX_FRAMES {
            return Err("numero di fotogrammi non valido".into());
        }
        if !dev.prepare_onboard() {
            return Err("la tastiera non risponde ai comandi della memoria interna".into());
        }
        let hi = 0x10 * (profile + 1); // 0x20, 0x30, 0x40
        let index = profile - 1;

        // 1. fotogrammi: 5 pacchetti da 16 LED [0x80, R, G, B] per ogni fotogramma
        let mut table = Vec::with_capacity(5 * frames.len());
        for colors in frames {
            for pk in 0..5 {
                let mut b = [0u8; 64];
                for k in 0..16 {
                    let led = pk * 16 + k;
                    b[k * 4] = 0x80;
                    if led < LED_COUNT {
                        b[k * 4 + 1..k * 4 + 4].copy_from_slice(&colors[led]);
                    }
                }
                table.push(b);
            }
        }
        write_block(dev, (0x30 + hi) | 0x03, &table)?;

        // 2. effetto: sequenza di fotogrammi (durata e numero)
        let n = frames.len() as u16;
        let mut eff = [0u8; 64];
        eff[0] = 0x08;
        eff[59] = frame_value;
        eff[60] = (n >> 8) as u8;
        eff[61] = (n & 0xFF) as u8;
        // secondo pacchetto: effetto a pressione (tipo, colore, casuale, velocità)
        let mut trig = [0u8; 64];
        if let Some(t) = trigger {
            trig[0] = t.kind;
            trig[1..4].copy_from_slice(&t.color);
            trig[5..8].copy_from_slice(&t.color);
            trig[57] = t.random as u8;
            trig[59] = t.speed;
        }
        write_block(dev, hi | 0x03, &[signed(eff), signed(trig)])?;

        // 3. identificatori del profilo
        let mut ids = [0u8; 64];
        ids[..16].copy_from_slice(&LAYOUT_ID);
        ids[32..48].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        write_block(dev, hi | 0x09, &[ids, signed([0u8; 64])])?;

        // 4. impostazioni del profilo e profilo attivo
        write_block(dev, hi | 0x07, &[settings(index)])?;
        write_block(dev, 0x57, &[settings(index)])?;

        // 5. tabella tasti/macro del profilo: vuota
        let mut keys = vec![[0u8; 64]; 19];
        keys[18] = signed([0u8; 64]);
        write_block(dev, hi | 0x01, &keys)?;

        // 6. chiusura (numero di profili)
        write_block(dev, 0x67, &[settings(3)])?;
        Ok(())
    }
}
