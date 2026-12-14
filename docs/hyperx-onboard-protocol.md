# HyperX Alloy Origins 60 (HP, 03F0:0C8E) — salvataggio luci nei profili interni

Ricavato dalla cattura `hyperx-onboard.pcapng` (USBPcap, bus 2, indirizzo dispositivo 1),
registrata il 2026-12-14 mentre **HyperX NGENUITY (Legacy)** salvava:

| Profilo | Contenuto                               | Ora salvataggio (locale) | Frame iniziale |
|---------|-----------------------------------------|--------------------------|----------------|
| 1       | tutti i tasti rosso fisso `FF0000`      | 20:39:50.021             | 22827          |
| 2       | tutti i tasti blu fisso `0000FF`        | 20:40:14.169             | 28611          |
| 3       | tutto spento, solo Esc verde `00FF00`   | 20:40:54.948             | 38063          |

Filtro Wireshark utile:
`usb.bus_id==2 && usb.device_address==1 && (usbhid.setup.bRequest==9 || usbhid.setup.bRequest==1)`

## 1. Trasporto

* Stesso canale del protocollo "live": **interfaccia 3** (`wIndex=3`), feature report
  **ID 0** (`wValue=0x0300`), 64 byte, `SET_REPORT` (bRequest 0x09) dall'host e
  `GET_REPORT` (bRequest 0x01) per leggere le risposte.
* Non c'è report ID nel payload: il primo byte è già il comando.
* Su EP 0x82 (interrupt IN, 8 byte) arriva una notifica dopo quasi ogni SET_REPORT; NGENUITY
  non sembra usarla per il protocollo (l'handshake passa tutto per GET_REPORT).

## 2. Pacchetto comando (header)

```
byte: 0  1    2  3  4  5  6  7  8      9..63
      04 CMD  00 00 00 00 00 00 NPKT   00…
```

* `04` = classe "comando"; `CMD` = operazione + area (vedi §4).
* `NPKT` (byte 8) = numero di pacchetti dati da 64 byte che seguono (o da leggere).
  Il comando live che già conosci `04 F2 … [8]=05` segue la stessa regola: 5 pacchetti LED.

### Risposta all'header (GET_REPORT)
Il dispositivo fa eco al comando con **byte 3 = `01`** (accettato/pronto):
```
SET  04 53 00 00 00 00 00 00 05 00 …
GET  04 53 00 01 00 00 00 00 05 00 …
```

## 3. Blocchi dati, fine blocco e checksum

Ogni scrittura è una transazione:

1. `SET 04 CMD … NPKT` → `GET` eco con byte3=01
2. `NPKT` × `SET` pacchetto dati da 64 byte
3. `SET 04 02 00 …` (**fine blocco / commit**)
4. `GET` → `04 02 00 01 <CKlo> <CKhi> 00 …`

**Checksum** = somma a 16 bit (little-endian nella risposta) di **tutti i byte dati** del
blocco (header escluso). Il dispositivo la calcola e la restituisce; NGENUITY la confronta.
Verificato su tutti i blocchi della cattura:

| Blocco                         | Somma calcolata | Risposta del dispositivo     |
|--------------------------------|-----------------|------------------------------|
| colori P1 (63×FF + 80×80)      | `0x66C1`        | `04 02 00 01 C1 66`          |
| colori P3 (1×FF + 80×80)       | `0x28FF`        | (risposta non estratta)      |
| effetto `08…22 00 01 AA 55`    | `0x0229`        | `04 02 00 01 29 02`          |
| GUID P1                        | `0x11D1`        | `04 02 00 01 D1 11`          |
| GUID P2                        | `0x1233`        | `04 02 00 01 33 12`          |
| impostazioni profilo 1 (`…FF…01 AA55`) | `0x01FF` | `04 02 00 01 FF 01`        |
| 19 pacchetti a zero + `AA55`   | `0x00FF`        | `04 02 00 01 FF 00`          |

Non c'è un CRC dentro i pacchetti: l'integrità passa solo da questa somma.
**Firma finale:** i blocchi di configurazione (tutti tranne la tabella colori) finiscono
con `AA 55` negli ultimi due byte (62–63) dell'**ultimo** pacchetto del blocco.

## 4. Mappa dei comandi

`CMD` = nibble alto (area) + nibble basso (operazione). Con `p` = profilo 1..3:

| CMD                  | NPKT | Direzione | Significato (dedotto)                                   |
|----------------------|------|-----------|---------------------------------------------------------|
| `0x02`               | 0    | W         | fine blocco / commit; la risposta porta il checksum     |
| `0x05`               | 1    | R         | info dispositivo (vedi §7)                              |
| `0x(1+p)1`           | 19   | W         | tabella da 19 pacchetti (tasti/macro?), qui tutta a zero |
| `0x(1+p)2`           | 2    | R         | legge il blocco effetto del profilo                     |
| `0x(1+p)3`           | 2    | W         | scrive il blocco effetto del profilo                    |
| `0x(1+p)7`           | 1    | W         | impostazioni profilo (byte0 = p-1)                      |
| `0x(1+p)8`           | 2    | R         | legge i GUID del profilo                                |
| `0x(1+p)9`           | 2    | W         | scrive i GUID del profilo                               |
| `0x(4+p)3`           | 5    | W         | **tabella colori per-tasto del profilo**                |
| `0x57`               | 1    | W         | byte0 = p-1 (profilo attivo/corrente?)                  |
| `0x67`               | 1    | W         | byte0 = 03 (numero profili?); ultimo comando del salvataggio |
| `0xF2`               | 5    | W         | colori live (già noto, LED marcati `0x81`)              |

Quindi: profilo 1 → `0x2x` e colori `0x53`; profilo 2 → `0x3x` e colori `0x63`;
profilo 3 → `0x4x` e colori `0x73`.

## 5. Sequenza completa di un salvataggio (profilo 1)

```
SET 04 53 … [8]=05     ; colori profilo 1, 5 pacchetti
SET 80 00 00 00 80 FF 00 00 80 FF 00 00 …   ×5
SET 04 02              ; GET → 04 02 00 01 C1 66
SET 04 23 … [8]=02     ; blocco effetto
SET 08 00 … 00 22 00 01 AA 55
SET 00 … 00 AA 55
SET 04 02              ; GET → 04 02 00 01 29 02
SET 04 29 … [8]=02     ; GUID
SET FE B5 48 6A 7B 44 F0 44 A0 64 F3 69 BE 67 D0 75  00×16
    10 2D 4F C2 F7 EB 31 44 B9 77 2F D1 2B B6 ED 0D  00×16
SET 00 … 00 AA 55
SET 04 02              ; GET → 04 02 00 01 D1 11
SET 04 27 … [8]=01     ; impostazioni profilo
SET 00 00 00 00 00 00 00 00 00 00 00 00 FF 00 00 00 01 00 … AA 55
SET 04 02              ; GET → 04 02 00 01 FF 01
SET 04 57 … [8]=01
SET 00 … FF … 01 … AA 55          (byte0 = 00 per P1, 01 per P2, 02 per P3)
SET 04 02
SET 04 21 … [8]=13     ; 19 pacchetti
SET 00×64  ×18,  poi  00…00 AA 55
SET 04 02              ; GET → 04 02 00 01 FF 00
SET 04 67 … [8]=01     ; finale
SET 03 00 … 00 FF 00 00 00 01 00 … AA 55
SET 04 02              ; GET → 04 02 00 01 02 02
```

Profili 2 e 3: identica, cambiando solo i nibble alti (`63/33/39/37/31`, `73/43/49/47/41`),
il byte0 di `0x?7`/`0x57` e i colori. Tra un comando e l'altro NGENUITY aspetta ~10–20 ms;
tra il blocco GUID e il successivo, circa 1 s.

## 6. Tabella colori (`0x53` / `0x63` / `0x73`)

* 5 pacchetti × 16 LED × 4 byte = **80 slot**, `[0x80, R, G, B]` per LED.
* **Stesso ordine dei LED del protocollo live**: cambia solo il marcatore, `0x80` in memoria
  invece di `0x81` dal vivo.
* Slot sempre spenti (LED inesistenti), ricavati dal profilo 1 "tutto rosso":
  `0, 14, 42, 45, 56, 67, 68, 69, 71–79` → **63 LED reali**.
* **Esc = slot 1**: profilo 3 ha come unico slot acceso `1 = 80 00 FF 00`.
* Nessun padding né firma `AA55` in questo blocco.

Esempio (profilo 2, primo pacchetto):
```
80 00 00 00  80 00 00 FF  80 00 00 FF  80 00 00 FF  …  80 00 00 00  80 00 00 FF
```
Esempio (profilo 3, primo pacchetto):
```
80 00 00 00  80 00 FF 00  80 00 00 00  80 00 00 00  …   (tutto il resto 80 00 00 00)
```

## 7. Altri blocchi

* **Blocco effetto (`0x?3`, 2 pacchetti)**: byte0 = tipo effetto. Con colori statici per tasto
  NGENUITY scrive sempre `08`, anche nel profilo 3 dove ha due livelli "Solid" (li appiattisce
  nella tabella colori). Byte 59–61 = `22 00 01`, byte 62–63 = `AA 55`. Valori di fabbrica
  letti all'avvio: profilo 1 `08 … 22 00 48`, profilo 2 `09 … 10 00 00`, profilo 3 vuoto. Il
  significato esatto di `09`, `0x22`, `0x48` non è determinabile da questa sola cattura.
* **GUID (`0x?9`)**: due UUID da 16 byte agli offset 0 e 32. Il primo è costante
  (`FEB5486A-…-D075`, probabilmente l'ID di NGENUITY/del tipo di layout); il secondo cambia
  a ogni salvataggio (ID del profilo lato software). Al firmware non servono per le luci:
  per Emberkeys puoi scrivere zeri oppure un UUID tuo.
* **Impostazioni profilo (`0x?7`) / `0x57` / `0x67`**: 1 pacchetto, byte0 = indice,
  byte12 = `FF` (luminosità?), byte16 = `01` (abilitato?), firma `AA55`.
* **Tabella da 19 pacchetti (`0x?1`)**: sempre zero (nessuna macro né rimappatura).
  All'avvio NGENUITY scrive anche `0x51` con 19 pacchetti a zero.
* **Info dispositivo (`0x05`, lettura)**:
  `40 00 00 00 00 30 00 00 F0 03 00 00 8E 0C 00 00 00 07 21 00 00 00 00 00 26 …`
  (contiene VID `03F0` e PID `0C8E` LE, più probabile versione firmware).

## 8. Ricetta minima per Emberkeys

Per salvare colori statici per tasto nel profilo `p` (1..3):

1. Scrivi `04 (0x40+0x10p)|3 … [8]=05` + 5 pacchetti `[80 R G B]×16` (ordine LED live, `0x80`).
2. `04 02` → leggi con GET_REPORT e verifica la somma a 16 bit.
3. Scrivi il blocco effetto `04 (0x10+0x10p)|3 … [8]=02` con `08 … 22 00 01 AA 55` + `00…AA55`.
4. `04 02` + verifica checksum.
5. (Per fedeltà con NGENUITY) `0x?9`, `0x?7`, `0x57`, `0x?1`, `0x67` come in §5, ognuno
   chiuso da `04 02`.

Prima di ogni header aspetta l'eco con byte3=`01` e tieni ~10–20 ms tra i pacchetti.
I passi 1–4 sono probabilmente sufficienti, ma **non è verificato**: questa cattura mostra
solo cosa fa NGENUITY, nessun comando è stato inviato a mano. Prova prima
il sottoinsieme minimo su un solo profilo.

## 9. Limiti

* Una sola cattura, una sola versione firmware, NGENUITY **Legacy**.
* Effetti animati (wave, breathing, ecc.) non sono stati salvati: il byte0 del blocco
  effetto e i byte 59–61 per quei casi sono ancora da scoprire.
* La mappa slot → tasto è confermata solo per Esc = 1; per il resto vale l'ordine live che
  già usi.
