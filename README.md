# Emberkeys

**Keyboard lighting, key remapping and macros for macOS and Windows — no vendor software, no Karabiner.**

Emberkeys started as a way to use a **HyperX Alloy Origins 60** on a Mac, where HyperX offers no software.
It now does three things for any keyboard:

| | What it does | Works with |
|---|---|---|
| **Lighting** | 8 effects (static, per-key painting, rainbow wave, spectrum, breathing, gradient, pulse, off), brightness, speed, direction, and keys that light up when you press them (key, ripple or row). Colors stay on when the window is closed. | HyperX Alloy Origins 60 (built-in driver). Hundreds of other RGB keyboards through [OpenRGB](https://openrgb.org), which ships inside Emberkeys. |
| **Onboard memory** | Saves the current effect, animated or not, into one of the keyboard's 3 onboard profiles, so it keeps running with Emberkeys closed or on another computer. | HyperX Alloy Origins 60. |
| **Key remapping** | Per keyboard: Mac-style function keys (brightness, Mission Control, Spotlight, media, volume), Alt/Windows swapped to ⌥/⌘, the missing ISO `< >` key on Right Ctrl, Menu as Option / AltGr. | Any keyboard. |
| **Mouse** | Colour, effect, brightness and speed, stored in the mouse. Can follow the keyboard: when the keyboard lights change, the mouse takes the closest colour and effect. Side buttons, DPI buttons and the wheel click can do trackpad-like actions (switch desktop, Mission Control, back/forward…), shortcuts or media keys, also with Emberkeys closed. | Trust GXT 164 Sikanda (21726). |
| **Macros** | A key combination types a text, opens an app or opens a website. | Any keyboard. |

> ⚠️ **Status:** the macOS version is used daily. The Windows version builds, but has **not yet been tested on real hardware** — feedback is very welcome.

## Install

Download the latest build from the [Releases](../../releases) page:

- **macOS 13 or later**: `Emberkeys_x.y.z_universal.dmg` (one app for Apple Silicon and Intel).
  The bundled OpenRGB (used only for keyboards of other brands) is the Apple Silicon build; on Intel Macs run your own OpenRGB instead.
  The app is not signed with an Apple Developer ID or notarized. The first time you open it, macOS blocks it:
  go to *System Settings → Privacy & Security*, scroll down and click **Open Anyway**.
- **Windows 10/11**: `Emberkeys_x.y.z_x64-setup.exe` or the `.msi` installer.
  The installer is not code-signed, so SmartScreen may warn you: click *More info → Run anyway*.

Only download Emberkeys from this repository's Releases page.

The interface is in Italian for now.

### Permissions (macOS)

- Lighting and key remapping work without any permission.
- **Macros** and **keys that light up when pressed** need one permission:
  *System Settings → Privacy & Security → Accessibility*. Emberkeys asks for it with a button in the **Tasti** tab.

### Other RGB keyboards (OpenRGB)

Emberkeys includes [OpenRGB](https://openrgb.org) (unmodified, GPL-2.0-or-later) and starts it in the background — no window, nothing to install.
It drives every keyboard OpenRGB supports. You can turn it off in the **Tasti** tab.
Keyboards that Emberkeys drives itself (the HyperX) are excluded from the bundled OpenRGB, so the two never fight over the same LEDs.
If you already run your own OpenRGB with the SDK server enabled (port 6742), Emberkeys uses that one instead.
The HyperX Alloy Origins 60 does not need OpenRGB.

## How it works

- **App**: [Tauri 2](https://tauri.app) — a Rust core with a small HTML/CSS/JS interface (`ui/`). Icons are from [Lucide](https://lucide.dev).
- **HyperX driver** (`src-tauri/src/lighting/hyperx.rs`): sends the LED frames as USB feature reports — on macOS as raw USB control requests through IOKit (`src-tauri/native/hxusb.c`), so it works next to other software that holds the keyboard; on Windows through hidapi.
- **Onboard memory** (`hyperx::onboard`): the same packets HyperX NGENUITY sends when it saves a profile, reconstructed from USB captures and checked with the keyboard's own checksum after every block. The keyboard has no built-in animations: an animated effect is saved as up to 204 frames (64 KB) that the keyboard loops, each lasting the frame value in ms + about 16.5 ms (measured). Keys that light up when pressed become one of the keyboard's own reactive effects (Fade, Explosion or Flame) with the chosen color and duration. See [`docs/hyperx-onboard-protocol.md`](docs/hyperx-onboard-protocol.md).
- **Keys without the app (macOS, optional)**: a launchd agent starts Emberkeys with `--apply-keys` for about two seconds when the keyboard is plugged in and at login, re-applies the mappings and exits. Nothing stays running.
- **Mouse** (`src-tauri/src/mouse.rs`): HID feature reports, see [`docs/trust-gxt164-protocol.md`](docs/trust-gxt164-protocol.md). Writes go to the mouse's permanent memory, so colours are never streamed: the mouse runs its own effects, at its own pace.
- **Remapping on macOS** uses the system's own `hidutil` key mapping for each keyboard (vendor/product ID), so it needs no driver or permission. Function keys are mapped straight to media, brightness and Apple usages.
- **Remapping on Windows** uses a low-level keyboard hook. Windows does not tell that hook which keyboard a key came from, so remappings apply to all keyboards while a configured keyboard is connected.
- **Macros and reactive lighting** use an event tap on macOS and the same keyboard hook on Windows.
- Settings, profiles and macros are JSON files in `~/Library/Application Support/Emberkeys` (macOS) or `%APPDATA%\Emberkeys` (Windows).

## Privacy and security

- **No data leaves your computer.** Emberkeys has no account, no telemetry, no analytics and no automatic updates.
  The only network connection is to the bundled OpenRGB on `127.0.0.1` (your own computer). It is never opened to the local network.
- **Keystrokes are not recorded.** The Accessibility permission is used only to recognise macro shortcuts and to light up the key you press.
  Each key event is handled in memory and discarded: nothing is written to disk or sent anywhere.
- **Stored data:** settings, profiles and macros are plain JSON files in `~/Library/Application Support/Emberkeys` (macOS) or `%APPDATA%\Emberkeys` (Windows),
  plus a short diagnostic log (`emberkeys.log`) that records only start-up events, never keys. Macro texts are stored in plain text, so don't put passwords in them.
- A **text macro** pastes its text through the clipboard, which replaces what was on the clipboard.
- **Website macros** open only `http(s)` addresses. **App macros** open the app you chose.
- Found a security problem? Please open a private report through GitHub's *Security → Report a vulnerability*, rather than a public issue.

## Build from source

Requirements: [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 20+, and on Windows the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```sh
npm install
node scripts/fetch-openrgb.mjs   # downloads the OpenRGB build to bundle
npm run dev      # run in development mode
npm run build    # build the installer for your platform
```

GitHub Actions (`.github/workflows/build.yml`) builds the macOS and Windows installers. Run the *Build* workflow with a version such as `v2.0.1` (or push that tag) and it also prepares a draft release with the installers and the OpenRGB source code attached.

## Adding a keyboard

Lighting support for a new keyboard needs its USB protocol. If OpenRGB already supports it, Emberkeys works through OpenRGB.
To add a built-in driver, see `src-tauri/src/devices.rs` (`INTERNAL`) and `src-tauri/src/lighting/hyperx.rs`. Pull requests are welcome.

## Credits

- The HyperX Alloy Origins 60 LED protocol is documented by the [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) project (Derek Huber's Alloy Origins 60/65 controller) and by [hyperrust](https://crates.io/crates/hyperrust). Emberkeys's driver is an independent implementation of that protocol.
- [OpenRGB](https://openrgb.org) is bundled unmodified in the installers (GPL-2.0-or-later; license in the app resources; the complete source code of the bundled version is attached to every release, and is also at https://codeberg.org/OpenRGB/OpenRGB). It is downloaded at build time by `scripts/fetch-openrgb.mjs`.
- Emberkeys talks to OpenRGB with its own small client for the [OpenRGB SDK protocol](https://gitlab.com/CalcProgrammer1/OpenRGB/-/wikis/OpenRGB-SDK-Documentation) (`src-tauri/src/lighting/openrgb.rs`).
- [Lucide](https://lucide.dev) icons (ISC license).
- [Tauri](https://tauri.app) and the other Rust libraries listed, with their licenses, in [`THIRD_PARTY_LICENSES.txt`](THIRD_PARTY_LICENSES.txt) (regenerate it with `python3 scripts/third-party-licenses.py`).

Emberkeys is not affiliated with HyperX, HP, Kingston or Trust. "HyperX" and "Alloy Origins" are trademarks of their owners and are used only to describe compatibility.

## License

[GPL-3.0-or-later](LICENSE). Emberkeys is provided as is, without any warranty (see the license).
Changing keyboard lighting and key mappings is done at your own risk.
