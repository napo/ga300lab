// SPDX-License-Identifier: AGPL-3.0-or-later
// Joins downloaded videos into one file (needs ffmpeg on this computer).

import { useCallback, useEffect, useState } from "react";
import { errorText, type Backend, type FfmpegStatus, type LocalVideo } from "../api";
import { bytes } from "../format";
import { useI18n } from "../i18n";

const PRESETS = ["copy", "h264", "h264-720p", "h265", "webm"] as const;
type Preset = (typeof PRESETS)[number];

export function MergePanel({ backend }: { backend: Backend }) {
  const { t } = useI18n();
  const [ff, setFf] = useState<FfmpegStatus | null>(null);
  const [videos, setVideos] = useState<LocalVideo[]>([]);
  const [chosen, setChosen] = useState<string[]>([]);
  const [preset, setPreset] = useState<Preset>("copy");
  const [name, setName] = useState("video");
  const [running, setRunning] = useState(false);
  const [fraction, setFraction] = useState<number | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setVideos(await backend.localVideos());
    } catch (e) {
      setError(errorText(e));
    }
  }, [backend]);

  useEffect(() => {
    backend.ffmpegStatus().then(setFf, () => setFf({ available: false, version: null }));
    load();
  }, [backend, load]);

  useEffect(() => {
    const offs: Array<() => void> = [];
    let dead = false;
    const keep = (p: Promise<() => void>) => p.then((u) => (dead ? u() : offs.push(u)));
    keep(backend.onMergeProgress(setFraction));
    keep(
      backend.onMergeDone((d) => {
        setRunning(false);
        setFraction(null);
        if (d.path) setResult(d.path);
        else if (d.error === "cancelled") setError(t("merge.cancelled"));
        else setError(d.error);
      }),
    );
    return () => {
      dead = true;
      offs.forEach((u) => u());
    };
  }, [backend, t]);

  const toggle = (n: string) => setChosen((c) => (c.includes(n) ? c.filter((x) => x !== n) : [...c, n]));
  const move = (n: string, d: -1 | 1) =>
    setChosen((c) => {
      const i = c.indexOf(n);
      const j = i + d;
      if (i < 0 || j < 0 || j >= c.length) return c;
      const x = [...c];
      [x[i], x[j]] = [x[j], x[i]];
      return x;
    });

  const start = async () => {
    setError(null);
    setResult(null);
    setRunning(true);
    setFraction(0);
    try {
      await backend.mergeStart(chosen, preset, name);
    } catch (e) {
      setRunning(false);
      setError(errorText(e));
    }
  };

  if (ff && !ff.available) {
    return (
      <div className="card">
        <p>{t("merge.noFfmpeg")}</p>
      </div>
    );
  }

  return (
    <>
      <div className="card">
        {videos.length === 0 && <p className="muted">{t("merge.none")}</p>}
        {videos.map((v) => {
          const pos = chosen.indexOf(v.name);
          return (
            <div key={v.name} className="file-row">
              <label className="file-main">
                <input type="checkbox" checked={pos >= 0} onChange={() => toggle(v.name)} disabled={running} />
                <span className="file-name">{v.name}</span>
                <span className="file-size">{bytes(v.size)}</span>
                {pos >= 0 && (
                  <>
                    <span className="file-size">#{pos + 1}</span>
                    <button type="button" className="btn small ghost" onClick={() => move(v.name, -1)} disabled={running || pos === 0} aria-label={t("merge.up")}>
                      ↑
                    </button>
                    <button type="button" className="btn small ghost" onClick={() => move(v.name, 1)} disabled={running || pos === chosen.length - 1} aria-label={t("merge.down")}>
                      ↓
                    </button>
                  </>
                )}
              </label>
            </div>
          );
        })}
        <button className="btn small ghost" onClick={load} disabled={running}>
          {t("files.refresh")}
        </button>
      </div>

      <div className="card">
        <label className="setting">
          <span className="setting-name">{t("merge.format")}</span>
          <select value={preset} onChange={(e) => setPreset(e.target.value as Preset)} disabled={running}>
            {PRESETS.map((p) => (
              <option key={p} value={p}>
                {t(`merge.preset.${p}`)}
              </option>
            ))}
          </select>
        </label>
        <label className="setting">
          <span className="setting-name">{t("merge.name")}</span>
          <input value={name} onChange={(e) => setName(e.target.value)} disabled={running} />
        </label>
        {running ? (
          <>
            <div className="file-bar">
              <div style={{ width: `${Math.round((fraction ?? 0) * 100)}%` }} />
            </div>
            <button className="btn wide" onClick={() => backend.mergeCancel()}>
              {t("files.cancel")}
            </button>
          </>
        ) : (
          <button className="btn primary wide" onClick={start} disabled={chosen.length === 0 || !name.trim()}>
            {t("merge.start", { n: chosen.length })}
          </button>
        )}
        {result && <p className="file-note">{t("files.savedTo", { path: result })}</p>}
        {error && <p className="error" style={{ whiteSpace: "pre-wrap" }}>{error}</p>}
        <p className="muted">{t("merge.help")}</p>
      </div>
    </>
  );
}
