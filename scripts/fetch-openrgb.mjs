// Scarica OpenRGB (GPL-2.0-or-later) da includere nell'app, per la piattaforma di destinazione.
// Uso: node scripts/fetch-openrgb.mjs [target-triple]
import { writeFile, mkdir } from "node:fs/promises";

const VERSION = "release_1.1";
const target = process.argv[2] || process.env.EMBERKEYS_TARGET ||
  `${process.arch === "arm64" ? "aarch64" : "x86_64"}-${process.platform === "darwin" ? "apple-darwin" : process.platform === "win32" ? "pc-windows-msvc" : "unknown-linux-gnu"}`;
const pattern =
  target.includes("apple-darwin") ? ((target.startsWith("aarch64") || target.startsWith("universal")) ? /MacOS_ARM64.*\.zip$/ : /MacOS_Intel.*\.zip$/) :
  target.includes("windows") ? /Windows_64.*\.zip$/ : null;
if (!pattern) { console.log(`OpenRGB non incluso per ${target}`); process.exit(0); }

const rel = await (await fetch(`https://codeberg.org/api/v1/repos/OpenRGB/OpenRGB/releases/tags/${VERSION}`)).json();
const asset = rel.assets.find((a) => pattern.test(a.name));
if (!asset) throw new Error(`Nessun pacchetto OpenRGB per ${target}`);
console.log(`Scarico ${asset.name} (${(asset.size / 1e6).toFixed(1)} MB)…`);
const buf = Buffer.from(await (await fetch(asset.browser_download_url)).arrayBuffer());
await mkdir("src-tauri/resources", { recursive: true });
await writeFile("src-tauri/resources/openrgb.zip", buf);
await writeFile("src-tauri/resources/openrgb-version.txt", `${asset.name}\n`);
console.log("OK: src-tauri/resources/openrgb.zip");
