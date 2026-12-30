import { readObs, streamMetrics } from "./health.js";
import { t, getLanguage } from "./i18n.js";

const label = (key, params) => t("health." + key, params);
const number = (n, suffix = "") => Number.isFinite(n)
  ? n.toLocaleString(getLanguage(), { maximumFractionDigits: 1 }) + suffix : "—";
const elapsed = (ms) => [ms / 3600000, ms / 60000 % 60, ms / 1000 % 60]
  .map((n) => String(Math.floor(n)).padStart(2, "0")).join(":");

function readings(h, sample) {
  const cell = (title, text, tone = "") => h("div", {},
    h("dt", { class: "hint", text: title }),
    h("dd", { class: tone ? "msg tone-" + tone : "", text }));
  const grid = (...cells) => h("dl", { class: "health-grid" }, ...cells);
  const note = (text, tone = "") => h("p", { class: "hint tone-" + tone, text });
  if (!sample) return [];

  const { stats, metrics: m, sources, scene, partial } = sample;
  const group = (kind) => {
    const items = sources.filter((s) => s.kind === kind);
    const rows = items.map(({ name, status }) => h("li", {},
      h("span", { text: name }),
      h("span", { class: "hint tone-" + (status === "active" ? "ok" : ["empty", "inactive"].includes(status) ? "warn" : ""), text: label(status) })));
    return h("div", {}, h("strong", { text: label(kind) }),
      items.length ? h("ul", {}, ...rows) : note(label(partial ? "unknown" : "none")));
  };
  const dropText = number(m.drops) + (m.percent == null ? "" : " · " + number(m.percent, "%"));
  const result = [
    grid(cell(label("scene"), scene || "—"),
      cell(label("stream"), label(m.state) + (m.ms == null ? "" : " · " + elapsed(m.ms)),
        m.state === "live" ? "ok" : m.state === "reconnecting" ? "bad" : ""),
      cell(label("bitrate"), number(m.rate, " kb/s")),
      cell(label("drops"), dropText, m.drops > 0 ? "warn" : ""),
      cell("FPS", number(stats?.activeFps)),
      cell("CPU · OBS", number(stats?.cpuUsage, "%")),
      cell(label("render"), number(stats?.renderSkippedFrames)),
      cell(label("encode"), number(stats?.outputSkippedFrames))),
  ];
  if (m.state === "reconnecting") result.push(note(label("lost"), "bad"));
  if (m.congested || m.drops > 0) result.push(note(label("network"), "warn"));
  const activity = value => label(value == null ? "unknown" : value ? "active" : "inactive");
  result.push(grid(cell(label("record"), sample.record?.outputPaused ? label("paused") : activity(sample.record?.outputActive)),
    cell(label("replay"), activity(sample.replay?.outputActive))));
  for (const { name, metrics } of sample.outputs) {
    const warn = metrics.congested || metrics.drops > 0;
    result.push(grid(cell(name.replace(/^Aitum .*?Output /i, ""), label(metrics.state),
      metrics.state === "reconnecting" ? "bad" : warn ? "warn" : metrics.state === "live" ? "ok" : ""),
      cell(label("bitrate"), number(metrics.rate, " kb/s")),
      cell(label("drops"), number(metrics.drops), warn ? "warn" : "")));
  }
  if (!stats || m.state === "unknown" || partial) result.push(note(label("partial"), "warn"));
  result.push(h("div", { class: "health-sources" }, group("capture"), group("browser")),
    note(label("limits")));
  return result;
}

/** Why there are no readings, by the server's code. */
const WHY = { obs_not_found: "settings", obs_off: "disabled", obs_auth: "denied" };

// The normal page poll drives refreshes, so slow answers never block the program controls.
export function dashboard(h, root) {
  const find = (id) => root.querySelector("#health-" + id);
  const button = find("refresh");
  const connection = find("connection");
  let running, sample;
  let state = "checking";
  let next = 0;
  let pending = false;
  let generation = 0;

  function render() {
    const text = state === "closed" ? t("obs.closed") : state === "offline" ? t("app.offline") : label(state);
    if (connection.textContent !== text) connection.textContent = text;
    connection.className = "msg tone-" + (state === "connected" ? "ok" : ["checking", "closed"].includes(state) ? "" : "warn");
    find("login").hidden = !["settings", "denied"].includes(state);
    find("data").replaceChildren(...readings(h, sample));
  }

  async function refresh() {
    if (pending || !running) return;
    const id = generation;
    pending = button.disabled = true;
    try {
      const data = await readObs();
      if (id !== generation) return;
      for (const output of data.outputs) {
        const previous = sample?.outputs.find(o => o.name === output.name);
        output.metrics = streamMetrics(output.status, previous?.status);
      }
      sample = { ...data, metrics: streamMetrics(data.stream, sample?.stream) };
      state = "connected";
    } catch (e) {
      if (id !== generation) return;
      sample = null;
      state = WHY[e.message] || "unavailable";
    } finally {
      if (id === generation) {
        pending = button.disabled = false;
        next = Date.now() + (state === "connected" ? 2500 : 7000);
        render();
      }
    }
  }

  button.onclick = refresh;
  find("settings").onclick = () => KosmikUI.settings();
  return {
    refresh,
    update(open, force = false) {
      if (open !== running) {
        running = open;
        generation++;
        pending = button.disabled = false;
        next = 0;
        sample = null;
        state = open == null ? "offline" : open ? "checking" : "closed";
        force = true;
      }
      if (force) render();
      if (open && Date.now() >= next) refresh();
    },
  };
}
