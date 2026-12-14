#!/usr/bin/env python3
"""Genera THIRD_PARTY_LICENSES.txt: le licenze di tutto il codice di terzi
che finisce dentro Emberkeys (crate Rust per macOS e Windows, icone Lucide).

Uso (dalla cartella del progetto, dopo `npm install`):
    python3 scripts/third-party-licenses.py
"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc"]
LICENSE_NAMES = ("license", "licence", "copying", "notice", "copyright")


def runtime_crates(target):
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", target],
        cwd=ROOT / "src-tauri", check=True, capture_output=True, text=True,
    ).stdout
    meta = json.loads(out)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    seen, stack = set(), [root]
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            # solo le dipendenze che finiscono nel programma (non build/dev)
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    seen.discard(root)
    return [packages[i] for i in seen]


def license_texts(pkg):
    folder = pathlib.Path(pkg["manifest_path"]).parent
    files = sorted(
        f for f in folder.iterdir()
        if f.is_file() and f.name.lower().startswith(LICENSE_NAMES)
    )
    return [(f.name, f.read_text(errors="replace").strip()) for f in files]


def main():
    crates = {}
    for t in TARGETS:
        for p in runtime_crates(t):
            crates[(p["name"], p["version"])] = p

    out = [
        "Emberkeys - third-party licenses",
        "=" * 31,
        "",
        "Emberkeys is licensed under GPL-3.0-or-later (see LICENSE).",
        "It includes the third-party software listed below, under the licenses that follow.",
        "",
        "OpenRGB is bundled unmodified as a separate program in the installers.",
        "License: GPL-2.0-or-later (OPENRGB-LICENSE.txt). Source code: https://codeberg.org/OpenRGB/OpenRGB",
        "",
    ]

    lucide = ROOT / "node_modules" / "lucide-static" / "LICENSE"
    out += ["-" * 78, "Lucide icons (ui/icons.js) - ISC", "https://lucide.dev", ""]
    out.append(lucide.read_text().strip() if lucide.exists() else "ISC License - see https://lucide.dev/license")
    out.append("")

    for (name, version), p in sorted(crates.items()):
        out += ["-" * 78, f"{name} {version} - {p.get('license') or 'see files'}"]
        if p.get("repository"):
            out.append(p["repository"])
        out.append("")
        texts = license_texts(p)
        if not texts:
            out.append(f"(No license file in the published crate; license: {p.get('license')})")
        for fname, text in texts:
            out += [f"[{fname}]", text, ""]
    dest = ROOT / "THIRD_PARTY_LICENSES.txt"
    dest.write_text("\n".join(out) + "\n")
    print(f"{len(crates)} crate -> {dest}")


if __name__ == "__main__":
    main()
