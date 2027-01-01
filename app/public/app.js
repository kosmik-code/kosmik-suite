// The window: the rail, the sections (each part's own page in a frame), the settings they share, and
// the first screen that brings the old programs' settings in.
import { has, language, setLanguage, t } from "/i18n.js";

const $ = (s, r = document) => r.querySelector(s);
const SVG = "http://www.w3.org/2000/svg";
const ICONS = {
  control: "M4 5h12v8H9l-3 3v-3H4z",
  layouts: "M3 4h14v12H3zM3 9h9M12 4v12",
  voice: "M10 3a2.5 2.5 0 0 1 2.5 2.5v4a2.5 2.5 0 0 1-5 0v-4A2.5 2.5 0 0 1 10 3zM5 9.5a5 5 0 0 0 10 0M10 14.5V17",
  stagehand: "M4 5h5v5H4zM11 5h5v5h-5zM4 12h5v4H4zM12 11.5l4 2.5-4 2.5z",
  settings: "M3 6h8M15 6h2M3 14h2M9 14h8M13 4v4M7 12v4",
};
const PAGES = { control: "/", layouts: "/", voice: "/editor/", stagehand: "/" };
const OLD = { control: "Kosmik Control", layouts: "Kosmik Layouts", voice: "Kosmik Voice", stagehand: "Kosmik Stagehand" };
const SECTIONS = ["control", "layouts", "voice", "stagehand", "settings"];

let S = null;
let version = null;
let section = "";
let drawn = ""; // what the stage shows now, so it is only rebuilt when that changes
const frames = {}; // part -> its frame, kept while the window lives so nothing typed is lost

function h(tag, props = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k === "text") el.textContent = v;
    else if (k.startsWith("on")) el[k] = v;
    else if (k === "checked" || k === "value") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  el.append(...kids.flat().filter((k) => k != null && k !== false));
  return el;
}
function icon(name) {
  const svg = document.createElementNS(SVG, "svg");
  for (const [k, v] of Object.entries({ viewBox: "0 0 20 20", fill: "none", stroke: "currentColor", "stroke-width": 1.6, "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" })) svg.setAttribute(k, v);
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

function toast(text, tone = "ok") {
  const box = $("#toast");
  box.textContent = text;
  box.className = `toast tone-${tone}`;
  box.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (box.hidden = true), tone === "ok" ? 3000 : 6000);
}

/** Asks the program for something. Throws with `code` when it says no. */
async function api(path, method, body) {
  const res = await fetch(path, { method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(data.error), { code: data.error, fields: data.fields });
  if (data.version) apply(data);
  return data;
}
const said = (e) => (has(`err.${e.code}`) ? t(`err.${e.code}`) : t("err.other"));
const attempt = (p) => p.catch((e) => toast(said(e), "bad"));

// ---------------------------------------------------------------- rail

/** Draws a list of the rail only when what it says changed, and leaves the focus on the same button. */
function draw(box, sig, make) {
  if (box.dataset.sig === sig) return;
  box.dataset.sig = sig;
  const id = box.contains(document.activeElement) ? document.activeElement.dataset.id : null;
  box.replaceChildren(...make());
  if (id) box.querySelector(`[data-id="${id}"]`)?.focus();
}

function renderRail() {
  const update = S?.update?.state === "available";
  draw($("#sections"), JSON.stringify([language(), section, update, S?.parts.map((p) => [p.id, p.state])]), () => SECTIONS.map((id) => {
    const part = S?.parts.find((p) => p.id === id);
    const label = id === "settings" ? t("settings") : t(`part.${id}`);
    const why = part && (part.state === "failed" ? t("state.failedShort") : part.state === "off" ? t("state.offShort") : "");
    const news = id === "settings" && update;
    return h("a", { href: `#${id}`, "data-id": id, class: [id === section && "active", part?.state === "off" && "off"].filter(Boolean).join(" "), "aria-current": id === section ? "page" : null, title: why ? `${label}: ${why}` : label },
      icon(id), h("span", { text: label }), part?.state === "failed" || news ? h("i", { class: "mark", ...(news ? { style: "background:var(--accent)" } : {}) }) : null);
  }));
  $("#sections").setAttribute("aria-label", t("sections"));

  const obs = !S ? null : S.obs.state === "connected" ? ["ok", t("sig.connected"), ""]
    : S.obs.state === "connecting" ? ["warn", t("sig.connecting"), "settings"]
    : [S.obs.why === "obs_closed" ? "" : "bad", t(`obs.${S.obs.why ?? "obs_closed"}`), "settings"];
  const discord = !S ? null : S.discord == null ? ["", t("sig.off"), "settings"] : S.discord === "ready" ? ["ok", t("sig.connected"), "voice"]
    : S.discord === "connecting" ? ["warn", t("sig.connecting"), "voice"]
    : [S.discord === "discord_closed" ? "" : "warn", t(has(`discord.${S.discord}`) ? `discord.${S.discord}` : "discord.other"), "voice"];
  const bot = !S ? null : S.bot == null ? ["", t("sig.off"), "settings"] : S.bot === "online" ? ["ok", t("sig.connected"), "control"]
    : S.bot === "connecting" ? ["warn", t("sig.connecting"), "control"]
    : [["auth", "denied"].includes(S.bot) ? "bad" : "", t(has(`bot.${S.bot}`) ? `bot.${S.bot}` : "bot.offline"), "control"];
  const signals = [["obs", obs], ["discord", discord], ["bot", bot]];
  draw($("#signals"), JSON.stringify([language(), signals]), () => signals.map(([id, s]) => {
    const [tone, text, to] = s ?? ["", "", ""];
    return h("button", { type: "button", "data-id": id, class: `tone-${tone}`, title: `${t(`sig.${id}`)}: ${text}`, onclick: () => go(to || "settings") },
      h("i"), h("b", { text: t(`sig.${id}`) }), h("small", { text }));
  }));
  $("#signals").setAttribute("aria-label", t("signals"));
}

// ---------------------------------------------------------------- the parts' pages

const settings = () => ({ type: "kosmik:set", look: document.documentElement.dataset.ui, lang: language() });
const tellAll = () => { for (const f of Object.values(frames)) f.contentWindow?.postMessage(settings(), "*"); };

function frameOf(part) {
  if (!frames[part.id]) {
    const f = h("iframe", { title: t(`part.${part.id}`), src: `${part.url}${PAGES[part.id]}?look=${document.documentElement.dataset.ui}`, allow: "clipboard-read; clipboard-write; fullscreen" });
    f.onload = () => f.contentWindow.postMessage(settings(), "*");
    frames[part.id] = f;
  }
  return frames[part.id];
}

addEventListener("message", (e) => {
  const from = Object.keys(frames).find((id) => frames[id].contentWindow === e.source);
  if (!from) return;
  if (e.data?.type === "kosmik:go" && SECTIONS.includes(e.data.to)) go(e.data.to);
  // The program keeps the window while a page has edits that aren't saved.
  if (e.data?.type === "kosmik:dirty") {
    if (e.data.dirty === true) unsaved.add(from); else unsaved.delete(from);
    tellUnsaved();
  }
});
const unsaved = new Set();
let told = null; // what the program was last told
function tellUnsaved() {
  const parts = [...unsaved], now = parts.join();
  if (now === told) return;
  told = now;
  fetch("/api/dirty", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ parts }) }).catch(() => { told = null; });
}

/** Instead of a page: the part is off, on its way, or couldn't start. */
function waiting(part) {
  const name = t(`part.${part.id}`);
  const say = (title, text, ...buttons) => h("div", { class: "wait" }, h("h2", { text: title }), h("p", { text }), buttons.length ? h("div", { class: "actions" }, ...buttons) : null);
  const again = (cls) => h("button", { type: "button", class: cls, text: t("tryAgain"), onclick: () => attempt(api("/api/part", "POST", { id: part.id, do: "restart" })) });
  if (part.state === "off") {
    return say(t("state.off", { name }), t(`about.${part.id}`), h("button", { type: "button", class: "primary", text: t("turnOn"), onclick: () => attempt(api("/api/settings", "PUT", { parts: { [part.id]: true } })) }));
  }
  if (part.state === "failed") {
    const busy = part.code === "port_busy";
    return say(t("state.failed", { name }), t(`why.${part.code}`, { detail: part.detail, old: OLD[part.id] }),
      busy ? h("button", { type: "button", class: "primary", text: t("takeover"), onclick: () => attempt(api("/api/part", "POST", { id: part.id, do: "takeover" })) }) : null, again(busy ? "" : "primary"));
  }
  return say(name, t("state.starting"));
}

// ---------------------------------------------------------------- settings: OBS

let form = null; // what is typed in the OBS form, or null while it shows what is saved
let formErrors = {};

function obsCard() {
  const info = S.obsInfo;
  const shown = { mode: info.mode, host: info.host, port: info.mode === "manual" ? info.port : info.detected?.port ?? info.port, password: "", clear: false };
  const v = { ...shown, ...form };
  const edit = (k) => (e) => {
    form = { ...shown, ...form, [k]: e.target.type === "checkbox" ? e.target.checked : e.target.value };
    if (k === "mode") renderStage(true);
  };
  const fixed = info.source === "env";
  const err = (k) => (formErrors[k] ? h("span", { class: "tone-bad", text: t(`obs.err.${k}`) }) : null);
  const on = S.obs.state === "connected";
  const status = on ? t("obs.on", { url: info.url }) : S.obs.state === "connecting" ? t("obs.trying") : t(`obs.${S.obs.why ?? "obs_closed"}`);
  const radio = (mode) => h("label", {}, h("input", { type: "radio", name: "mode", value: mode, checked: v.mode === mode, disabled: fixed, onchange: () => edit("mode")({ target: { value: mode } }) }), h("b", { text: t(`obs.${mode}`) }), h("small", { text: t(`obs.${mode}Hint`) }));
  return h("form", {
    class: "card", id: "obs", autocomplete: "off", novalidate: true,
    onsubmit: async (e) => {
      e.preventDefault();
      const sent = form, v = { ...shown, ...form }; // what is typed by now, not what was there when this was drawn
      const body = v.mode === "manual" ? { mode: "manual", host: String(v.host).trim(), port: Number(v.port) || 0 } : { mode: "auto" };
      if (v.mode === "manual" && v.password) body.password = v.password;
      else if (v.mode === "manual" && v.clear) body.clearPassword = true;
      formErrors = {};
      e.submitter.disabled = true;
      try {
        await api("/api/obs", "PUT", body);
        if (form === sent) form = null;
        toast(S.obs.state === "connected" ? t("obs.on", { url: S.obsInfo.url }) : t(`obs.${S.obs.why ?? "obs_closed"}`), S.obs.state === "connected" ? "ok" : "bad");
      } catch (x) {
        if (x.fields) for (const f of x.fields) formErrors[f.field] = true;
        else toast(said(x), "bad");
      }
      renderStage(true);
    },
  },
    h("h2", { text: t("obs.title") }),
    h("p", { class: "hint", text: t("obs.lead") }),
    h("p", { class: `msg tone-${on ? "ok" : S.obs.state === "connecting" ? "warn" : "bad"}`, text: status }),
    !on && ["obs_off", "obs_not_found"].includes(S.obs.why) ? h("p", { class: "msg", text: t("obs.enable") }) : null,
    fixed ? h("p", { class: "msg tone-warn", text: t("obs.env") }) : null,
    h("fieldset", { class: "choice" }, radio("auto"), radio("manual")),
    v.mode === "manual" ? [
      h("div", { class: "pair" },
        h("label", { class: "field" }, h("span", { text: t("obs.host") }), h("input", { class: "mono-input", name: "host", spellcheck: "false", value: v.host, oninput: edit("host") }), err("host")),
        h("label", { class: "field" }, h("span", { text: t("obs.port") }), h("input", { type: "number", name: "port", min: 1, max: 65535, value: v.port, oninput: edit("port") }), err("port"))),
      h("label", { class: "field" }, h("span", { text: t("obs.password") }), h("input", { type: "password", name: "password", autocomplete: "new-password", placeholder: info.hasPassword ? t("obs.passSaved") : "", value: v.password, oninput: edit("password") }), err("password")),
      info.hasPassword ? h("label", { class: "check field" }, h("input", { type: "checkbox", checked: v.clear, onchange: edit("clear") }), t("obs.clear")) : null,
      h("p", { class: "hint", text: t("obs.where") }),
    ] : null,
    h("div", { class: "actions" },
      h("button", { class: "primary", disabled: fixed, text: t("obs.save") }),
      on ? null : h("button", { type: "button", text: t("obs.retry"), onclick: async (e) => { e.target.disabled = true; await attempt(api("/api/obs/reconnect", "POST")); renderStage(true); } })));
}

// ---------------------------------------------------------------- settings: hotkeys

let listening = null; // the hotkey waiting for new keys
let refused = null; // why the last ones were refused
let listenTimer;

const caps = (key) => key.split("+").flatMap((k, i) => (i ? ["+", h("kbd", { text: k })] : [h("kbd", { text: k })]));

/** The combination a key press makes, or null for keys hotkeys can't use. */
function combo(e) {
  const key = /^Key([A-Z])$/.exec(e.code)?.[1] ?? /^Digit(\d)$/.exec(e.code)?.[1] ?? /^F([1-9]|1\d|2[0-4])$/.exec(e.code)?.[0];
  return key && [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", key].filter(Boolean).join("+");
}
// While listening nothing is registered with Windows, so even the current keys reach this page.
let pausing = Promise.resolve();
const pause = (paused) => (pausing = pausing.then(() => api("/api/hotkeys/pause", "POST", { paused })).catch(() => {}));

async function listen(id) {
  listening = id;
  refused = null;
  renderStage(true);
  $("#listening")?.focus();
  clearTimeout(listenTimer);
  listenTimer = setTimeout(stopListening, 28000);
  await pause(true);
}
function stopListening() {
  if (!listening) return;
  const id = listening;
  listening = refused = null;
  clearTimeout(listenTimer);
  renderStage(true);
  $(`[data-change="${CSS.escape(id)}"]`)?.focus();
  pause(false);
}
async function setKey(id, key) {
  try {
    await api("/api/hotkeys", "PUT", { id, key });
    if (listening) stopListening();
  } catch (e) {
    if (listening) refused = e.code;
    else toast(t(has(`hk.err.${e.code}`) ? `hk.err.${e.code}` : "hk.err.failed"), "bad");
  }
  renderStage(true);
  if (!listening) $(`[data-change="${CSS.escape(id)}"]`)?.focus();
}
addEventListener("keydown", (e) => {
  if (!listening) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.key === "Escape" || e.key === "Tab") return stopListening();
  if (["Control", "Alt", "Shift", "Meta", "AltGraph", "OS"].includes(e.key)) return;
  const keys = combo(e);
  if (keys) return setKey(listening, keys);
  refused = "unsupported_key";
  renderStage(true);
}, true);
addEventListener("blur", stopListening);

function hotkeysCard() {
  const rows = [];
  for (const part of ["control", "layouts", "voice", "stagehand"]) {
    const keys = S.hotkeys.filter((k) => k.id.startsWith(`${part}.`));
    if (S.parts.find((p) => p.id === part)?.state === "off" || !keys.length) continue;
    rows.push(h("div", { class: "part", text: t(`part.${part}`) }));
    for (const k of keys) {
      const now = listening === k.id;
      const why = now ? refused : k.error;
      const name = k.label != null ? t("hk.layout", { name: k.label }) : t(`hk.${k.id}`);
      rows.push(h("div", {},
        h("span", { class: "grow", text: name }),
        now ? h("span", { class: "keys listening", id: "listening", tabindex: "-1", role: "status", text: t("hk.press") }) : h("span", { class: "keys" }, k.key ? caps(k.key) : t("hk.none")),
        now ? h("button", { type: "button", class: "small", text: t("hk.cancel"), onclick: stopListening })
          : h("button", { type: "button", class: "small", "data-change": k.id, "aria-label": t("hk.changeFor", { name }), disabled: listening != null, text: t("hk.change"), onclick: () => listen(k.id) }),
        !now && k.key ? h("button", { type: "button", class: "small off", text: "×", title: t("hk.off"), "aria-label": t("hk.offFor", { name }), onclick: () => setKey(k.id, "") }) : null,
        !now && !k.key && k.default ? h("button", { type: "button", class: "small", text: t("hk.default", { key: k.default }), "aria-label": t("hk.defaultFor", { key: k.default, name }), onclick: () => setKey(k.id, k.default) }) : null,
        why ? h("p", { class: "tone-bad", text: t(has(`hk.err.${why}`) ? `hk.err.${why}` : "hk.err.failed") }) : null));
    }
  }
  return h("section", { class: "card" }, h("h2", { text: t("hk.title") }), h("p", { class: "hint", text: t("hk.lead") }), h("div", { class: "rows hotkeys" }, ...rows));
}

// ---------------------------------------------------------------- settings: the rest

function lookAndLanguage() {
  const looks = h("div", { id: "looks" });
  KosmikUI.mountLooks(looks, { studio: "Studio", daylight: "Daylight", pixel: "Pixel" });
  const lang = h("div", { class: "seg" }, ...[["es", "Español"], ["en", "English"]].map(([id, name]) => h("button", { type: "button", lang: id, class: language() === id ? "active" : "", "aria-pressed": String(language() === id), text: name, onclick: () => { setLanguage(id); everything(); attempt(api("/api/settings", "PUT", { lang: id })); } })));
  return [looks, lang];
}

function partsCard() {
  return h("section", { class: "card" }, h("h2", { text: t("set.parts") }), h("p", { class: "hint", text: t("set.partsLead") }),
    h("div", { class: "rows" }, ...S.parts.map((p) => h("label", {},
      h("span", { class: "grow" }, h("b", { text: t(`part.${p.id}`) }), h("small", { text: p.state === "failed" ? t("state.failedShort") : t(`about.${p.id}`) })),
      h("input", { type: "checkbox", class: "switch", role: "switch", checked: p.on, onchange: (e) => attempt(api("/api/settings", "PUT", { parts: { [p.id]: e.target.checked } })).then(() => renderStage(true)) })))));
}

/** Runs something that must not happen while live; offers to go on when OBS can't say. */
async function whenNotLive(run, box) {
  try {
    await run(false);
  } catch (e) {
    if (e.code !== "live_unknown") return box.replaceChildren(h("p", { class: "msg tone-bad", text: said(e) }));
    box.replaceChildren(h("p", { class: "msg tone-warn", text: said(e) }), h("button", { type: "button", text: t("err.sure"), onclick: async () => {
      box.replaceChildren();
      try { await run(true); } catch (x) { box.replaceChildren(h("p", { class: "msg tone-bad", text: said(x) })); }
    } }));
  }
}

function updateCard() {
  if (S.autostart == null) return null; // no desktop program behind this page
  const u = S.update;
  const box = h("div");
  const ready = u?.state === "available";
  const text = !u ? "" : ready ? t(u.failed ? "up.failed" : "up.available", { v: u.version }) : t(`up.${u.state}`);
  return h("section", { class: "card" }, h("h2", { text: t("set.updates") }),
    h("p", { class: "msg", text: [t("set.version", { v: S.version }) + ".", text].join(" ") }),
    h("div", { class: "actions" },
      ready ? h("button", { type: "button", class: "primary", text: t("up.install"), onclick: () => whenNotLive((sure) => api("/api/update", "POST", { do: "install", sure }), box) }) : null,
      ready ? h("a", { href: u.url, target: "_blank", rel: "noopener noreferrer", text: t("up.changes") }) : null,
      ready || ["installing", "checking"].includes(u?.state) ? null : h("button", { type: "button", text: t("set.check"), onclick: () => attempt(api("/api/update", "POST", { do: "check" })) })), box);
}

function supportCard() {
  const row = (id, url) => h("div", {}, h("span", { class: "grow" }, h("b", { text: t(`sup.${id}`) }), h("small", { text: t(`sup.${id}Hint`) })),
    h("a", { class: "framed", href: url, target: "_blank", rel: "noopener noreferrer", "aria-label": t("sup.openFor", { name: t(`sup.${id}`) }), text: t("sup.open") }));
  return h("section", { class: "card" }, h("h2", { text: t("sup.title") }), h("p", { class: "hint", text: t("sup.lead") }),
    h("div", { class: "rows" }, row("kofi", "https://ko-fi.com/kosmikgg"), row("github", "https://github.com/kosmik-code/kosmik-suite")));
}

function oldCard() {
  if (!S.old.length) return null;
  const box = h("div");
  return h("section", { class: "card" }, h("h2", { text: t("move.again") }), h("p", { class: "hint", text: t("move.againLead") }),
    h("div", { class: "actions" }, h("button", { type: "button", text: t("move.againGo"), onclick: async () => {
      if (await KosmikUI.ask(t("move.confirmAgain"))) whenNotLive(async (sure) => { await api("/api/move", "POST", { import: true, autostart: S.autostart, sure }); reloadFrames(); toast(t("move.done")); }, box);
    } })), box, h("p", { class: "hint", style: "margin:12px 0 0", text: t("move.uninstall") }));
}

/** New settings: pages opened before show old ones. */
function reloadFrames() {
  for (const id of Object.keys(frames)) { frames[id].remove(); delete frames[id]; }
  unsaved.clear();
  tellUnsaved();
  drawn = "";
}

function settingsPage() {
  const [looks, lang] = lookAndLanguage();
  const general = h("section", { class: "card" }, h("h2", { text: t("set.general") }),
    h("div", { class: "field" }, h("span", { text: t("set.look") }), looks), h("div", { class: "field" }, h("span", { text: t("set.lang") }), lang),
    S.autostart == null ? null : h("div", { class: "rows" }, h("label", {}, h("span", { class: "grow" }, h("b", { text: t("set.autostart") }), h("small", { text: t("set.autostartHint") })),
      h("input", { type: "checkbox", class: "switch", role: "switch", checked: S.autostart, onchange: (e) => attempt(api("/api/autostart", "PUT", { on: e.target.checked })) }))));
  return h("div", { class: "sheet" }, h("div", {}, obsCard(), hotkeysCard()), h("div", {}, partsCard(), general, updateCard(), supportCard(), oldCard()));
}

// ---------------------------------------------------------------- moving in

let busy = false;
let autostart = true;

function movePage() {
  const some = S.old.length > 0;
  const box = h("div", { class: "actions" });
  const [looks, lang] = lookAndLanguage();
  const move = (bring) => async (sure) => {
    busy = true;
    renderStage(true);
    try {
      await api("/api/move", "POST", { import: bring, autostart, sure });
      reloadFrames();
      go("control");
      if (bring) toast(t("move.done"));
    } finally {
      busy = false;
      renderStage(true);
    }
  };
  const tick = S.autostart == null ? null : h("label", { class: "check" }, h("input", { type: "checkbox", checked: autostart, onchange: (e) => (autostart = e.target.checked) }), t("move.autostart"));
  const start = (bring) => () => whenNotLive(move(bring), $("#move-msg"));
  return h("div", { class: "move" },
    h("div", { class: "corner" }, h("h2", { class: "brand" }, h("span", { class: "brand-mark" }), "Kosmik", h("span", { text: "Suite" })), lang),
    h("h1", { text: t("move.title") }), h("p", { class: "lead", text: t("move.lead") }),
    some ? h("section", { class: "card" }, h("h2", { text: t("move.found") }), h("div", { class: "rows" }, ...S.old.map((o) => h("div", {}, h("b", { text: o.name }), h("small", { text: t(`move.count.${o.id}${o.count === 1 ? ".1" : ""}`, { n: o.count }) }))))) : h("p", { text: t("move.none") }),
    some ? h("section", {}, h("h3", { text: t("move.what"), style: "margin-bottom:8px" }), h("ul", {}, ...["close", "copy", "startup"].map((k) => h("li", { text: t(`move.do.${k}`) })))) : null,
    h("div", { class: "field" }, h("span", { text: t("set.look") }), looks), tick,
    h("div", { class: "foot" },
      h("button", { type: "button", class: "primary", disabled: busy, text: busy ? t("move.moving") : some ? t("move.go") : t("move.begin"), onclick: start(some) }),
      some ? h("button", { type: "button", disabled: busy, text: t("move.fresh"), onclick: async () => (await KosmikUI.ask(t("move.confirmFresh"))) && start(false)() }) : null),
    h("div", { id: "move-msg" }, box));
}

// ---------------------------------------------------------------- the stage

/** Everything settings show, so typing isn't interrupted by a look that found nothing new. */
const settingsSig = () => JSON.stringify([S.parts.map((p) => [p.on, p.state]), S.obs, S.obsInfo, S.hotkeys, S.autostart, S.update, S.old, S.version]);

function renderStage(force = false) {
  const stage = $("#stage");
  if (!S) return;
  document.body.classList.toggle("moving", !S.ready);
  const part = S.parts.find((p) => p.id === section);
  const on = S.ready && part?.state === "on";
  const sig = [language(), S.ready, section, !S.ready ? JSON.stringify(S.old) : on ? part.url : part ? JSON.stringify(part) : settingsSig()].join("|");
  if (sig === drawn && !force) return;
  if (force && on && sig === drawn) return;
  drawn = sig;
  // Frames stay in the document (moving one would load it again): the others are only hidden.
  for (const [id, f] of Object.entries(frames)) f.hidden = !(on && id === section);
  if (on) {
    const f = frameOf(part);
    if (!f.isConnected) stage.append(f);
    f.hidden = false;
    for (const el of [...stage.children]) if (el.tagName !== "IFRAME") el.remove();
    return;
  }
  const old = [...stage.children].find((el) => el.tagName !== "IFRAME");
  const keep = { y: stage.scrollTop, name: stage.contains(document.activeElement) ? document.activeElement.name : "" };
  const page = !S.ready ? movePage() : part ? waiting(part) : settingsPage();
  if (old) old.replaceWith(page); else stage.append(page);
  stage.scrollTop = keep.y;
  if (keep.name) page.querySelector(`[name="${keep.name}"]`)?.focus();
}

function go(to) {
  if (location.hash !== `#${to}`) location.hash = to;
  else navigate();
}
function navigate() {
  const asked = location.hash.slice(1);
  const before = section;
  section = SECTIONS.includes(asked) ? asked : S?.parts.find((p) => p.on)?.id ?? "settings";
  if (before === "settings" && section !== before) { form = null; formErrors = {}; stopListening(); }
  renderRail();
  renderStage();
  if (before !== section) $("#stage").scrollTop = 0;
}
addEventListener("hashchange", navigate);

/** After a change of language: every text again, here and in the parts. */
function everything() {
  renderRail();
  renderStage(true);
  tellAll();
}
document.addEventListener("kosmik:look", (e) => {
  tellAll();
  if (S && e.detail !== S.look) attempt(api("/api/settings", "PUT", { look: e.detail }));
});

function apply(next) {
  // A new version after an update: load its page.
  if (version && next.version !== version) return location.reload();
  version = next.version;
  const first = !S;
  S = next;
  if (S.look && S.look !== document.documentElement.dataset.ui) KosmikUI.setLook(S.look);
  if (S.lang && S.lang !== language()) { setLanguage(S.lang); if (!first) return everything(); }
  if (first || !section) return navigate();
  renderRail();
  renderStage();
}

/** Before the program answers for the first time. The page takes this place as soon as it does. */
function opening(text) {
  $("#stage").replaceChildren(h("div", { class: "wait", role: "status" }, h("h2", { text: "Kosmik Suite" }), h("p", { text })));
}

async function poll() {
  try {
    const r = await fetch("/api/state", { signal: AbortSignal.timeout(6000) });
    if (!r.ok) throw new Error();
    apply(await r.json());
  } catch {
    if (S) toast(t("offline"), "bad"); else opening(t("noAnswer"));
  }
  setTimeout(poll, document.hidden ? 5000 : 1500);
}

setLanguage(language());
renderRail();
opening(t("state.starting"));
poll();
