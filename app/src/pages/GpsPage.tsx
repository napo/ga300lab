// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useState } from "react";
import { formatDistance, type TrackFile } from "../gps";
import { duration } from "../format";
import { useI18n } from "../i18n";
import type { TrackState } from "../useTrack";

interface Props {
  track: TrackState;
  onStart: () => Promise<void>;
  onStop: () => Promise<unknown>;
  list: () => Promise<TrackFile[]>;
  withRec: boolean;
  onWithRec: (v: boolean) => void;
}

export function GpsPage({ track, onStart, onStop, list, withRec, onWithRec }: Props) {
  const { t, lang } = useI18n();
  const [files, setFiles] = useState<TrackFile[]>([]);
  const [busy, setBusy] = useState(false);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    list().then(setFiles, () => {});
  }, [list, track.saved, track.recording]);

  useEffect(() => {
    if (!track.recording) return;
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [track.recording]);

  const toggle = async () => {
    setBusy(true);
    try {
      await (track.recording ? onStop() : onStart());
    } finally {
      setBusy(false);
    }
  };

  const fmtTime = (iso: string | null) =>
    iso ? new Date(iso).toLocaleString(lang === "it" ? "it-IT" : "en-GB", { dateStyle: "short", timeStyle: "short" }) : "–";

  const acc = track.last?.accuracy;

  return (
    <main className="page gps">
      <h1>{t("gps.title")}</h1>
      <p className="muted">{t("gps.help")}</p>

      <section className={`card gps-card ${track.recording ? "on" : ""}`}>
        <div className="gps-head">
          <span className={`gps-dot ${track.recording ? "on" : ""}`} />
          <strong>{track.recording ? t("gps.recording") : t("gps.idle")}</strong>
          {track.recording && track.startedAt && <span className="gps-timer">{duration((now - track.startedAt) / 1000)}</span>}
        </div>
        <div className="stats three">
          <div className="stat">
            <span className="stat-label">{t("gps.points")}</span>
            <span className="stat-value">{track.points}</span>
          </div>
          <div className="stat">
            <span className="stat-label">{t("gps.distance")}</span>
            <span className="stat-value">{formatDistance(track.distanceM)}</span>
          </div>
          <div className={`stat ${acc != null && acc > 50 ? "warn" : ""}`}>
            <span className="stat-label">{t("gps.accuracy")}</span>
            <span className="stat-value">{acc == null ? "–" : `± ${Math.round(acc)} m`}</span>
          </div>
        </div>
        {track.last && (
          <p className="muted small mono">
            {track.last.lat.toFixed(6)}, {track.last.lon.toFixed(6)}
            {track.last.ele != null && ` · ${Math.round(track.last.ele)} m`}
          </p>
        )}
        <button className={`btn ${track.recording ? "danger" : "primary"} wide`} onClick={toggle} disabled={busy}>
          {track.recording ? t("gps.stop") : t("gps.start")}
        </button>
        {track.error && <p className="error">{t("gps.error", { error: track.error })}</p>}
        {track.recording && <p className="muted small">{t("gps.keepOpen")}</p>}
      </section>

      <label className="card check-row">
        <input type="checkbox" checked={withRec} onChange={(e) => onWithRec(e.target.checked)} />
        <span>{t("gps.withRec")}</span>
      </label>

      {track.saved && (
        <p className="ok-line">{t("gps.saved", { name: track.saved.name })}</p>
      )}

      <section className="card">
        <h2>{t("gps.saved.title")}</h2>
        {files.length === 0 ? (
          <p className="muted small">{t("gps.none")}</p>
        ) : (
          <ul className="track-list">
            {files.map((f) => (
              <li key={f.path}>
                <span className="track-name">{fmtTime(f.start)}</span>
                <span className="muted small">
                  {formatDistance(f.distanceM)} · {t("gps.pointsN", { n: f.points })}
                </span>
                <span className="muted small mono">{f.name}</span>
              </li>
            ))}
          </ul>
        )}
        {track.folder && <p className="muted small">{t("gps.folder", { folder: track.folder })}</p>}
      </section>
    </main>
  );
}
