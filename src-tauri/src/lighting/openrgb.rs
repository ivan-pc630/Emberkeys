//! Collegamento a OpenRGB (SDK server, 127.0.0.1:6742) per le tastiere RGB
//! di altre marche. Se OpenRGB non è aperto, Emberkeys riprova ogni pochi secondi.
//!
//! Il client del protocollo SDK di OpenRGB è scritto qui da zero (pochi pacchetti:
//! versione, nome del client, elenco dei dispositivi, modalità diretta, colori dei LED),
//! così Emberkeys non dipende da librerie con licenze incompatibili con la GPL-3.0.

use super::Shared;
use crate::devices::INTERNAL;
use crate::model::{key_by_openrgb_name, key_center, Press};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

const ADDR: ([u8; 4], u16) = ([127, 0, 0, 1], 6742);
/// Versione più alta del protocollo che questo client sa leggere.
const CLIENT_PROTOCOL: u32 = 3;

const REQUEST_CONTROLLER_COUNT: u32 = 0;
const REQUEST_CONTROLLER_DATA: u32 = 1;
const REQUEST_PROTOCOL_VERSION: u32 = 40;
const SET_CLIENT_NAME: u32 = 50;
const DEVICE_LIST_UPDATED: u32 = 100;
const UPDATE_LEDS: u32 = 1050;
const SET_CUSTOM_MODE: u32 = 1100;

const DEVICE_TYPE_KEYBOARD: i32 = 5;

pub fn spawn(shared: Arc<Shared>) {
    std::thread::Builder::new()
        .name("emberkeys-openrgb".into())
        .spawn(move || loop {
            let _ = session(&shared); // OpenRGB chiuso o errore: si riprova
            {
                let mut st = shared.status.write();
                st.openrgb_running = false;
                st.openrgb_keyboards.clear();
            }
            std::thread::sleep(Duration::from_secs(5));
        })
        .expect("thread openrgb");
}

// ---------------------------------------------------------------- protocollo

struct Client {
    stream: TcpStream,
    protocol: u32,
}

impl Client {
    fn connect() -> io::Result<Self> {
        let addr = SocketAddr::from(ADDR);
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_nodelay(true)?;
        let mut c = Client { stream, protocol: 0 };
        c.send(0, REQUEST_PROTOCOL_VERSION, &CLIENT_PROTOCOL.to_le_bytes())?;
        // i server molto vecchi non rispondono: in quel caso si resta al protocollo 0
        c.protocol = match c.recv(REQUEST_PROTOCOL_VERSION) {
            Ok(p) if p.len() >= 4 => u32::from_le_bytes([p[0], p[1], p[2], p[3]]).min(CLIENT_PROTOCOL),
            _ => 0,
        };
        let mut name = b"Emberkeys".to_vec();
        name.push(0);
        c.send(0, SET_CLIENT_NAME, &name)?;
        Ok(c)
    }

    fn send(&mut self, device: u32, id: u32, payload: &[u8]) -> io::Result<()> {
        let mut pkt = Vec::with_capacity(16 + payload.len());
        pkt.extend_from_slice(b"ORGB");
        pkt.extend_from_slice(&device.to_le_bytes());
        pkt.extend_from_slice(&id.to_le_bytes());
        pkt.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        pkt.extend_from_slice(payload);
        self.stream.write_all(&pkt)
    }

    /// Legge pacchetti fino a quello con l'id atteso (ignora gli avvisi "elenco cambiato").
    fn recv(&mut self, want: u32) -> io::Result<Vec<u8>> {
        loop {
            let mut head = [0u8; 16];
            self.stream.read_exact(&mut head)?;
            if &head[0..4] != b"ORGB" {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "intestazione OpenRGB non valida"));
            }
            let id = u32::from_le_bytes([head[8], head[9], head[10], head[11]]);
            let size = u32::from_le_bytes([head[12], head[13], head[14], head[15]]) as usize;
            if size > 16 * 1024 * 1024 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "pacchetto OpenRGB troppo grande"));
            }
            let mut body = vec![0u8; size];
            self.stream.read_exact(&mut body)?;
            if id == want {
                return Ok(body);
            }
            // DEVICE_LIST_UPDATED o altri avvisi: si ignora, l'elenco si rilegge ogni 10 s
            let _ = DEVICE_LIST_UPDATED;
        }
    }

    fn controller_count(&mut self) -> io::Result<u32> {
        self.send(0, REQUEST_CONTROLLER_COUNT, &[])?;
        let p = self.recv(REQUEST_CONTROLLER_COUNT)?;
        Reader::new(&p).u32()
    }

    fn controller(&mut self, index: u32) -> io::Result<Controller> {
        let payload = if self.protocol >= 1 { self.protocol.to_le_bytes().to_vec() } else { vec![] };
        self.send(index, REQUEST_CONTROLLER_DATA, &payload)?;
        let p = self.recv(REQUEST_CONTROLLER_DATA)?;
        Controller::parse(index, &p, self.protocol)
    }

    fn set_custom_mode(&mut self, index: u32) -> io::Result<()> {
        self.send(index, SET_CUSTOM_MODE, &[])
    }

    fn update_leds(&mut self, index: u32, colors: &[[u8; 3]]) -> io::Result<()> {
        let size = 4 + 2 + 4 * colors.len();
        let mut p = Vec::with_capacity(size);
        p.extend_from_slice(&(size as u32).to_le_bytes());
        p.extend_from_slice(&(colors.len() as u16).to_le_bytes());
        for [r, g, b] in colors {
            p.extend_from_slice(&[*r, *g, *b, 0]);
        }
        self.send(index, UPDATE_LEDS, &p)
    }
}

/// Lettore dei dati in formato little-endian del protocollo SDK.
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.data.len());
        let Some(end) = end else {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "dati OpenRGB troncati"));
        };
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u16(&mut self) -> io::Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> io::Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&mut self) -> io::Result<i32> {
        Ok(self.u32()? as i32)
    }
    fn skip(&mut self, n: usize) -> io::Result<()> {
        self.take(n).map(|_| ())
    }
    /// Stringa: lunghezza u16 (terminatore compreso) e testo.
    fn string(&mut self) -> io::Result<String> {
        let len = self.u16()? as usize;
        let raw = self.take(len)?;
        let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
        Ok(String::from_utf8_lossy(raw).into_owned())
    }
}

struct Controller {
    index: u32,
    device_type: i32,
    name: String,
    leds: Vec<String>,
}

impl Controller {
    fn parse(index: u32, p: &[u8], protocol: u32) -> io::Result<Self> {
        let mut r = Reader::new(p);
        r.u32()?; // dimensione dei dati
        let device_type = r.i32()?;
        let name = r.string()?;
        if protocol >= 1 {
            r.string()?; // produttore
        }
        for _ in 0..4 {
            r.string()?; // descrizione, versione, seriale, posizione
        }
        let modes = r.u16()?;
        r.i32()?; // modalità attiva
        for _ in 0..modes {
            r.string()?; // nome
            r.skip(4 * 2)?; // valore, flag
            r.skip(4 * 2)?; // velocità min/max
            if protocol >= 3 {
                r.skip(4 * 2)?; // luminosità min/max
            }
            r.skip(4 * 2)?; // colori min/max
            r.skip(4)?; // velocità
            if protocol >= 3 {
                r.skip(4)?; // luminosità
            }
            r.skip(4 * 2)?; // direzione, modalità colore
            let n = r.u16()? as usize;
            r.skip(4 * n)?;
        }
        let zones = r.u16()?;
        for _ in 0..zones {
            r.string()?; // nome
            r.skip(4)?; // tipo
            r.skip(4 * 3)?; // LED min/max/numero
            let matrix = r.u16()? as usize;
            r.skip(matrix)?; // altezza, larghezza e mappa
        }
        let leds = r.u16()?;
        let mut names = Vec::with_capacity(leds as usize);
        for _ in 0..leds {
            names.push(r.string()?);
            r.skip(4)?; // valore
        }
        Ok(Controller { index, device_type, name, leds: names })
    }
}

// ---------------------------------------------------------------- invio colori

/// Posizione (x, y normalizzati) di ogni LED di una tastiera OpenRGB, ricavata dal nome del tasto.
struct Target {
    index: u32,
    positions: Vec<(f64, f64, Option<usize>)>,
}

fn session(shared: &Arc<Shared>) -> io::Result<()> {
    let mut client = Client::connect()?;
    shared.status.write().openrgb_running = true;

    let mut targets: Vec<Target> = vec![];
    let mut refreshed = Instant::now() - Duration::from_secs(60);
    let mut last_send = Instant::now();

    loop {
        if refreshed.elapsed() > Duration::from_secs(10) {
            refreshed = Instant::now();
            targets.clear();
            let mut names = vec![];
            let count = client.controller_count()?;
            for i in 0..count {
                let c = client.controller(i)?;
                if c.device_type != DEVICE_TYPE_KEYBOARD {
                    continue;
                }
                // la HyperX la gestisce già il driver interno
                if INTERNAL.iter().any(|m| c.name.to_lowercase().contains(&m.name.to_lowercase())) {
                    continue;
                }
                client.set_custom_mode(c.index)?;
                let n = c.leds.len().max(1);
                let positions = c
                    .leds
                    .iter()
                    .enumerate()
                    .map(|(i, led)| match key_by_openrgb_name(led) {
                        Some(k) => {
                            let (x, y) = key_center(k);
                            (x, y, Some(k))
                        }
                        None => (i as f64 / n as f64, 0.5, None),
                    })
                    .collect();
                names.push(c.name.clone());
                targets.push(Target { index: c.index, positions });
            }
            shared.status.write().openrgb_keyboards = names;
        }

        let s = shared.settings.read().clone();
        let presses: Vec<Press> = shared.live_presses(&s);
        let interval = if s.needs_animation() || !presses.is_empty() { 33 } else { 250 };
        std::thread::sleep(Duration::from_millis(interval).saturating_sub(last_send.elapsed()));
        last_send = Instant::now();
        if targets.is_empty() {
            continue;
        }
        let t = shared.now();
        for tg in &targets {
            let colors: Vec<[u8; 3]> =
                tg.positions.iter().map(|&(x, y, k)| s.color_at(x, y, k, t, &presses).bytes()).collect();
            client.update_leds(tg.index, &colors)?;
        }
    }
}
