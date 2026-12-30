import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { sceneSources, streamMetrics } from "../public/health.js";
import { dashboard } from "../public/dashboard.js";
import { setLanguage } from "../public/i18n.js";

test("bitrate uses increasing stream counters and keeps network drops separate from encoder lag", () => {
  const first = { outputActive: true, outputDuration: 2000, outputBytes: 1000 };
  const second = { ...first, outputDuration: 4000, outputBytes: 1001000,
    outputSkippedFrames: 6, outputTotalFrames: 200, outputCongestion: 0.87 };
  assert.deepEqual(streamMetrics(second, first), {
    state: "live", ms: 4000, rate: 4000, drops: 6, percent: 3, congested: true,
  });
  assert.equal(streamMetrics(first).rate, null);
  assert.equal(streamMetrics(first, second).rate, null);
  assert.equal(streamMetrics({ ...second, outputReconnecting: true }, first).state, "reconnecting");
  assert.equal(streamMetrics({ ...second, outputActive: false }).drops, null);
  assert.equal(streamMetrics(null).state, "unknown");
});

test("hidden groups, unavailable nested scenes and empty capture frames are distinguished", async () => {
  const item = (sourceName, inputKind, extra) => ({ sourceName, inputKind, sceneItemEnabled: true, ...extra });
  const group = item("Hidden", null, { isGroup: true, sceneItemEnabled: false });
  const nested = item("Missing", null, { sourceType: "OBS_SOURCE_TYPE_SCENE" });
  const camera = item("Camera", "dshow_input", { sceneItemTransform: { sourceWidth: 0 } });
  const lists = {
    Main: [group, nested, camera, item("Game", "game_capture"), item("Mic", "wasapi_input_capture")],
    Hidden: [item("Alerts", "browser_source"), item("Game", "game_capture")],
  };
  const result = await sceneSources("Main", async (reqs) => reqs.map(({ requestType, requestData: d }) => {
    if (d.sceneName === "Hidden") assert.equal(requestType, "GetGroupSceneItemList");
    if (requestType === "GetSourceActive") return { videoActive: false };
    return { sceneItems: lists[d.sceneName] };
  }));
  assert.equal(result.partial, true);
  assert.deepEqual(result.sources.map((s) => [s.name, s.status]), [
    ["Camera", "empty"], ["Game", "inactive"], ["Alerts", "hidden"],
  ]);
});

const answers = {
  GetStats: { activeFps: 60, outputSkippedFrames: 80 },
  GetStreamStatus: { outputActive: true, outputSkippedFrames: 4, outputReconnecting: true },
  GetCurrentProgramScene: { currentProgramSceneName: "Studio" },
  GetRecordStatus: { outputActive: true, outputPaused: true },
  GetReplayBufferStatus: { outputActive: true },
  GetOutputList: { outputs: [
    { outputName: "Aitum Stream Suite Output YouTube Horizontal", outputKind: "rtmp_output" },
    { outputName: "Aitum Stream Suite Output YouTube Vertical", outputKind: "rtmp_output" },
    { outputName: "Aitum Stream Suite Output Local", outputKind: "ffmpeg_muxer" },
  ] },
  GetOutputStatus: { outputActive: true, outputSkippedFrames: 83, outputTotalFrames: 1000 },
  GetSceneItemList: { sceneItems: [{ inputKind: "browser_source", sourceName: "Alerts", sceneItemEnabled: true }] },
  GetSourceActive: { videoActive: true },
};
const settle = async () => { for (let i = 0; i < 5; i++) await new Promise(setImmediate); };
function panelWith(h) {
  const fields = {};
  const root = { querySelector(id) { return fields[id] ??= { replaceChildren(...children) { this.children = children; } }; } };
  return { panel: dashboard(h, root), fields };
}

test("dashboard shows bilingual warnings and clears stale readings when OBS or the program closes", async (t) => {
  const asked = [];
  t.mock.method(globalThis, "fetch", async (url, opts) => {
    assert.equal(url, "/api/obs/read");
    assert.equal(opts.method, "POST");
    const { requests } = JSON.parse(opts.body);
    asked.push(...requests.map((r) => r.requestType));
    return { ok: true, json: async () => ({ results: requests.map((r) => answers[r.requestType]) }) };
  });
  const { panel, fields } = panelWith((tag, props, ...kids) => [props.text, ...kids].flat().join(" "));
  const text = () => fields["#health-data"].children.join(" ");
  panel.update(true);
  await settle();
  assert.match(text(), /Reconnecting/);
  assert.match(text(), /dropped frames/);
  assert.match(text(), /Alerts Active/);
  assert.match(text(), /Local recording Paused/);
  assert.match(text(), /Replay buffer Active/);
  assert.match(text(), /YouTube Horizontal Live/);
  assert.match(text(), /YouTube Vertical Live/);
  assert.match(text(), /Network drops 83/);
  assert.equal(asked.filter((r) => r === "GetOutputStatus").length, 2);
  globalThis.document = { documentElement: {} };
  setLanguage("es");
  panel.update(true, true);
  assert.match(text(), /Reconectando/);
  assert.match(text(), /pérdida de cuadros/);
  panel.update(false);
  await settle();
  assert.doesNotMatch(text(), /Studio|Alerts|Reconectando/);
  panel.update(null);
  assert.match(fields["#health-connection"].textContent, /no responde/);
  setLanguage("en");
  delete globalThis.document;
});

test("English and Spanish have the same dashboard keys", () => {
  const dicts = readFileSync(new URL("../public/i18n.js", import.meta.url), "utf8").split("const EN =");
  const keys = (dict) => dict.match(/"health\.\w+"/g).sort();
  assert.deepEqual(keys(dicts[0]), keys(dicts[1]));
});

test("a late response cannot revive a closed OBS session, and every reason has its text", async (t) => {
  const pending = [];
  t.mock.method(globalThis, "fetch", () => new Promise((resolve) => pending.push(resolve)));
  const { panel, fields } = panelWith(() => "");
  const status = () => fields["#health-connection"].textContent;
  panel.update(true);
  panel.update(false);
  pending[0]({ ok: true, json: async () => ({ results: [] }) });
  await settle();
  assert.equal(status(), "OBS is closed");
  assert.equal(pending.length, 1, "nothing is asked while OBS is closed");
  for (const [code, words, link] of [["obs_off", /WebSocket is off/, false], ["obs_auth", /rejected the password/, true], ["obs_closed", /keeps trying/, false]]) {
    panel.update(false);
    panel.update(true);
    pending.at(-1)({ ok: false, json: async () => ({ error: code }) });
    await settle();
    assert.match(status(), words);
    assert.equal(!fields["#health-login"].hidden, link);
  }
});
