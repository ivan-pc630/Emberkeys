# Trust GXT 164 Sikanda (21726): lighting protocol

Device `145f:020d` ("SN TECH", "GXT 164 Mouse"). Worked out from the data files and HID library of Trust's
Windows software (21726_03) and checked on a mouse with firmware `SST-ZMA-V1.0.3.08`.

HID feature reports on **interface 1**. The report is the smallest one that fits header + data:

| Report ID | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|
| Size, ID included | 16 | 64 | 256 | 1024 | 2048 |

## Packet

`[report ID] [command] BB AA [address, 2 bytes LE] [length, 2 bytes LE] [data…]`, padded with zeros.

| Command | Meaning |
|---|---|
| `01` | device info: `02 01 49 00` + zeros; the answer contains the firmware version |
| `04` / `05` | write / read memory by address |
| `06` / `07` | write / read a property of the active profile |

To read: SET_REPORT with the 8-byte request (report 2), wait about 30 ms, then GET_REPORT with the report that fits the answer.
Answer: `[report ID] 03 [address] [length] FA FA [data…]`.

Other commands exist (reset, notify, firmware erase/update). Emberkeys never sends them.

## Property 42 (`2A`): lights, 10 bytes

`R G B mode 00 brightness speed 00 00 00`

- mode: `0` off, `1` constant, `2` breathing, `3` colour shift
- brightness: `1`–`3`
- speed: `5` slow, `3` medium, `1` fast

Example, constant `#FF5A1F` at full brightness: `03 06 BB AA 2A 00 0A 00 FF 5A 1F 01 00 03 03 00 00 00` + zeros up to 64 bytes.

## Properties 62-74: buttons, 8 bytes each

62 left, 63 right, 64 wheel click, 65 DPI+, 66 DPI-, 67-74 side keys 1-8. `type a b c repeat count delayLo delayHi`:

- `01 x`: mouse function (`01` left, `02` right, `04` middle, `08` back, `10` forward, `21` DPI+, `22` DPI-)
- `02 modifiers key`: keyboard (modifiers: 1 Ctrl, 2 Shift, 4 Alt, 8 Win/Cmd; key: HID usage). Factory side keys are `02 00 1E`…`02 00 25`
- `03 00 lo hi`: media key (HID consumer usage)
- `00`: disabled

## Writes are slow: do not stream colours

Writing the lights takes about 100 ms and one byte about 50 ms, by property or by address, even when nothing changes; a read request takes about 1 ms. This strongly suggests that every write rewrites the mouse's
permanent memory, which wears out. No live (volatile) command was found. Emberkeys therefore writes only when the chosen
lights change, after they have been stable for 0.7 s, at most once every 2 s, and only if they differ from what the mouse holds.
