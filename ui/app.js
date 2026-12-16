// Emberkeys — interfaccia. Parla con il motore in Rust tramite i comandi di Tauri.
const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const $ = (s, el = document) => el.querySelector(s);
const h = (tag, attrs = {}, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") e.className = v;
    else if (k === "html") e.innerHTML = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, "");
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  for (const c of kids.flat()) if (c != null) e.append(c.nodeType ? c : document.createTextNode(c));
  return e;
};
const ic = (name, size = 16) => h("span", { class: "ic", html: icon(name, size) });
function hydrateIcons(root = document) {
  root.querySelectorAll("[data-icon]").forEach((e) => (e.innerHTML = icon(e.dataset.icon, 16)));
}

// ---------- dati ----------
const EFFECTS = [
  ["statico", "Statico", "circle"], ["perTasto", "Per tasto", "paintbrush"], ["onda", "Onda arcobaleno", "waves"],
  ["spettro", "Spettro", "rainbow"], ["respiro", "Respiro", "wind"], ["gradiente", "Gradiente", "contrast"],
  ["pulsazione", "Pulsazione", "activity"], ["spento", "Spento", "moon"],
];
const uses = {
  c1: ["statico", "respiro", "gradiente", "pulsazione"], c2: ["gradiente", "pulsazione"],
  speed: ["onda", "spettro", "respiro", "gradiente", "pulsazione"], dir: ["onda", "gradiente"],
};
const DIRS = [["destra", "arrow-right"], ["sinistra", "arrow-left"], ["giu", "arrow-down"], ["su", "arrow-up"], ["centro", "radio"]];
const SWATCHES = ["#FF2D2D", "#FF5A1F", "#FFB300", "#3DFF6E", "#00E5FF", "#2E5BFF", "#9B3DFF", "#FF3DB8", "#FFFFFF"];

// stessa disposizione di src-tauri/src/model.rs: [id, legenda, sotto-legenda, x, y, larghezza]
// legende che iniziano con "i:" sono icone Lucide
const LAYOUT = [
  ["Esc","Esc","",0,0,1],["1","1","i:sun-dim",1,0,1],["2","2","i:sun",2,0,1],["3","3","i:layout-grid",3,0,1],
  ["4","4","i:search",4,0,1],["5","5","i:mic",5,0,1],["6","6","",6,0,1],["7","7","i:skip-back",7,0,1],
  ["8","8","i:play",8,0,1],["9","9","i:skip-forward",9,0,1],["0","0","i:volume-x",10,0,1],["-","-","i:volume-1",11,0,1],
  ["=","=","i:volume-2",12,0,1],["Backspace","i:delete","",13,0,2],
  ["Tab","Tab","",0,1,1.5],["Q","Q","",1.5,1,1],["W","W","",2.5,1,1],["E","E","",3.5,1,1],["R","R","",4.5,1,1],
  ["T","T","",5.5,1,1],["Y","Y","",6.5,1,1],["U","U","",7.5,1,1],["I","I","",8.5,1,1],["O","O","",9.5,1,1],
  ["P","P","",10.5,1,1],["[","[","è",11.5,1,1],["]","]","+",12.5,1,1],["\\","\\","ù",13.5,1,1.5],
  ["Caps Lock","Caps","",0,2,1.75],["A","A","",1.75,2,1],["S","S","",2.75,2,1],["D","D","",3.75,2,1],["F","F","",4.75,2,1],
  ["G","G","",5.75,2,1],["H","H","",6.75,2,1],["J","J","",7.75,2,1],["K","K","",8.75,2,1],["L","L","",9.75,2,1],
  [";",";","ò",10.75,2,1],["'","'","à",11.75,2,1],["Enter","Enter","",12.75,2,2.25],
  ["Left Shift","Shift","",0,3,2.25],["Z","Z","",2.25,3,1],["X","X","",3.25,3,1],["C","C","",4.25,3,1],["V","V","",5.25,3,1],
  ["B","B","",6.25,3,1],["N","N","",7.25,3,1],["M","M","",8.25,3,1],[",",",","",9.25,3,1],[".",".","",10.25,3,1],
  ["/","/","-",11.25,3,1],["Right Shift","Shift","",12.25,3,2.75],
  ["Left Control","Ctrl","i:chevron-up",0,4,1.25],["Left Windows","Win","i:option",1.25,4,1.25],["Left Alt","Alt","i:command",2.5,4,1.25],
  ["Space","","",3.75,4,6.25],["Right Alt","Alt","i:command",10,4,1.25],["Right Fn","Fn","",11.25,4,1.25],
  ["Menu","Menu","i:option",12.5,4,1.25],["Right Control","Ctrl","i:chevron-left",13.75,4,1.25],
];

let S = null;              // istantanea dal motore
let settings = null;       // impostazioni luci (modificate qui e inviate al motore)
let tab = "light";
let brush = "#FF5A1F", eraser = false, selectedProfile = null;

const rgbToHex = (c) => "#" + [c.r, c.g, c.b].map((v) => Math.round(Math.max(0, Math.min(1, v)) * 255).toString(16).padStart(2, "0")).join("").toUpperCase();
const hexToRgb = (x) => { const n = parseInt(x.replace("#", ""), 16); return { r: ((n >> 16) & 255) / 255, g: ((n >> 8) & 255) / 255, b: (n & 255) / 255 }; };

let pushTimer = null;
// render=false mentre si trascina un cursore o si usa la tavolozza: ridisegnare
// la colonna chiuderebbe il controllo che si sta usando
function update(mut, render = true) {
  mut(settings);
  clearTimeout(pushTimer);
  pushTimer = setTimeout(() => invoke("set_settings", { settings }), 25);
  if (render) renderLight();
}

// ---------- barra laterale ----------
function renderSidebar() {
  const fx = $("#effects");
  fx.replaceChildren(...EFFECTS.map(([id, title, icn]) =>
    h("button", { class: settings.effect === id ? "on" : "", onclick: () => update((s) => (s.effect = id)) }, ic(icn), title)));
  const pr = $("#profiles");
  pr.replaceChildren(...S.profiles.map((n) =>
    h("button", { class: selectedProfile === n ? "on" : "", onclick: async () => {
        const s = await invoke("load_profile", { name: n });
        if (s) { settings = s; selectedProfile = n; S = { ...S, ...(await invoke("get_state")) }; mouse = null; renderAll(); }
      } },
      h("span", { class: "row" }, ic("layers", 14), n),
      h("span", { class: "del", title: "Elimina profilo", onclick: async (e) => {
          e.stopPropagation();
          S.profiles = await invoke("delete_profile", { name: n }); renderSidebar();
        } }, ic("trash-2", 14)))));
}
$("#profileForm").addEventListener("submit", async (e) => {
  e.preventDefault();
  const n = $("#profileName").value.trim();
  if (!n) return;
  S.profiles = await invoke("save_profile", { name: n });
  selectedProfile = n; $("#profileName").value = ""; renderSidebar();
});

// ---------- scheda Illuminazione ----------
function lightingKeyboard() {
  return S.keyboards.find((k) => k.lighting === "interno") || S.keyboards.find((k) => k.lighting === "openrgb");
}
function renderHeader() {
  const lk = lightingKeyboard();
  const name = S.light.internalDevice || (S.light.openrgbKeyboards[0]) || (lk && lk.name) || "Nessuna tastiera con luci";
  $("#kbName").textContent = name;
  $("#kbMenuBtn").innerHTML = icon("keyboard", 16) + `<span>${S.keyboards.length}</span>`;
  const connected = !!S.light.internalDevice || S.light.openrgbKeyboards.length > 0;
  let dot = "bad", text = "Collega una tastiera con luci supportata · macro e rimappatura funzionano con tutte";
  if (!settings.enabled) { dot = ""; text = "Luci personalizzate spente · effetto di fabbrica"; }
  else if (connected) { dot = "ok"; text = "Collegata · " + EFFECTS.find((e) => e[0] === settings.effect)[1]; }
  else if (lk) { dot = "warn"; text = "Tastiera trovata · collegamento in corso…"; }
  $("#statusDot").className = "dot " + dot;
  $("#statusText").textContent = text;
  $("#enabled").checked = settings.enabled;
  $("#footDot").className = "dot ok";
  $("#footText").textContent = "Le luci restano attive anche quando chiudi la finestra: Emberkeys resta nella barra dei menu.";
  const ov = $("#kbOverlay");
  if (!connected) {
    ov.classList.remove("hidden");
    ov.replaceChildren(h("div", { class: "box" },
      h("div", { style: "color:var(--accent);display:grid;place-items:center" }, ic("keyboard", 34)),
      h("h3", {}, "Nessuna tastiera con luci collegata"),
      h("p", {}, "Emberkeys comanda direttamente la HyperX Alloy Origins 60. Per le tastiere RGB di altre marche apri OpenRGB con il server SDK attivo."),
      h("p", {}, ...S.keyboards.map((k) => h("div", {}, `${k.name} · ${k.connection}`)))));
  } else ov.classList.add("hidden");
}
$("#enabled").addEventListener("change", (e) => update((s) => (s.enabled = e.target.checked)));

let keyEls = [];
function layoutKeyboard() {
  const wrap = $(".kb-wrap"), kb = $("#kb");
  const pad = 14, gap = 5;
  const W = wrap.clientWidth, H = wrap.clientHeight;
  const unit = Math.min((W - pad * 2) / 15, (H - pad * 2) / 5);
  const bw = unit * 15 + pad * 2, bh = unit * 5 + pad * 2;
  Object.assign(kb.style, { width: bw + "px", height: bh + "px", left: (W - bw) / 2 + "px", top: (H - bh) / 2 + "px" });
  if (!keyEls.length) {
    keyEls = LAYOUT.map(([id, lbl, sub]) => {
      const legend = (t, cls) => h("span", { class: cls, html: t.startsWith("i:") ? icon(t.slice(2), cls === "lbl" ? 14 : 10) : "" }, t.startsWith("i:") ? null : t);
      const el = h("div", { class: "key", "data-id": id },
        h("div", { class: "glow" }),
        h("div", { class: "cap" }, h("div", { class: "tint" }), legend(lbl, "lbl"), sub ? legend(sub, "sub") : null));
      kb.append(el);
      return el;
    });
  }
  LAYOUT.forEach(([, , , x, y, w], i) => Object.assign(keyEls[i].style, {
    left: pad + x * unit + gap / 2 + "px", top: pad + y * unit + gap / 2 + "px",
    width: w * unit - gap + "px", height: unit - gap + "px",
  }));
}
new ResizeObserver(layoutKeyboard).observe($(".kb-wrap"));

// colorare i tasti in modalità "Per tasto" (clic o trascinamento)
let painting = false;
function paintKey(el) {
  if (!el || settings.effect !== "perTasto") return;
  const id = el.dataset.id;
  update((s) => { if (eraser) delete s.perKey[id]; else s.perKey[id] = hexToRgb(brush); });
}
$("#kb").addEventListener("pointerdown", (e) => { painting = true; paintKey(e.target.closest(".key")); });
$("#kb").addEventListener("pointerover", (e) => { if (painting) paintKey(e.target.closest(".key")); });
window.addEventListener("pointerup", () => (painting = false));

async function previewLoop() {
  try {
    if (tab === "light" && !document.hidden) {
      const p = await invoke("get_preview");
      p.forEach((cols, i) => {
        const el = keyEls[i];
        if (!el) return;
        const css = cols.map(([r, g, b]) => `rgb(${r},${g},${b})`);
        const fill = css.length > 1 ? `linear-gradient(90deg, ${css.join(",")})` : css[0];
        el.children[0].style.background = fill;
        el.children[1].children[0].style.background = fill;
        const [r, g, b] = cols[0];
        const lum = (r * 0.3 + g * 0.59 + b * 0.11) / 255;
        const lbl = el.querySelector(".lbl");
        lbl.style.color = lum < 0.12 ? "rgba(255,255,255,.55)" : `rgb(${r + (255 - r) * 0.35},${g + (255 - g) * 0.35},${b + (255 - b) * 0.35})`;
        lbl.style.textShadow = `0 0 3px ${css[0]}`;
      });
    }
  } catch (_) {}
  setTimeout(previewLoop, 33);
}

function colorRow(title, key) {
  const v = rgbToHex(settings[key]);
  const hex = h("input", { class: "hex", value: v, onchange: (e) => {
      const t = e.target.value.trim().replace("#", "");
      if (/^[0-9a-fA-F]{6}$/.test(t)) update((s) => (s[key] = hexToRgb(t)));
    } });
  return h("div", { class: "colorrow" },
    h("div", { class: "row" }, h("span", { class: "grow" }, title), hex,
      h("input", { type: "color", value: v, oninput: (e) => {
          update((s) => (s[key] = hexToRgb(e.target.value)), false);
          hex.value = e.target.value.toUpperCase();
          renderHeader();
        } })),
    h("div", { class: "swatches", style: "margin-top:7px" },
      SWATCHES.map((c) => h("button", { class: "swatch", style: `background:${c}`, title: c, onclick: () => update((s) => (s[key] = hexToRgb(c))) }))));
}
function slider(title, key, min, max, step, lo, hi, showPct) {
  const pct = showPct ? h("span", { class: "hint" }, Math.round(settings[key] * 100) + "%") : null;
  return h("div", {},
    h("div", { class: "row" }, h("span", { class: "grow" }, title), pct),
    h("div", { class: "row", style: "margin-top:4px;color:var(--soft)" }, ic(lo, 13),
      h("input", { type: "range", min, max, step, value: settings[key], oninput: (e) => {
          update((s) => (s[key] = +e.target.value), false);
          if (pct) pct.textContent = Math.round(settings[key] * 100) + "%";
        } }), ic(hi, 13)));
}
function seg(options, value, onpick) {
  return h("div", { class: "seg" }, options.map(([v, label, icn]) =>
    h("button", { class: v === value ? "on" : "", title: label, onclick: () => onpick(v) }, icn ? ic(icn, 14) : label)));
}

function renderColumns() {
  const e = settings.effect;
  // colonna 1: colori / pennello
  const c1 = [h("h3", {}, e === "perTasto" ? "Pennello" : "Colori")];
  if (e === "perTasto") {
    c1.push(
      h("div", { class: "row" },
        h("input", { type: "color", value: brush, oninput: (ev) => { brush = ev.target.value; eraser = false; } }),
        h("button", { class: "btn small" + (eraser ? " toggled" : ""), onclick: () => { eraser = !eraser; renderColumns(); } }, ic("eraser", 14), "Gomma")),
      h("div", { class: "swatches" }, SWATCHES.map((c) => h("button", { class: "swatch", style: `background:${c}`, onclick: () => { brush = c; eraser = false; renderColumns(); } }))),
      h("div", { class: "row" },
        h("button", { class: "btn small", onclick: () => update((s) => LAYOUT.forEach(([id]) => (s.perKey[id] = hexToRgb(brush)))) }, "Colora tutti"),
        h("button", { class: "btn small", onclick: () => update((s) => (s.perKey = {})) }, "Cancella tutto")),
      h("div", { class: "hint" }, "Clicca o trascina sui tasti per colorarli."));
  } else if (uses.c1.includes(e)) {
    c1.push(colorRow(uses.c2.includes(e) ? "Colore 1" : "Colore", "color1"));
    if (uses.c2.includes(e)) {
      c1.push(colorRow("Colore 2", "color2"));
      c1.push(h("div", {}, h("button", { class: "btn small", onclick: () => update((s) => ([s.color1, s.color2] = [s.color2, s.color1])) }, ic("arrow-left-right", 14), "Inverti colori")));
    }
  } else c1.push(h("div", { class: "hint" }, e === "spento" ? "Con questo effetto i LED restano spenti." : "Questo effetto usa tutti i colori dell'arcobaleno."));
  $("#col1").replaceChildren(...c1);

  // colonna 2: movimento + luminosità
  const c2 = [h("h3", {}, e === "perTasto" ? "Base" : "Movimento")];
  if (e === "perTasto") c2.push(colorRow("Tasti non colorati", "perKeyBase"));
  else if (uses.speed.includes(e) || uses.dir.includes(e)) {
    if (uses.speed.includes(e)) c2.push(slider("Velocità", "speed", 0.2, 3, 0.01, "turtle", "rabbit"));
    if (uses.dir.includes(e)) c2.push(h("div", { class: "row" }, h("span", { class: "grow" }, "Direzione"),
      h("div", { style: "width:190px" }, seg(DIRS.map(([v, i]) => [v, v, i]), settings.direction, (v) => update((s) => (s.direction = v))))));
    if (e === "gradiente") c2.push(h("label", { class: "row" },
      h("input", { type: "checkbox", checked: settings.animatedGradient, onchange: (ev) => update((s) => (s.animatedGradient = ev.target.checked)) }), "Gradiente in movimento"));
  } else c2.push(h("div", { class: "hint" }, "Questo effetto è fisso."));
  c2.push(slider("Luminosità", "brightness", 0, 1, 0.01, "sun-dim", "sun", true));
  $("#col2").replaceChildren(...c2);

  // colonna 3: tasti premuti
  const c3 = [h("h3", {}, "Tasti premuti"),
    h("label", { class: "row" }, h("span", { class: "grow" }, "Illumina i tasti che premi"),
      h("input", { type: "checkbox", class: "switch", checked: settings.reactive, onchange: (ev) => update((s) => (s.reactive = ev.target.checked)) }))];
  if (settings.reactive) {
    c3.push(seg([["tasto", "Tasto"], ["increspatura", "Increspatura"], ["riga", "Riga"]], settings.reactiveStyle, (v) => update((s) => (s.reactiveStyle = v))));
    c3.push(h("div", { class: "row" }, h("span", { class: "grow" }, "Colore"),
      h("button", { class: "btn small" + (settings.reactiveRainbow ? " toggled" : ""), onclick: () => update((s) => (s.reactiveRainbow = !s.reactiveRainbow)) }, ic("rainbow", 14), "Arcobaleno"),
      h("input", { type: "color", value: rgbToHex(settings.reactiveColor), disabled: settings.reactiveRainbow, oninput: (ev) => update((s) => (s.reactiveColor = hexToRgb(ev.target.value)), false) })));
    c3.push(slider("Durata", "reactiveDuration", 0.2, 2.5, 0.01, "timer", "hourglass"));
    if (S.platform === "macos" && !S.permissions.accessibility) {
      c3.push(h("div", { class: "hint", style: "color:var(--warn)" }, "Serve il permesso Accessibilità per Emberkeys."),
        h("div", {}, h("button", { class: "btn small", onclick: () => invoke("open_privacy", { which: "accessibility" }) }, ic("shield-check", 14), "Concedi permesso")));
    }
  } else c3.push(h("div", { class: "hint" }, "I tasti si accendono quando li premi, sopra l'effetto scelto."));
  $("#col3").replaceChildren(...c3);
  $("#kb").classList.toggle("paint", e === "perTasto");
}

function renderLight() {
  renderSidebar();
  renderHeader();
  renderColumns();
}

// menu delle tastiere collegate
$("#kbMenuBtn").addEventListener("click", (e) => {
  const m = $("#kbMenu");
  if (!m.classList.contains("hidden")) return m.classList.add("hidden");
  const r = e.currentTarget.getBoundingClientRect();
  m.style.left = r.left + "px"; m.style.top = r.bottom + 6 + "px";
  m.replaceChildren(h("div", { class: "title" }, "Tastiere collegate"), ...S.keyboards.map((k) =>
    h("div", { class: "item" }, ic(k.lighting ? "lightbulb" : "keyboard", 15), h("span", { class: "grow" }, k.name),
      h("span", { class: "badge" + (k.lighting ? " ok" : "") }, k.lighting ? "luci, tasti e macro" : "tasti e macro"),
      h("span", { class: "hint" }, k.connection))));
  m.classList.remove("hidden");
});
document.addEventListener("pointerdown", (e) => { if (!e.target.closest("#kbMenu,#kbMenuBtn")) $("#kbMenu").classList.add("hidden"); });

// ---------- scheda Tasti ----------
const OPTIONS = [
  ["macFunctionKeys", "Tasti F come il Mac", "FN+1…= diventano luminosità, Mission Control, Spotlight, dettatura, musica e volume.", "FN+F3…F12 diventano visualizzazione attività, ricerca, dettatura, musica e volume."],
  ["macModifiers", "Alt e Windows come ⌥ e ⌘", "Scambia i tasti in modo che Comando stia accanto allo spazio, come sul Mac.", "Scambia i tasti Alt e Windows."],
  ["isoKeyOnRightControl", "Tasto < > sul Ctrl destro", "Aggiunge il tasto delle tastiere europee che manca nel layout americano.", "Aggiunge il tasto delle tastiere europee che manca nel layout americano."],
  ["menuAsOption", "Menu come Opzione destro", "Il tasto Menu diventa ⌥, utile per @ # [ ] con il layout italiano.", "Il tasto Menu diventa Alt Gr, utile per @ # [ ] con il layout italiano."],
];
// salvataggio delle luci nella memoria interna della HyperX (3 profili)
let onboardProfile = 1;
function onboardBlock() {
  const busy = S.light.onboardBusy;
  const seg = h("div", { class: "seg", style: "width:150px" }, [1, 2, 3].map((p) =>
    h("button", { class: p === onboardProfile ? "on" : "", disabled: busy, title: "Profilo " + p,
      onclick: () => { onboardProfile = p; renderKeys(); } }, String(p))));
  const msg = busy ? "Salvataggio in corso (fino a 15 secondi per le animazioni)… non scollegare la tastiera."
    : S.light.onboardMessage || "Salva l'effetto come lo vedi ora, anche animato: la tastiera lo ripete da sola anche con Emberkeys chiusa o su un altro computer. Gli effetti animati girano in loop; i tasti che si illuminano diventano l'effetto a pressione della tastiera (Tasto = Fade, Increspatura = Explosion, Riga = Flame).";
  return h("div", { class: "opt", style: "margin-top:6px" },
    h("div", { class: "txt" }, h("b", {}, "Salva le luci nella tastiera"),
      h("span", { style: S.light.onboardOk === false ? "color:var(--warn)" : "" }, msg)),
    seg,
    h("button", { class: "btn accent", disabled: busy, onclick: async () => {
        try {
          await invoke("save_to_keyboard", { profile: onboardProfile });
          S.light.onboardBusy = true;
        } catch (e) {
          S.light.onboardOk = false; S.light.onboardMessage = "Salvataggio non riuscito: " + e;
        }
        renderKeys();
      } }, ic(busy ? "hourglass" : "layers", 14), busy ? "Salvo…" : "Salva nel profilo " + onboardProfile));
}

function renderKeys() {
  const mac = S.platform === "macos";
  const el = $("#tab-keys");
  const head = h("div", { class: "page-head" }, h("div", {}, h("h2", {}, "Tasti"),
    h("div", { class: "hint" }, "Rimappatura per ogni tastiera, senza programmi esterni. Le modifiche valgono subito.")));
  const cards = [];
  if (mac) {
    const ok = S.permissions.accessibility;
    cards.push(h("div", { class: "card" }, h("h4", {}, ic("shield-check"), "Permesso di macOS",
        h("span", { class: "badge" + (ok ? " ok" : "") }, ok ? "concesso" : "da concedere")),
      h("div", { class: "hint" }, ok
        ? "Accessibilità concessa: macro e tasti che si illuminano sono attivi."
        : "Le rimappature funzionano già. Per macro e tasti che si illuminano serve il permesso Accessibilità: premi il pulsante e attiva Emberkeys nell'elenco."),
      ok ? null : h("div", {}, h("button", { class: "btn accent", onclick: () => invoke("open_privacy", { which: "accessibility" }) }, ic("external-link", 14), "Concedi Accessibilità"))));
    cards.push(h("div", { class: "card" },
      h("h4", {}, ic("keyboard"), "Tasti Mac sempre attivi",
        h("span", { class: "badge" + (S.general.keepMacKeys ? " ok" : "") }, S.general.keepMacKeys ? "attivo" : "spento")),
      h("label", { class: "opt" },
        h("div", { class: "txt" }, h("b", {}, "Mantieni i tasti Mac anche con Emberkeys chiusa"),
          h("span", {}, "macOS riapplica tasti F, ⌘/⌥ e gli altri tasti quando colleghi la tastiera e all'accensione. Non resta in esecuzione: si avvia per un paio di secondi solo in quei momenti. Le macro richiedono comunque Emberkeys aperta.")),
        h("input", { type: "checkbox", class: "switch", checked: !!S.general.keepMacKeys, onchange: async (e) => {
            const on = e.target.checked;
            try { await invoke("set_keep_mac_keys", { enabled: on }); S.general.keepMacKeys = on; }
            catch (err) { e.target.checked = !on; alert("Non è stato possibile attivarlo: " + err); }
            renderKeys();
          } }))));
  }
  const ext = S.keyboards.filter((k) => !k.builtIn);
  if (!ext.length) cards.push(h("div", { class: "empty" }, ic("cable", 34), "Collega una tastiera esterna per configurarne i tasti."));
  for (const k of ext) {
    const cfg = S.configs[k.id] || { macModifiers: false, macFunctionKeys: false, isoKeyOnRightControl: false, menuAsOption: false };
    cards.push(h("div", { class: "card" },
      h("h4", {}, ic("keyboard"), k.name, h("span", { class: "badge" }, k.connection),
        k.lighting ? h("span", { class: "badge ok" }, k.lighting === "interno" ? "luci: driver Emberkeys" : "luci: OpenRGB") : null),
      ...OPTIONS.map(([key, title, dMac, dWin]) => h("label", { class: "opt" },
        h("div", { class: "txt" }, h("b", {}, title), h("span", {}, mac ? dMac : dWin)),
        h("input", { type: "checkbox", class: "switch", checked: !!cfg[key], onchange: async (e) => {
            cfg[key] = e.target.checked; S.configs[k.id] = cfg;
            await invoke("set_keyboard_config", { id: k.id, config: cfg });
          } }))),
      k.lighting === "interno" ? onboardBlock() : null));
  }
  const orgbText = !S.general.openrgbBuiltin && !S.light.openrgbRunning
    ? "Spento. Attivalo se usi una tastiera RGB di un'altra marca. La HyperX Alloy Origins 60 non ne ha bisogno."
    : !S.light.openrgbRunning ? "Avvio in corso… la prima volta serve qualche secondo."
    : S.light.openrgbKeyboards.length ? "Tastiere gestite: " + S.light.openrgbKeyboards.join(", ")
    : "In funzione: nessuna tastiera RGB di altre marche trovata.";
  cards.push(h("div", { class: "card" },
    h("h4", {}, ic("lightbulb"), "Luci di altre tastiere",
      h("span", { class: "badge" + (S.light.openrgbRunning ? " ok" : "") }, S.light.openrgbRunning ? (S.light.openrgbBundled ? "OpenRGB incluso attivo" : "OpenRGB esterno collegato") : "non attivo")),
    h("label", { class: "opt" },
      h("div", { class: "txt" }, h("b", {}, "Usa OpenRGB incluso in Emberkeys"),
        h("span", {}, "Gestisce centinaia di tastiere RGB di altre marche, in background e senza installare nulla.")),
      h("input", { type: "checkbox", class: "switch", checked: S.general.openrgbBuiltin, onchange: async (e) => {
          S.general.openrgbBuiltin = e.target.checked;
          await invoke("set_openrgb_builtin", { enabled: e.target.checked });
          renderKeys();
        } })),
    h("div", { class: "hint" }, orgbText),
    h("div", { class: "hint" }, "OpenRGB è un progetto open source (GPL-2.0) di openrgb.org, incluso senza modifiche.")));
  el.replaceChildren(head, h("div", { class: "cards" }, cards));
}

// ---------- scheda Macro ----------
const KEYS = "1234567890abcdefghijklmnopqrstuvwxyz".split("");
let macroTimer = null;
function saveMacros() { clearTimeout(macroTimer); macroTimer = setTimeout(() => invoke("set_macros", { macros: S.macros }), 300); }
function renderMacros() {
  const mac = S.platform === "macos";
  const mods = mac ? [["control", "Ctrl", "chevron-up"], ["option", "Opzione", "option"], ["command", "Comando", "command"], ["shift", "Maiusc", "arrow-up"]]
                   : [["control", "Ctrl", "chevron-up"], ["option", "Alt", "option"], ["command", "Win", "command"], ["shift", "Maiusc", "arrow-up"]];
  const el = $("#tab-macro");
  const head = h("div", { class: "page-head" },
    h("div", {}, h("h2", {}, "Macro"), h("div", { class: "hint" }, "Combinazioni di tasti che scrivono un testo o aprono un'app o un sito. Funzionano con qualsiasi tastiera, anche a finestra chiusa.")),
    h("button", { class: "btn accent", onclick: () => {
        const used = new Set(S.macros.filter((m) => m.control && m.option && !m.command && !m.shift).map((m) => m.key));
        S.macros.push({ id: crypto.randomUUID(), name: "Nuova macro", control: true, option: true, command: false, shift: false,
          key: KEYS.find((k) => !used.has(k)) || "1", action: "testo", value: "", enabled: true });
        saveMacros(); renderMacros();
      } }, ic("plus", 14), "Nuova macro"));
  const warn = mac && !S.permissions.accessibility && S.macros.length
    ? h("div", { class: "card" }, h("div", { class: "row" }, ic("triangle-alert"), h("span", { class: "grow" }, "Per far funzionare le macro, attiva Emberkeys in Privacy e sicurezza → Accessibilità."),
        h("button", { class: "btn small", onclick: () => invoke("open_privacy", { which: "accessibility" }) }, "Apri impostazioni")))
    : null;
  if (!S.macros.length) {
    el.replaceChildren(head, h("div", { class: "empty" }, ic("command", 40), h("div", {}, "Nessuna macro. Premi “Nuova macro” per crearne una."),
      h("div", { class: "hint" }, "Suggerimento: usa Ctrl + " + (mac ? "Opzione" : "Alt") + " più un numero, così non va in conflitto con altre scorciatoie.")));
    return;
  }
  const combo = (m) => m.control + m.option + m.command + m.shift + m.key;
  const rows = S.macros.map((m) => {
    const dup = S.macros.filter((x) => x.enabled && combo(x) === combo(m)).length > 1;
    const set = (k, v, rerender = true) => { m[k] = v; saveMacros(); if (rerender) renderMacros(); };
    const placeholder = { testo: "es. la tua email, una firma, un pezzo di codice…", app: mac ? "es. Safari" : "es. notepad.exe", sito: "es. youtube.com" }[m.action];
    return h("div", { class: "card", style: m.enabled ? "" : "opacity:.55" },
      h("div", { class: "row" },
        h("input", { type: "checkbox", class: "switch", checked: m.enabled, onchange: (e) => set("enabled", e.target.checked) }),
        h("input", { value: m.name, style: "width:220px", oninput: (e) => set("name", e.target.value, false) }),
        h("span", { class: "grow" }),
        h("span", { class: "badge accent", style: "display:inline-flex;gap:3px;align-items:center;font-size:13px" },
          ...mods.filter(([k]) => m[k]).map(([, , i]) => ic(i, 13)), m.key.toUpperCase()),
        h("button", { class: "icon-btn", title: "Elimina", onclick: () => { S.macros = S.macros.filter((x) => x !== m); saveMacros(); renderMacros(); } }, ic("trash-2", 14))),
      h("div", { class: "row" }, h("span", { class: "label" }, "Combinazione"),
        ...mods.map(([k, label, i]) => h("button", { class: "btn small" + (m[k] ? " toggled" : ""), onclick: () => set(k, !m[k]) }, ic(i, 13), label)),
        ic("plus", 13),
        h("select", { onchange: (e) => set("key", e.target.value) }, KEYS.map((k) => h("option", { value: k, selected: k === m.key }, k.toUpperCase()))),
        dup ? h("span", { class: "hint", style: "color:var(--warn);display:inline-flex;gap:4px;align-items:center" }, ic("triangle-alert", 13), "Combinazione già usata") : null),
      h("div", { class: "row" }, h("span", { class: "label" }, "Azione"),
        h("div", { style: "width:340px" }, seg([["testo", "Scrivi testo"], ["app", "Apri app"], ["sito", "Apri sito"]], m.action, (v) => set("action", v)))),
      h("div", { class: "row" }, h("span", { class: "label" }, { testo: "Testo", app: "App", sito: "Indirizzo" }[m.action]),
        h("input", { class: "grow", value: m.value, placeholder, oninput: (e) => set("value", e.target.value, false) })),
      m.action === "testo" ? h("div", { class: "hint" }, "Il testo viene incollato dove si trova il cursore (passa dagli appunti).") : null);
  });
  el.replaceChildren(head, ...(warn ? [warn] : []), h("div", { class: "cards" }, rows));
}

// ---------- scheda Mouse ----------
const MOUSE_EFFECTS = [["fisso", "Fisso", "circle"], ["respiro", "Respiro", "wind"], ["cambioColore", "Arcobaleno", "rainbow"], ["spento", "Spento", "moon"]];
const LEVELS = [[1, "Bassa"], [2, "Media"], [3, "Alta"]];
const SPEEDS = [[1, "Lenta"], [2, "Media"], [3, "Veloce"]];
let mouse = null; // scelta fatta qui; null = quella salvata, o quello che il mouse mostra già

function mouseSettings() {
  return mouse || S.mouseSettings || S.mouse.shown || { linked: false, linkColor: "primo", effect: "fisso", color: hexToRgb("#FF5A1F"), level: 3, speed: 2 };
}
function setMouse(change, render = true) {
  mouse = { ...mouseSettings(), ...change };
  S.mouseSettings = mouse;
  invoke("set_mouse", { settings: mouse });
  if (render) renderMouse();
}
// modello 3D (assets/mouse/model.py): sopra il mouse a luci spente, la sola luce colorata dal vivo
function mouseArt(l) {
  const on = !!l && l.effect !== "spento";
  const cls = on && l.effect === "cambioColore" ? " cycle" : on && l.effect === "respiro" ? " breathe" : "";
  const alpha = on ? [0, 0.45, 0.7, 1][l.level] : 0;
  const dur = l ? [0, 5, 3, 1.6][l.speed] : 3;
  return `<div class="model" role="img" aria-label="Anteprima delle luci del mouse"><img src="img/mouse-base.webp" alt="" draggable="false">
    <div class="lit" style="opacity:${alpha}"><div class="led${cls}" style="background-color:${on ? rgbToHex(l.color) : "#000"};animation-duration:${dur}s"></div></div></div>`;
}
function renderMouse() {
  const el = $("#tab-mouse"), m = S.mouse, cfg = mouseSettings();
  const head = h("div", { class: "page-head" }, h("div", {}, h("h2", {}, m.connected ? m.name : "Mouse"),
    h("div", { class: "status" }, h("i", { class: "dot " + (m.error ? "bad" : !m.connected ? "" : m.busy ? "warn" : "ok") }),
      h("span", {}, m.error ? "Errore: " + m.error : !m.connected ? "Non collegato" : m.busy ? "Salvo nel mouse…" : "Collegato · luci salvate nel mouse"))));
  if (!m.connected) {
    el.replaceChildren(head, h("div", { class: "empty" }, ic("mouse", 40),
      h("div", {}, m.error ? "Il mouse è collegato ma non posso modificarlo." : "Collega un Trust GXT 164 Sikanda via USB."),
      h("div", { class: "hint" }, "Per ora è l'unico mouse supportato.")));
    return;
  }
  // collegato alla tastiera: si mostra quello che il mouse riceve davvero
  const shown = cfg.linked ? m.shown || cfg : cfg;
  const art = h("div", { class: "mouse-art", html: mouseArt(shown) });
  const link = h("div", { class: "card" },
    h("h4", {}, ic("link"), "Collega alla tastiera", h("span", { class: "badge" + (cfg.linked ? " ok" : "") }, cfg.linked ? "attivo" : "spento")),
    h("label", { class: "opt" },
      h("div", { class: "txt" }, h("b", {}, "Il mouse segue i colori e l'effetto della tastiera"),
        h("span", {}, linkText(cfg.linked))),
      h("input", { type: "checkbox", class: "switch", checked: cfg.linked, onchange: (e) =>
        // scollegando, il mouse tiene le luci che ha in quel momento
        setMouse(e.target.checked ? { linked: true } : { ...(m.shown || {}), linked: false }) })));
  if (cfg.linked && settings.enabled && (settings.effect === "gradiente" || settings.effect === "pulsazione")) {
    const mid = { r: (settings.color1.r + settings.color2.r) / 2, g: (settings.color1.g + settings.color2.g) / 2, b: (settings.color1.b + settings.color2.b) / 2 };
    link.append(h("div", { class: "row" }, h("span", { class: "label" }, "Colore del mouse"),
      h("div", { class: "seg", style: "width:420px" }, [["primo", "Colore 1", settings.color1], ["secondo", "Colore 2", settings.color2], ["intermedio", "Intermedio", mid]].map(([v, t, c]) =>
        h("button", { class: v === (cfg.linkColor || "primo") ? "on" : "", onclick: () => setMouse({ linkColor: v }) },
          h("span", { class: "row", style: "gap:7px" }, h("i", { class: "pick", style: `background:${rgbToHex(c)}` }), t))))));
  }
  const cards = [link];
  if (!cfg.linked) {
    const animated = cfg.effect === "respiro" || cfg.effect === "cambioColore";
    const rows = [h("h4", {}, ic("lightbulb"), "Luci"),
      h("div", { class: "row" }, h("span", { class: "label" }, "Effetto"),
        h("div", { class: "seg grow" }, MOUSE_EFFECTS.map(([v, t, i]) =>
          h("button", { class: v === cfg.effect ? "on" : "", onclick: () => setMouse({ effect: v }) }, h("span", { class: "row", style: "gap:6px" }, ic(i, 14), t)))))];
    if (cfg.effect === "fisso" || cfg.effect === "respiro") {
      const v = rgbToHex(cfg.color);
      rows.push(h("div", { class: "row" }, h("span", { class: "label" }, "Colore"),
        h("div", { class: "swatches grow" }, SWATCHES.map((c) => h("button", { class: "swatch", style: `background:${c}`, title: c, "aria-label": "Colore " + c, onclick: () => setMouse({ color: hexToRgb(c) }) }))),
        h("input", { class: "hex", value: v, "aria-label": "Colore esadecimale", onchange: (e) => {
            const t = e.target.value.trim().replace("#", "");
            if (/^[0-9a-fA-F]{6}$/.test(t)) setMouse({ color: hexToRgb(t) });
          } }),
        // mentre si trascina cambia solo l'anteprima; nel mouse si scrive alla fine
        h("input", { type: "color", value: v, "aria-label": "Scegli colore",
          oninput: (e) => { art.innerHTML = mouseArt({ ...cfg, color: hexToRgb(e.target.value) }); },
          onchange: (e) => setMouse({ color: hexToRgb(e.target.value) }) })));
    }
    if (cfg.effect === "cambioColore") rows.push(h("div", { class: "hint" }, "Tutti i colori, uno dopo l'altro: li decide il mouse e non si possono scegliere."));
    if (cfg.effect !== "spento") rows.push(h("div", { class: "row" }, h("span", { class: "label" }, "Luminosità"),
      h("div", { style: "width:300px" }, seg(LEVELS, cfg.level, (v) => setMouse({ level: v })))));
    if (animated) rows.push(h("div", { class: "row" }, h("span", { class: "label" }, "Velocità"),
      h("div", { style: "width:300px" }, seg(SPEEDS, cfg.speed, (v) => setMouse({ speed: v })))));
    cards.push(h("div", { class: "card" }, rows));
  }
  if (m.buttons.length) cards.push(mouseButtons());
  el.replaceChildren(head, art, h("div", { class: "cards" }, cards),
    h("footer", { class: "foot" }, h("i", { class: "dot ok" }), h("span", {}, "Luci e tasti restano nel mouse anche con Emberkeys chiusa.")));
}
// tasti laterali, DPI e clic della rotella: il mouse esegue le azioni da solo
const MOUSE_KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "DPI +", "DPI −", "Rotella"];
const TRACKPAD = ["schermataPrec", "schermataSucc", "missionControl", "expose", "indietro", "avanti", "scrivania", "cerca"];
let mouseActions = [], buttonsMsg = "";
async function setButtons(list) {
  buttonsMsg = "";
  try {
    await invoke("set_mouse_buttons", { buttons: list });
    for (const [i, id] of list) S.mouse.buttons[i] = id;
    S.mouse.buttonsPending = list.length; S.mouse.buttonsError = null;
  } catch (e) { buttonsMsg = String(e); }
  renderMouse();
}
function mouseButtons() {
  const m = S.mouse, busy = m.buttonsPending > 0;
  const groups = [...new Set(mouseActions.map((a) => a.group))];
  const row = (name, i) => {
    const now = m.buttons[i];
    const sel = h("select", { class: "grow", "aria-label": "Azione del tasto " + name, disabled: busy, onchange: (e) => { const v = e.target.value; e.target.blur(); setButtons([[i, v]]); } },
      now ? null : h("option", { value: "", selected: true, disabled: true }, "Altro (impostato fuori da Emberkeys)"),
      groups.map((g) => {
        const opts = mouseActions.filter((a) => a.group === g && !(i === 10 && a.id === "clicCentrale")).map((a) =>
          h("option", { value: a.id, selected: a.id === now, disabled: !a.available },
            (a.id === "fabbrica" ? (i < 8 ? "Numero " + name : i === 10 ? "Clic centrale" : name) + " (originale)" : a.name) + (a.available ? "" : " (disattivata in macOS)")));
        return g ? h("optgroup", { label: g }, opts) : opts;
      }).flat());
    return h("div", { class: "mkey" }, h("span", { class: "cap" }, name), sel);
  };
  const err = buttonsMsg || m.buttonsError;
  return h("div", { class: "card" },
    h("h4", {}, ic("mouse"), "Tasti", busy ? h("span", { class: "badge" }, "salvo nel mouse…") : null),
    h("div", { class: "row" }, h("div", { class: "hint grow" }, "Il mouse esegue le azioni da solo: funzionano anche con Emberkeys chiusa e senza permessi."),
      h("button", { class: "btn accent", disabled: busy, onclick: () => setButtons(TRACKPAD.map((id, i) => [i, id]).filter(([, id]) => mouseActions.find((a) => a.id === id)?.available)) }, ic("layout-grid", 14), "Gesti del trackpad"),
      h("button", { class: "btn", disabled: busy, onclick: () => setButtons(MOUSE_KEYS.map((_, i) => [i, "fabbrica"])) }, ic("refresh-cw", 14), "Originali")),
    err ? h("div", { class: "hint", style: "color:var(--warn)" }, err) : null,
    h("div", { class: "mkeys" }, MOUSE_KEYS.map(row)));
}
function linkText(on) {
  if (!on) return "Cambi la tastiera e il mouse la segue da solo.";
  if (!settings.enabled) return "Le luci personalizzate della tastiera sono spente: il mouse resta com'è.";
  return {
    statico: "Stesso colore della tastiera.",
    perTasto: "Colore più usato tra i tasti che hai dipinto.",
    gradiente: settings.animatedGradient ? "Il mouse mostra un colore alla volta: respira con quello che scegli qui sotto." : "Il mouse mostra un colore alla volta: scegli quale qui sotto.",
    respiro: "Stesso colore e stesso effetto. Il ritmo è quello del mouse: simile, non identico.",
    pulsazione: "Il mouse mostra un colore alla volta: respira con quello che scegli qui sotto.",
    onda: "Arcobaleno del mouse. Il ritmo è il suo, non quello della tastiera.",
    spettro: "Arcobaleno del mouse. Il ritmo è il suo, non quello della tastiera.",
    spento: "Spento come la tastiera.",
  }[settings.effect];
}

// ---------- schede ----------
$("#tabs").addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  tab = b.dataset.tab;
  document.querySelectorAll("#tabs button").forEach((x) => x.classList.toggle("on", x === b));
  for (const t of ["light", "keys", "macro", "mouse"]) $("#tab-" + t).classList.toggle("hidden", t !== tab);
  renderAll();
});

function renderAll() {
  renderLight();
  if (tab === "keys") renderKeys();
  if (tab === "macro") renderMacros();
  if (tab === "mouse") renderMouse();
  if (tab === "light") layoutKeyboard();
}

// stato dal motore (tastiere, permessi, OpenRGB) ogni secondo e mezzo
async function poll() {
  try {
    const n = await invoke("get_state");
    const changed = JSON.stringify([n.keyboards, n.light, n.permissions, n.profiles]) !==
      JSON.stringify([S.keyboards, S.light, S.permissions, S.profiles]);
    // l'interruttore nell'icona della barra dei menu può cambiare "enabled"
    const enabledChanged = n.settings.enabled !== settings.enabled;
    const mouseChanged = JSON.stringify(n.mouse) !== JSON.stringify(S.mouse);
    S = { ...n, macros: S.macros, configs: S.configs };
    // non ridisegnare mentre si usa la tavolozza o il campo del colore
    if (mouseChanged && tab === "mouse" && !$("#tab-mouse").querySelector("input:not([type=checkbox]):focus, select:focus")) renderMouse();
    if (enabledChanged) settings.enabled = n.settings.enabled;
    if (changed || enabledChanged) {
      renderHeader(); renderSidebar();
      if (tab === "keys") renderKeys();
      if (tab === "light") renderColumns();
    }
  } catch (_) {}
  setTimeout(poll, 1500);
}

(async function init() {
  hydrateIcons();
  S = await invoke("get_state");
  mouseActions = await invoke("get_mouse_actions");
  settings = S.settings;
  renderAll();
  previewLoop();
  setTimeout(poll, 1500);
})();
