// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useRef, useState } from "react";
import { errorText, type Backend } from "../api";
import { useI18n } from "../i18n";
import { createPlayer, liveSupported, type LivePlayer } from "../live";

interface Props {
  backend: Backend;
  /** Preview inside another page: no size choice, no help text. */
  compact?: boolean;
}

const SIZES = ["640x360", "1280x720"] as const;

/** The camera's picture with a Start/Stop button. Stops when it is unmounted. */
export function LiveView({ backend, compact }: Props) {
  const { t } = useI18n();
  const canvas = useRef<HTMLCanvasElement>(null);
  const player = useRef<LivePlayer | null>(null);
  const [running, setRunning] = useState(false);
  const [starting, setStarting] = useState(false);
  const [size, setSize] = useState<(typeof SIZES)[number]>("640x360");
  const [error, setError] = useState<string | null>(null);

  const stop = useCallback(async () => {
    player.current?.close();
    player.current = null;
    setRunning(false);
    try {
      await backend.liveStop();
    } catch {
      /* already stopped */
    }
  }, [backend]);

  // The stream ends by itself if the camera goes quiet or the link drops.
  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    backend.onLiveEnded((reason) => {
      player.current?.close();
      player.current = null;
      setRunning(false);
      if (reason) setError(reason);
    }).then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
    };
  }, [backend]);

  // Leaving the page stops the stream, which also frees the camera.
  useEffect(() => () => void stop(), [stop]);

  const start = async () => {
    if (!canvas.current) return;
    setError(null);
    setStarting(true);
    const [w, h] = size.split("x").map(Number);
    player.current = createPlayer(canvas.current, (e) => setError(e));
    try {
      await backend.liveStart(w, h, (m) => player.current?.push(m));
      setRunning(true);
    } catch (e) {
      player.current?.close();
      player.current = null;
      setError(errorText(e));
    } finally {
      setStarting(false);
    }
  };

  if (!liveSupported) {
    return (
      <div className="card">
        <p className="error">{t("live.unsupported")}</p>
      </div>
    );
  }

  return (
    <>
      <div className={`live-box ${compact ? "compact" : ""}`}>
        <canvas ref={canvas} width={640} height={360} className="live-canvas" />
        {!running && !compact && <div className="live-hint">{starting ? t("live.starting") : t("live.idle")}</div>}
        {compact && !running && (
          <div className="live-hint">
            <button className="btn primary" onClick={start} disabled={starting}>
              {starting ? t("live.starting") : `▶ ${t("live.start")}`}
            </button>
          </div>
        )}
        {compact && running && (
          <button className="live-stop" onClick={stop} aria-label={t("live.stop")}>
            ■
          </button>
        )}
        {compact && error && <div className="live-error">{error}</div>}
      </div>
      {!compact && (
      <div className="card">
        {!compact && (
        <label className="setting">
          <span className="setting-name">{t("live.size")}</span>
          <select value={size} onChange={(e) => setSize(e.target.value as (typeof SIZES)[number])} disabled={running || starting}>
            {SIZES.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
        </label>
        )}
        <button className="btn primary wide" onClick={running ? stop : start} disabled={starting}>
          {running ? t("live.stop") : t("live.start")}
        </button>
        {error && <p className="error">{error}</p>}
        <p className="muted">{t("live.help")}</p>
      </div>
      )}
    </>
  );
}

export function LivePage({ backend }: Props) {
  const { t } = useI18n();
  return (
    <main className="page">
      <h1>{t("live.title")}</h1>
      <LiveView backend={backend} />
    </main>
  );
}
