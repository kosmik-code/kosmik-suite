// Readings from OBS, asked over the suite's own connection. Only request status and scene metadata. Never fetch
// input settings (which can contain private URLs), screenshots, or stream credentials.
const captures = new Set(["game_capture", "window_capture", "monitor_capture", "dshow_input", "display_capture"]);
const numeric = (v) => Number.isFinite(v) && v >= 0 ? v : null;

export function streamMetrics(stream, previous) {
  const live = stream?.outputActive === true;
  const state = stream?.outputReconnecting ? "reconnecting" : live ? "live"
    : stream?.outputActive === false ? "idle" : "unknown";
  const ms = numeric(stream?.outputDuration);
  const bytes = numeric(stream?.outputBytes);
  const last = previous?.outputActive && !previous.outputReconnecting ? previous : null;
  const rate = state === "live" && numeric(last?.outputDuration) != null && numeric(last?.outputBytes) != null
    && ms > last.outputDuration && bytes != null && bytes >= last.outputBytes
    ? Math.round(8 * (bytes - last.outputBytes) / (ms - last.outputDuration)) : null;
  const drops = live ? numeric(stream.outputSkippedFrames) : null;
  const total = numeric(stream?.outputTotalFrames);
  const percent = drops != null && total > 0 ? 100 * drops / total : null;
  return { state, ms: live ? ms : null, rate, drops, percent, congested: live && stream.outputCongestion >= 0.5 };
}

// Read groups and nested scenes too. Bound the work even on malformed or very large collections.
export async function sceneSources(scene, batch) {
  if (!scene) return { sources: [], partial: true };
  const pending = [{ sceneName: scene, group: false, enabled: true }];
  const seen = new Set();
  const found = new Map();
  let partial = false;
  for (let depth = 0; pending.length && depth < 6; depth++) {
    const level = pending.splice(0).filter(({ sceneName, enabled }) => {
      const key = JSON.stringify([sceneName, enabled]);
      if (seen.has(key)) return false;
      seen.add(key);
      if (seen.size <= 24) return true;
      partial = true;
      return false;
    });
    if (!level.length) break;
    const lists = await batch(level.map(({ group, sceneName }) => ({
      requestType: group ? "GetGroupSceneItemList" : "GetSceneItemList", requestData: { sceneName },
    })));
    lists.forEach((list, i) => {
      if (!Array.isArray(list?.sceneItems)) { partial = true; return; }
      for (const item of list.sceneItems) {
        const name = item.sourceName;
        const enabled = level[i].enabled && item.sceneItemEnabled === true;
        if (item.isGroup || item.sourceType === "OBS_SOURCE_TYPE_SCENE") {
          pending.push({ sceneName: name, group: !!item.isGroup, enabled });
          continue;
        }
        const kind = item.inputKind === "browser_source" ? "browser" : captures.has(item.inputKind) ? "capture" : null;
        if (!kind || !name) continue;
        const dimensions = item.sceneItemTransform;
        const empty = dimensions?.sourceWidth === 0 || dimensions?.sourceHeight === 0;
        const status = !enabled ? "hidden" : empty ? "empty" : "enabled";
        const prior = found.get(name);
        if (!prior || prior.status === "hidden" || status === "enabled") found.set(name, { kind, name, status });
      }
    });
  }
  // Source dimensions alone cannot prove that a game is hooked or a web page loaded.
  const sources = [...found.values()];
  const visible = sources.filter((s) => s.status === "enabled").slice(0, 48);
  if (visible.length) {
    const states = await batch(visible.map(({ name }) => ({ requestType: "GetSourceActive", requestData: { sourceName: name } })));
    states.forEach((s, i) => {
      if (typeof s?.videoActive === "boolean") visible[i].status = s.videoActive ? "active" : "inactive";
    });
  }
  return { sources, partial: partial || pending.length > 0 };
}

/** Asks OBS several things at once; what it can't answer is null. Throws with why it can't be asked. */
async function ask(requests) {
  const res = await fetch("/api/obs/read", {
    method: "POST", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ requests }), signal: AbortSignal.timeout(6000),
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok || !Array.isArray(data.results)) throw Error(data.error || "unavailable");
  return requests.map((_, i) => data.results[i] ?? null);
}

export async function readObs(batch = ask) {
  const [stats, stream, program, record, replay, list] = await batch(
    ["GetStats", "GetStreamStatus", "GetCurrentProgramScene", "GetRecordStatus",
      "GetReplayBufferStatus", "GetOutputList"].map((requestType) => ({ requestType })));
  // Aitum may create each streaming output only when it starts. Never request
  // encoder or service settings. Keep independent counters for each target.
  const names = [...new Set((list?.outputs || [])
    .filter(o => /^Aitum .*Output /i.test(o.outputName) && /rtmp|stream/i.test(o.outputKind || "stream"))
    .map(o => o.outputName))].slice(0, 12);
  const statuses = names.length ? await batch(names.map(outputName => ({
    requestType: "GetOutputStatus", requestData: { outputName },
  }))) : [];
  const outputs = names.map((name, i) => ({ name, status: statuses[i] }));
  const scene = program?.currentProgramSceneName;
  return { stats, stream, scene, record, replay, outputs, ...await sceneSources(scene, batch) };
}
